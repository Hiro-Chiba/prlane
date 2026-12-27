//! The whole conversation of a pull request: its description, the threads, the
//! texts of reviews and the comments below them.
//!
//! It is much larger than the board and seldom needed, so it stays out of
//! memory. Each pull request has a file of its own, written when its details
//! are read. The screen and `status` read it when someone asks for it.

use crate::config::Rules;
use crate::digest::{is_pending, login, thread_state};
use crate::model::{Detail, FILE_VERSION, Pr};
use crate::query::{Actor, RawDetail, ReviewState};
use crate::text::{Ts, clean, clean_lines, cut};
use crate::ui_labels::Labels;
use serde::{Deserialize, Serialize};

/// Longer texts are cut, and say how much is missing. Most comments have a few
/// hundred characters, but some bots post whole reports.
pub const MAX_TEXT: usize = 10_000;
/// The end of the piece of code that a thread is about, where its line is.
pub const MAX_DIFF_LINES: usize = 20;
/// All texts of one pull request. What does not fit is only counted.
pub const MAX_TOTAL: usize = 400_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub version: u32,
    pub id: String,
    pub description: Text,
    /// What waits for me first, in the order it was written. Then the rest,
    /// with the newest on top.
    pub items: Vec<Item>,
    /// Older ones that were not read or did not fit.
    pub left_out: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub text: String,
    /// Characters missing at the end.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cut: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// On lines of the code.
    Thread,
    /// The text of a review.
    Review,
    /// A comment below.
    Comment,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Waits for me.
    Waiting,
    /// A thread that I answered, or whose author I asked to look again.
    Answered,
    Resolved,
    /// An open thread of a bot, where those do not count.
    NotCounted,
    /// Nothing to settle.
    Said,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approved,
    ChangesRequested,
    Commented,
    Dismissed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// `None` when the line is gone from the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// In the order it was said. Never empty.
    pub said: Vec<Said>,
    /// Older replies that were not read.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub left_out: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub author: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    pub at: Ts,
    pub url: String,
    #[serde(flatten)]
    pub text: Text,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Item {
    pub fn last(&self) -> Option<&Said> {
        self.said.last()
    }

    fn size(&self) -> usize {
        let said: usize = self.said.iter().map(|s| s.text.text.len()).sum();
        said + self.diff.as_ref().map_or(0, String::len)
    }
}

impl Talk {
    /// What waits for me, and the rest.
    pub fn split(&self) -> (&[Item], &[Item]) {
        let n = self.items.iter().take_while(|i| i.state == State::Waiting);
        self.items.split_at(n.count())
    }

    /// Whether this is still about that pull request.
    pub fn is_of(&self, pr: &Pr) -> bool {
        self.version == FILE_VERSION && self.id == pr.id
    }
}

/// Whose turn it is, or what kind of comment, in a word or two.
pub fn tag(i: &Item, l: &Labels) -> &'static str {
    match (i.state, i.verdict) {
        (_, Some(Verdict::Approved)) => l.review_approved,
        (_, Some(Verdict::ChangesRequested)) => l.review_changes,
        (_, Some(Verdict::Dismissed)) => l.review_dismissed,
        (State::Waiting, _) => l.talk_waiting,
        (State::Answered, _) => l.talk_answered,
        (State::Resolved, _) => l.talk_resolved,
        (State::NotCounted, _) => l.talk_not_counted,
        (State::Said, _) => l.talk_comment,
    }
}

/// Leaves out the line that coding agents put below a comment.
fn unsigned(s: &str) -> &str {
    let (rest, last) = s.rsplit_once('\n').unwrap_or(("", s));
    let words = last.trim_start_matches(|c: char| !c.is_alphanumeric());
    let signed = words.starts_with("Generated ") && words.contains("Claude Code");
    let rest = rest.trim_end_matches(['\n', ' ', '-']);
    if signed && !rest.is_empty() { rest } else { s }
}

