//! `prlane followups`: what was left for another pull request, for people,
//! scripts and coding agents. Reads local files only, like `status`, and writes
//! only notes of its own.

use crate::classify::PrState;
use crate::config::Config;
use crate::files::{Local, Paths};
use crate::later::{self, Edit, Entry, Standing};
use crate::model::{Followup, Pr, PrLink};
use crate::status::{self, Age, Answer, Comment, NOTICE, SCHEMA, Saved, is_false, is_zero};
use crate::store::KEEP_FOLLOWUP_SECS;
use crate::talk::Talk;
use crate::text::{self, Ts, iso};
use crate::ui_labels::Labels;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct Ask {
    /// An id or a pull request.
    pub target: Option<String>,
    /// What is done, too.
    pub all: bool,
    pub json: bool,
    pub max_age: Option<i64>,
}

#[derive(Serialize)]
struct Report<'a> {
    schema: u32,
    fresh: bool,
    age_seconds: i64,
    fetched_at: String,
    updater_running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<&'a str>,
    notice: &'static str,
    counts: Counts,
    followups: Vec<Row<'a>>,
}

#[derive(Default, Serialize)]
struct Counts {
    open: usize,
    has_pr: usize,
    done: usize,
    /// Too many on one pull request to keep.
    #[serde(skip_serializing_if = "is_zero")]
    left_out: usize,
}

#[derive(Serialize)]
struct Row<'a> {
    id: &'a str,
    state: Standing,
    /// The pull request it was said on.
    repo: &'a str,
    number: u32,
    title_untrusted: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    merged_at: Option<String>,
    /// Everything there is done, and after this it is no longer listed here.
    #[serde(skip_serializing_if = "Option::is_none")]
    listed_until: Option<String>,
    author: &'a str,
    /// Promised by the user, not asked for by somebody.
    #[serde(skip_serializing_if = "is_false")]
    mine: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
    at: String,
    url: &'a str,
    text_untrusted: &'a str,
    /// What came before it, where it says little by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    about_untrusted: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_resolved: Option<bool>,
    /// The pull request that takes care of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pr: Option<Link<'a>>,
    /// Those that name the pull request, but not this comment.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    maybe: Vec<Link<'a>>,
    /// The whole comment with its thread and code. Only when asked for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<Comment<'a>>,
}

#[derive(Serialize)]
struct Link<'a> {
    repo: &'a str,
    number: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<PrState>,
}

impl<'a> Link<'a> {
    fn of(l: &'a PrLink) -> Link<'a> {
        Link {
            repo: &l.repo,
            number: l.number,
            state: l.state,
        }
    }
}

/// Those that may be about it. None once one is known to be.
pub fn maybe<'a>(e: &Entry<'a>) -> &'a [PrLink] {
    match &e.pr.detail {
        Some(d) if e.standing == Standing::Open => &d.maybe,
        _ => &[],
    }
}

fn row<'a>(e: &Entry<'a>, talks: &'a BTreeMap<&str, Talk>, local: &Local) -> Row<'a> {
    let (pr, f) = (e.pr, e.what);
    let items = talks.get(pr.id.as_str()).map_or(&[][..], |t| &t.items);
    let item = items.iter().find(|i| i.said.iter().any(|s| s.url == f.url));
    let merged_at = pr.merged_at.filter(|_| pr.state == PrState::Merged);
    Row {
        id: &f.id,
        state: e.standing,
        repo: &pr.repo,
        number: pr.number,
        title_untrusted: &pr.title,
        merged_at: merged_at.map(iso),
        listed_until: later::leaves_at(pr, local, KEEP_FOLLOWUP_SECS).map(iso),
        author: &f.author,
        mine: f.mine,
        path: f.path.as_deref(),
        line: f.line,
        at: iso(f.at),
        url: &f.url,
        text_untrusted: &f.excerpt,
        about_untrusted: f.about.as_deref(),
        thread_resolved: f.resolved,
        pr: f
            .pr
            .as_ref()
            .filter(|_| e.standing != Standing::Open)
            .map(Link::of),
        maybe: maybe(e).iter().map(Link::of).collect(),
        comment: item.and_then(Comment::of_item),
    }
}

pub fn answer(paths: &Paths, cfg: &Config, ask: &Ask, now: Ts) -> Answer {
    let l = cfg.labels();
    match status::load(paths, cfg, ask.json, "followups") {
        Ok(s) => render(&s, |pr| paths.load_talk(pr), ask, l, now),
        Err(a) => a,
    }
}

fn render(s: &Saved, talk: impl Fn(&Pr) -> Option<Talk>, ask: &Ask, l: &Labels, now: Ts) -> Answer {
    let mut age = Age::of(&s.pulse, s.running, ask.max_age, l, now);
    let mut all = later::list(s.board.prs.iter(), &s.local);
    if let Some(t) = &ask.target {
        let of_pr = s.board.prs.iter().any(|p| status::matches(p, t));
        all.retain(|e| e.what.id == *t || status::matches(e.pr, t));
        let by_id = all.iter().any(|e| e.what.id == *t);
        let found: BTreeSet<String> = all
            .iter()
            .map(|e| format!("{}#{}", e.pr.repo, e.pr.number))
            .collect();
        if found.len() > 1 && !by_id {
            let found: Vec<String> = found.into_iter().collect();
            age.err
                .push_str(&(l.status_ambiguous)(t, &found.join(", ")));
            age.err.push('\n');
            return Answer {
                out: String::new(),
                err: age.err,
                code: status::EXIT_USAGE,
            };
        }
        if all.is_empty() && !of_pr {
            age.err.push_str(&(l.status_not_found)(t));
            age.err.push('\n');
            return Answer {
                out: String::new(),
                err: age.err,
                code: status::EXIT_NOT_FOUND,
            };
        }
    }
    let count = |want| all.iter().filter(|e| e.standing == want).count();
    let counts = Counts {
        open: count(Standing::Open),
        has_pr: count(Standing::HasPr),
        done: count(Standing::Done),
        left_out: match ask.target {
            Some(_) => 0,
            None => {
                let d = s.board.prs.iter().filter_map(|p| p.detail.as_ref());
                d.map(|d| d.followups_left_out).sum()
            }
        },
    };
    // Whoever names one wants to see it, done or not.
    if !ask.all && ask.target.is_none() {
        all.retain(|e| e.standing != Standing::Done);
    }
    let mut talks = BTreeMap::new();
    if ask.target.is_some() {
        for e in &all {
            if let Some(t) = talk(e.pr) {
                talks.insert(e.pr.id.as_str(), t);
            }
        }
    }
    let out = if ask.json {
        let report = Report {
            schema: SCHEMA,
            fresh: age.fresh,
            age_seconds: age.seconds,
            fetched_at: iso(s.pulse.fetched_at),
            updater_running: s.running,
            problem: s.pulse.error.as_deref().or(s.pulse.warning.as_deref()),
            notice: NOTICE,
            counts,
            followups: all.iter().map(|e| row(e, &talks, &s.local)).collect(),
        };
        match serde_json::to_string(&report) {
            Ok(s) => s + "\n",
            Err(e) => {
                age.code = 1;
                age.err.push_str(&e.to_string());
                String::new()
            }
        }
    } else {
        plain(&all, &counts, l, now)
    };
    Answer {
        out,
        err: age.err,
        code: age.code,
    }
}

/// Who said it.
pub fn who<'a>(f: &'a Followup, l: &Labels) -> &'a str {
    if f.mine { l.followup_mine } else { &f.author }
}