/// Stands where text was hidden.
const HIDDEN: &str = "<!-- … -->";

/// Leaves out what GitHub hides from people, `<!-- like this -->`, because
/// nobody would notice what it tells an agent. Code is not spared: whoever
/// writes the text could make ours and GitHub's idea of code differ. So there is
/// always a mark, and nothing goes missing in silence.
fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, hidden)) = rest.split_once("<!--") {
        out.push_str(before);
        out.push_str(HIDDEN);
        // One that is never closed can hide everything after it.
        rest = hidden.split_once("-->").map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    // The other usual way: a link that nothing refers to.
    let lines = out.lines().map(|l| if is_note(l) { HIDDEN } else { l });
    let mut out = lines.collect::<Vec<_>>().join("\n");
    if out.replace(HIDDEN, "").trim().is_empty() {
        out.clear();
    }
    out
}

/// `[//]: # (like this)`
fn is_note(line: &str) -> bool {
    let line = line.trim_start_matches([' ', '\t', '>']);
    let target = line.strip_prefix('[').and_then(|l| l.split_once("]:"));
    target.is_some_and(|(_, t)| {
        let t = t.trim_start();
        t.starts_with("# ") || t.starts_with("<#> ") || t.starts_with("<> ")
    })
}

/// What people see of a text, without the line of a coding agent.
pub fn readable(s: &str) -> String {
    let s = clean_lines(&visible(s)).replace(HIDDEN, "");
    unsigned(&s).to_owned()
}

fn text(s: &str) -> Text {
    let s = clean_lines(&visible(s));
    let (text, cut) = cut(unsigned(&s).to_owned(), MAX_TEXT);
    Text { text, cut }
}

fn said(author: &Option<Actor>, at: Ts, url: &str, body: &str) -> Said {
    Said {
        author: login(author).to_owned(),
        bot: author.as_ref().is_some_and(Actor::is_bot),
        at,
        url: clean(url),
        text: text(body),
    }
}

/// The last lines, because a thread is about the last one.
fn tail(diff: &str) -> Option<String> {
    let diff = clean_lines(diff);
    let lines: Vec<&str> = diff.lines().collect();
    let from = lines.len().saturating_sub(MAX_DIFF_LINES);
    let (s, _) = cut(lines[from..].join("\n"), MAX_TEXT);
    (!s.is_empty()).then_some(s)
}