/// Where it stands, in a word or two.
pub fn state(e: &Entry, l: &Labels) -> String {
    match (e.standing, &e.what.pr) {
        (Standing::Open, _) => l.followup_open.to_owned(),
        (Standing::HasPr, Some(p)) => (l.followup_in)(&later::short_name(p, e.pr)),
        (Standing::Done, Some(p)) if p.state == Some(PrState::Merged) => {
            format!("{} {}", l.done, later::short_name(p, e.pr))
        }
        _ => l.done.to_owned(),
    }
}

/// The pull requests to look at, or nothing.
pub fn maybe_line(e: &Entry, l: &Labels) -> Option<String> {
    let all: Vec<String> = maybe(e)
        .iter()
        .map(|p| later::short_name(p, e.pr))
        .collect();
    (!all.is_empty()).then(|| (l.followup_maybe)(&all.join(", ")))
}

fn plain(all: &[Entry], counts: &Counts, l: &Labels, now: Ts) -> String {
    let mut out = format!(
        "{} {}  {} {}  {} {}\n",
        l.followup_open, counts.open, l.short.has_pr, counts.has_pr, l.done, counts.done
    );
    if all.is_empty() {
        out.push_str(&format!("\n{}\n", l.followups_empty));
    }
    for e in all {
        let f = e.what;
        let place = match (&f.path, f.line) {
            (Some(p), Some(line)) => format!("  {p}:{line}"),
            (Some(p), None) => format!("  {p}"),
            _ => String::new(),
        };
        let age = match now - f.at {
            age if age < text::MINUTE => l.now.to_owned(),
            age => (l.ago)(&text::span(age, l)),
        };
        out.push_str(&format!(
            "\n{}  {}  {}{place}\n  {}  {}  {}\n",
            f.id,
            state(e, l),
            e.pr.label(),
            who(f, l),
            age,
            f.url
        ));
        if let Some(about) = &f.about {
            out.push_str(&format!("  > {about}\n"));
        }
        out.push_str(&format!("  {}\n", f.excerpt));
        if let Some(m) = maybe_line(e, l) {
            out.push_str(&format!("  {m}\n"));
        }
    }
    out
}