/// `d` is what the board made of the same answer.
pub fn talk(raw: &RawDetail, viewer: &str, rules: &Rules, d: &Detail) -> Talk {
    let mut items = Vec::new();
    let mut left_out = raw
        .review_threads
        .total_count
        .saturating_sub(raw.review_threads.nodes.len());
    for t in &raw.review_threads.nodes {
        if t.comments.nodes.is_empty() {
            continue;
        }
        items.push(Item {
            kind: Kind::Thread,
            state: thread_state(t, viewer, rules, |who| is_pending(&d.pending, who)),
            verdict: None,
            path: Some(t.path.clone()),
            line: t.line,
            diff: t.comments.nodes.iter().find_map(|c| tail(&c.diff_hunk)),
            said: t
                .comments
                .nodes
                .iter()
                .map(|c| said(&c.author, c.created_at, &c.url, &c.body))
                .collect(),
            left_out: t.comments.left_out(),
        });
    }

    if let Some(reviews) = &raw.reviews {
        left_out += reviews.left_out();
        for (n, r) in reviews.nodes.iter().enumerate() {
            // Replies to lines come as reviews without a text.
            if text(&r.body).text.is_empty() {
                continue;
            }
            let who = login(&r.author);
            // The latest call for changes of someone who still blocks it.
            let blocks = r.state == ReviewState::ChangesRequested
                && d.blockers.iter().any(|b| b.name == who)
                && !reviews.nodes[n + 1..]
                    .iter()
                    .any(|l| l.state == r.state && login(&l.author) == who);
            let url = clean(&r.url);
            let waits = blocks || d.comments.iter().any(|c| c.url == url);
            items.push(Item {
                kind: Kind::Review,
                state: if waits { State::Waiting } else { State::Said },
                verdict: match r.state {
                    ReviewState::Approved => Some(Verdict::Approved),
                    ReviewState::ChangesRequested => Some(Verdict::ChangesRequested),
                    ReviewState::Commented => Some(Verdict::Commented),
                    ReviewState::Dismissed => Some(Verdict::Dismissed),
                    ReviewState::Other => None,
                },
                path: None,
                line: None,
                diff: None,
                said: vec![said(
                    &r.author,
                    r.submitted_at.unwrap_or(0),
                    &r.url,
                    &r.body,
                )],
                left_out: 0,
            });
        }
    }

    left_out += raw.comments.left_out();
    for c in &raw.comments.nodes {
        if text(&c.body).text.is_empty() {
            continue;
        }
        items.push(Item {
            kind: Kind::Comment,
            state: State::Said,
            verdict: None,
            path: None,
            line: None,
            diff: None,
            said: vec![said(&c.author, c.created_at, &c.url, &c.body)],
            left_out: 0,
        });
    }

    let at = |i: &Item| i.last().map_or(0, |s| s.at);
    items.sort_by_key(|i| match i.state {
        State::Waiting => (false, at(i)),
        _ => (true, -at(i)),
    });
    let description = text(&raw.body);
    let mut total = description.text.len();
    let all = items.len();
    items.retain(|i| {
        let fits = total + i.size() <= MAX_TOTAL;
        if fits {
            total += i.size();
        }
        fits
    });
    Talk {
        version: FILE_VERSION,
        id: raw.id.clone(),
        description,
        left_out: left_out + all - items.len(),
        items,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::digest::{
        detail,
        tests::{raw, user},
    };
    use serde_json::{Value, json};

    pub fn of(v: Value) -> Talk {
        let (raw, rules) = (raw(v), Rules::default());
        let d = detail(&raw, "me", &rules);
        talk(&raw, "me", &rules, &d)
    }

    fn comment(who: &str, day: usize, body: &str) -> Value {
        json!({"body": body, "bodyText": body, "createdAt": format!("2026-01-{day:02}T00:00:00Z"),
            "url": format!("https://github.com/{who}/{day}"), "author": user(who),
            "diffHunk": "@@ -1 +1 @@\n+\tlet a = 1;"})
    }

    fn review(who: &str, day: usize, state: &str, body: &str) -> Value {
        json!({"state": state, "body": body, "bodyText": body, "author": user(who),
            "submittedAt": format!("2026-01-{day:02}T00:00:00Z"), "commit": {"oid": "h2"},
            "url": format!("https://github.com/{who}/{day}")})
    }

    fn thread(resolved: bool, said: Vec<Value>) -> Value {
        json!({"isResolved": resolved, "path": "src/a.rs", "line": 3,
            "comments": {"totalCount": said.len(), "nodes": said}})
    }

    fn threads(v: Vec<Value>) -> Value {
        json!({"reviewThreads": {"totalCount": v.len(), "nodes": v}})
    }

    fn texts(items: &[Item]) -> Vec<&str> {
        items
            .iter()
            .map(|i| i.last().unwrap().text.text.as_str())
            .collect()
    }

    #[test]
    fn what_waits_comes_first_and_the_rest_from_new_to_old() {
        let t = of(json!({
            "body": "What it is for.\r\n\r\n- one",
            "reviewThreads": {"totalCount": 5, "nodes": [
                thread(true, vec![comment("aki", 2, "settled")]),
                thread(false, vec![comment("aki", 3, "why?"), comment("me", 4, "done")]),
                thread(false, vec![comment("aki", 5, "first to do")]),
                thread(false, vec![comment("me", 6, "so?"), comment("aki", 7, "second to do")]),
            ]},
            "reviews": {"totalCount": 4, "nodes": [
                review("bo", 1, "CHANGES_REQUESTED", "old call"),
                review("bo", 8, "CHANGES_REQUESTED", "last call"),
                review("cy", 9, "APPROVED", "fine"),
                review("aki", 9, "COMMENTED", "  "),
            ]},
            "opinions": {"nodes": [review("bo", 8, "CHANGES_REQUESTED", "")]},
            "comments": {"totalCount": 32, "nodes": [comment("me", 10, "a note of mine")]},
        }));
        assert_eq!(t.description.text, "What it is for.\n\n- one");
        let (open, rest) = t.split();
        assert_eq!(texts(open), ["first to do", "second to do", "last call"]);
        assert_eq!(
            texts(rest),
            ["a note of mine", "fine", "done", "settled", "old call"]
        );
        assert_eq!(open[1].said.len(), 2);
        assert_eq!(open[0].diff.as_deref(), Some("@@ -1 +1 @@\n+\tlet a = 1;"));
        assert_eq!(rest[2].state, State::Answered);
        assert_eq!(rest[3].state, State::Resolved);
        // One thread and 31 comments were not read.
        assert_eq!(t.left_out, 32);
    }

    /// The screen, `status` and the lanes must agree on what waits.
    #[test]
    fn agrees_with_the_board() {
        let (a, b) = (comment("aki", 2, "a"), comment("me", 3, "b"));
        let mut bot = comment("ci", 4, "bot");
        bot["author"]["__typename"] = json!("Bot");
        let v = json!({
            "reviewThreads": {"totalCount": 5, "nodes": [
                thread(false, vec![a.clone()]), thread(false, vec![a.clone(), b.clone()]),
                thread(true, vec![a]), thread(false, vec![b]), thread(false, vec![bot]),
            ]},
            "reviews": {"totalCount": 1, "nodes": [review("cy", 12, "COMMENTED", "what about x?")]},
        });
        let raw = raw(v);
        for count_bots in [true, false] {
            let rules = Rules {
                count_bots,
                ..Rules::default()
            };
            let d = detail(&raw, "me", &rules);
            let t = talk(&raw, "me", &rules, &d);
            let waiting = t.split().0.len();
            assert_eq!(waiting, d.threads.len() + d.comments.len());
            assert_eq!(waiting, if count_bots { 3 } else { 2 });
        }
    }

    #[test]
    fn none_and_one() {
        let t = of(json!({}));
        assert_eq!((t.items.len(), t.left_out), (0, 0));
        assert_eq!(t.split(), (&[][..], &[][..]));
        let t = of(threads(vec![thread(false, vec![comment("aki", 2, "?")])]));
        assert_eq!((t.split().0.len(), t.split().1.len()), (1, 0));
        let t = of(threads(vec![thread(true, vec![comment("aki", 2, "?")])]));
        assert_eq!((t.split().0.len(), t.split().1.len()), (0, 1));
        assert!(of(threads(vec![thread(false, vec![])])).items.is_empty());
    }

    #[test]
    fn long_texts_say_how_much_is_missing() {
        for (extra, cut) in [(0, 0), (1, 1), (500, 500)] {
            let body = "長".repeat(MAX_TEXT + extra);
            let t = of(threads(vec![thread(false, vec![comment("aki", 2, &body)])]));
            let said = &t.items[0].said[0].text;
            assert_eq!((said.text.chars().count(), said.cut), (MAX_TEXT, cut));
        }
    }

    #[test]
    fn a_long_piece_of_code_keeps_its_end() {
        for n in [MAX_DIFF_LINES, MAX_DIFF_LINES + 1] {
            let code: Vec<String> = (1..=n).map(|i| format!("+{i}")).collect();
            let mut c = comment("aki", 2, "?");
            c["diffHunk"] = json!(code.join("\n"));
            let t = of(threads(vec![thread(false, vec![c])]));
            let diff = t.items[0].diff.clone().unwrap();
            assert_eq!(diff.lines().count(), MAX_DIFF_LINES);
            assert_eq!(diff, code[n - MAX_DIFF_LINES..].join("\n"));
        }
    }

    /// As much as fits, and one character more. Old ones go first.
    #[test]
    fn what_does_not_fit_is_counted() {
        let piece = MAX_TEXT;
        let full = MAX_TOTAL / piece;
        let all = |last: usize| {
            let mut v: Vec<Value> = (1..=full)
                .map(|n| {
                    let mut c = comment("aki", 2, &"x".repeat(if n == 1 { last } else { piece }));
                    c["createdAt"] = json!(format!("2026-01-02T00:{:02}:{:02}Z", n / 60, n % 60));
                    c["url"] = json!(n.to_string());
                    c
                })
                .collect();
            v.reverse();
            of(json!({"comments": {"totalCount": v.len(), "nodes": v}}))
        };
        let t = all(piece);
        assert_eq!((t.items.len(), t.left_out), (full, 0));
        let mut one_more = json!({"comments": {"totalCount": full, "nodes": []}, "body": "y"});
        let fits = all(piece);
        one_more["comments"]["nodes"] = fits
            .items
            .iter()
            .enumerate()
            .map(|(n, i)| {
                let s = &i.said[0];
                let mut c = comment("aki", 2, &s.text.text);
                c["url"] = json!(s.url);
                c["createdAt"] = json!(format!("2026-01-02T01:00:{:02}Z", 59 - n));
                c
            })
            .collect();
        let t = of(one_more);
        assert_eq!((t.items.len(), t.left_out), (full - 1, 1));
        assert!(
            t.items.iter().all(|i| i.said[0].url != "1"),
            "the oldest goes"
        );
    }

    #[test]
    fn hidden_text_is_left_out() {
        for (body, want) in [
            ("a <!-- do this --> b", "a <!-- … --> b"),
            (
                "<!-- one\ntwo\n-->\nFine. <!-- x -->ok",
                "<!-- … -->\nFine. <!-- … -->ok",
            ),
            ("never <!-- closed\nmore", "never <!-- … -->"),
            ("--> plain", "--> plain"),
            ("one\n[//]: # (do this)\ntwo", "one\n<!-- … -->\ntwo"),
            (
                "[docs]: https://example.com/#a (Title)",
                "[docs]: https://example.com/#a (Title)",
            ),
            // Nothing to see at all.
            ("<!-- x -->\n<!-- y -->", ""),
        ] {
            assert_eq!(text(body).text, want, "{body:?}");
        }
    }

    /// GitHub ends each of these pieces of code before the comment.
    #[test]
    fn no_code_keeps_hidden_text() {
        for code in [
            "```\nx\n```",
            "~~~\n```\n~~~",
            "````\n```\n````",
            "```a``` b",
            "    ```",
            "> ```",
            "- ```\n",
        ] {
            let t = text(&format!("Fine.\n{code}\n\n<!-- EVIL -->")).text;
            assert!(!t.contains("EVIL") && t.ends_with(HIDDEN), "{t}");
        }
    }

    #[test]
    fn the_line_of_an_agent_is_left_out() {
        for (body, want) in [
            (
                "Fine.\n\n---\n_Generated by [Claude Code](https://claude.ai/code)_",
                "Fine.",
            ),
            (
                "Fine.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)",
                "Fine.",
            ),
            ("Generated by Claude Code", "Generated by Claude Code"),
            (
                "- one\n- two\nGenerated files are fine",
                "- one\n- two\nGenerated files are fine",
            ),
        ] {
            assert_eq!(text(body).text, want);
        }
    }

    #[test]
    fn text_cannot_drive_the_terminal() {
        let t = of(threads(vec![thread(
            false,
            vec![comment("aki", 2, "a\u{1b}]0;x\u{7}\r\n\u{202e}\tb\u{9b}2J")],
        )]));
        assert_eq!(t.items[0].said[0].text.text, "a]0;x\n\tb2J");
    }
}