/// Notes that these are done, or not. All of them or none.
pub fn note(paths: &Paths, cfg: &Config, ids: &[String], done: bool, now: Ts) -> Answer {
    let l = cfg.labels();
    let s = match status::load(paths, cfg, false, "") {
        Ok(s) => s,
        Err(a) => return a,
    };
    let entries = later::list(s.board.prs.iter(), &s.local);
    let fail = |err: String, code| Answer {
        out: String::new(),
        err: format!("{err}\n"),
        code,
    };
    let mut edits: Vec<Edit> = Vec::new();
    let mut out = String::new();
    for (n, id) in ids.iter().enumerate() {
        if ids[..n].contains(id) {
            continue;
        }
        let known = |e: &&Entry| e.what.id == *id && !id.is_empty();
        let Some(e) = entries.iter().find(known) else {
            return fail((l.status_not_found)(id), status::EXIT_NOT_FOUND);
        };
        let word = if done { l.done } else { l.followup_open };
        out.push_str(&format!("{id}  {word}  {}\n", e.pr.label()));
        match edits.iter_mut().find(|x| x.pr == e.pr.id) {
            Some(x) => x.ids.push(id.clone()),
            None => edits.push(Edit {
                pr: e.pr.id.clone(),
                all: later::all(e.pr).to_vec(),
                ids: vec![id.clone()],
                done,
                at: now,
            }),
        }
    }
    match paths.edit_local(now, |l| edits.iter().for_each(|e| e.apply(l))) {
        Ok(_) => Answer {
            out,
            err: String::new(),
            code: 0,
        },
        Err(e) => fail((l.cannot_save)(&e.to_string()), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::temp;
    use crate::model::Mention;
    use crate::ui_labels::choose;
    use serde_json::Value;

    /// The demo, with two follow-ups on one and one on another.
    fn saved(now: Ts) -> Saved {
        let (mut board, pulse) = crate::demo::board(now, choose(Some("en")));
        let f = |id: &str, ago: i64| Followup {
            at: now - ago,
            ..later::tests::followup(id)
        };
        for p in &mut board.prs {
            let d = p.detail.as_mut().unwrap();
            d.followups = match p.number {
                12 => vec![f("aaaaaaaaaa", 50), f("bbbbbbbbbb", 90)],
                142 => vec![f("cccccccccc", 70)],
                _ => vec![],
            };
        }
        Saved {
            board,
            pulse,
            local: Local::default(),
            running: true,
        }
    }

    fn ask(s: &Saved, now: Ts, f: impl FnOnce(&mut Ask)) -> (Answer, Value) {
        let mut a = Ask {
            json: true,
            ..Ask::default()
        };
        f(&mut a);
        let r = render(s, |_| None, &a, choose(Some("en")), now);
        let v = serde_json::from_str(&r.out).unwrap_or(Value::Null);
        (r, v)
    }

    fn ids(v: &Value) -> Vec<&str> {
        let all = v["followups"].as_array().unwrap().iter();
        all.map(|f| f["id"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_promise_says_whose_it_is() {
        let now = 1_800_000_000;
        let mut s = saved(now);
        for f in s
            .board
            .prs
            .iter_mut()
            .flat_map(|p| &mut p.detail.as_mut().unwrap().followups)
        {
            f.mine = f.id == "aaaaaaaaaa";
        }
        let (_, v) = ask(&s, now, |_| {});
        let all = v["followups"].as_array().unwrap().iter();
        let mine: Vec<_> = all.map(|f| f.get("mine").is_some()).collect();
        assert_eq!(mine, [false, false, true]);
        let (a, _) = ask(&s, now, |a| a.json = false);
        assert_eq!(a.out.matches("\n  aki  ").count(), 2, "{}", a.out);
        assert_eq!(a.out.matches("\n  you  ").count(), 1, "{}", a.out);
    }

    #[test]
    fn what_is_left_is_listed_with_its_place() {
        let now = 1_800_000_000;
        let mut s = saved(now);
        let (a, v) = ask(&s, now, |_| {});
        assert_eq!((a.code, a.err.as_str()), (0, ""));
        assert_eq!(ids(&v), ["bbbbbbbbbb", "cccccccccc", "aaaaaaaaaa"]);
        assert_eq!(
            v["counts"],
            serde_json::json!({"open": 3, "has_pr": 0, "done": 0})
        );
        let f = &v["followups"][0];
        assert_eq!(
            (f["repo"].as_str(), f["number"].as_u64()),
            (Some("you/cli-tool"), Some(12))
        );
        assert_eq!((&f["state"], &f["author"]), (&"open".into(), &"aki".into()));
        assert!(f["merged_at"].is_string() && f.get("listed_until").is_none());
        assert!(
            f["url"]
                .as_str()
                .unwrap()
                .ends_with("#discussion_rbbbbbbbbbb")
        );
        s.board
            .prs
            .iter_mut()
            .find(|p| p.number == 12)
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .followups[0]
            .pr = Some(PrLink {
            repo: "you/cli-tool".into(),
            number: 15,
            state: Some(PrState::Merged),
        });
        let (_, v) = ask(&s, now, |_| {});
        assert_eq!(ids(&v), ["bbbbbbbbbb", "cccccccccc"]);
        assert_eq!(v["counts"]["done"], 1);
        let (_, v) = ask(&s, now, |a| a.all = true);
        assert_eq!(ids(&v), ["bbbbbbbbbb", "cccccccccc", "aaaaaaaaaa"]);
        assert_eq!(
            v["followups"][2]["pr"],
            serde_json::json!({"repo": "you/cli-tool", "number": 15, "state": "merged"})
        );
        let (a, _) = ask(&s, now, |a| (a.json, a.all) = (false, true));
        for want in [
            "to do 2",
            "in a PR 0",
            "done 1",
            "aaaaaaaaaa  done #15  cli-tool #12",
            "A separate PR is fine",
        ] {
            assert!(a.out.contains(want), "{want}\n{}", a.out);
        }
    }

    #[test]
    fn one_can_be_asked_for() {
        let now = 1_800_000_000;
        let s = saved(now);
        for (target, want) in [
            ("aaaaaaaaaa", vec!["aaaaaaaaaa"]),
            ("cli-tool#12", vec!["bbbbbbbbbb", "aaaaaaaaaa"]),
            (
                "https://github.com/example/web-app/pull/142",
                vec!["cccccccccc"],
            ),
            // On the board, and nothing was left for later.
            ("docs#31", vec![]),
        ] {
            let (a, v) = ask(&s, now, |a| a.target = Some(target.into()));
            assert_eq!((a.code, ids(&v)), (0, want), "{target}");
        }
        for target in ["aaaaaaaaa", "dddddddddd", "docs#99"] {
            let (a, _) = ask(&s, now, |a| a.target = Some(target.into()));
            assert_eq!(
                (a.code, a.out.as_str()),
                (status::EXIT_NOT_FOUND, ""),
                "{target}"
            );
        }
        let (a, v) = ask(&s, now + 600, |_| {});
        assert_eq!((a.code, &v["fresh"]), (status::EXIT_STALE, &false.into()));
    }

    /// Two at once on different pull requests, and none when one is unknown.
    #[test]
    fn notes_are_written_together_or_not_at_all() {
        let now = crate::text::now();
        let s = saved(now);
        let paths = temp("note");
        let cfg = Config {
            lang: Some("en".into()),
            ..Config::default()
        };
        let note = |ids: &[&str], done| {
            let ids: Vec<String> = ids.iter().map(|s| (*s).to_owned()).collect();
            note(&paths, &cfg, &ids, done, now)
        };
        assert_eq!(note(&["aaaaaaaaaa"], true).code, status::EXIT_NONE);
        paths.save_board(&s.board).unwrap();
        paths.save_pulse(&s.pulse).unwrap();
        assert_eq!(
            note(&["aaaaaaaaaa", "x"], true).code,
            status::EXIT_NOT_FOUND
        );
        assert!(paths.load_local().followups.is_empty());
        let a = note(&["aaaaaaaaaa", "cccccccccc"], true);
        assert_eq!(
            a.out,
            "aaaaaaaaaa  done  cli-tool #12\ncccccccccc  done  web-app #142\n"
        );
        assert_eq!(paths.load_local().followups.len(), 2);
        note(&["aaaaaaaaaa"], false);
        assert_eq!(paths.load_local().followups.len(), 1);
        let ask = Ask {
            json: true,
            ..Ask::default()
        };
        let v: Value = serde_json::from_str(&answer(&paths, &cfg, &ask, now).out).unwrap();
        assert_eq!(ids(&v), ["bbbbbbbbbb", "aaaaaaaaaa"]);
    }

    /// Only what an agent has to look at itself is called a hint.
    #[test]
    fn hints_end_once_it_is_known() {
        let now = 1_800_000_000;
        let mut s = saved(now);
        let web = s.board.prs.iter_mut().find(|p| p.number == 139).unwrap();
        web.created_at += 1;
        web.detail.as_mut().unwrap().mentions = vec![Mention {
            repo: String::new(),
            number: 142,
            place: None,
        }];
        later::connect(&mut s.board);
        let hint = |v: &Value| v["followups"][0]["maybe"][0]["number"].clone();
        let one = |a: &mut Ask| a.target = Some("cccccccccc".into());
        assert_eq!(hint(&ask(&s, now, one).1), 139);
        let pr = s.board.prs.iter().find(|p| p.number == 142).unwrap();
        let done = Edit {
            pr: pr.id.clone(),
            all: later::all(pr).to_vec(),
            ids: vec!["cccccccccc".into()],
            done: true,
            at: now,
        };
        done.apply(&mut s.local);
        assert_eq!(hint(&ask(&s, now, one).1), Value::Null);
    }
}
