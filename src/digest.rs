//! Reduces GitHub's answers to the facts the board needs. No input or output here.

use crate::classify::{Ci, Facts, Reason};
use crate::config::Rules;
use crate::model::{Check, Detail, Followup, Note, Pr, Who};
use crate::query::{Actor, Context, RawChecks, RawDetail, Review, ReviewState, Reviewer};
use crate::text::{self, Ts, clean, excerpt};
use crate::ui_labels::Labels;
use std::collections::HashMap;

const EXCERPT_CHARS: usize = 160;
const MAX_NOTES: usize = 30;
const MAX_CHECKS: usize = 10;

/// GitHub shows accounts that no longer exist as `ghost`.
fn login(a: &Option<Actor>) -> &str {
    a.as_ref().map_or("ghost", |a| &a.login)
}

fn reviewer_name(r: &Reviewer) -> String {
    clean(r.login.as_deref().or(r.name.as_deref()).unwrap_or(&r.kind))
}

/// Cuts out the part around a phrase such as "separate PR". Spaces and case do not matter.
pub fn find_followup(body: &str, patterns: &[String]) -> Option<String> {
    let body = clean(body);
    // Search without spaces, then map back to the original place.
    let mut squeezed = String::new();
    let mut origin = Vec::new();
    for (i, c) in body.chars().enumerate() {
        if c == ' ' {
            continue;
        }
        for l in c.to_lowercase() {
            squeezed.push(l);
            origin.push(i);
        }
    }
    patterns
        .iter()
        .map(|p| p.split_whitespace().collect::<String>().to_lowercase())
        .filter(|p| !p.is_empty())
        .filter_map(|p| squeezed.find(&p))
        .min()
        .map(|byte| {
            let at = origin[squeezed[..byte].chars().count()];
            excerpt(&body, Some(at), EXCERPT_CHARS)
        })
}

pub fn detail(raw: &RawDetail, viewer: &str, rules: &Rules) -> Detail {
    let is_me = |a: &Option<Actor>| a.as_ref().is_some_and(|a| a.login == viewer);

    let mut asked_at: HashMap<String, Ts> = HashMap::new();
    for ev in &raw.asked.nodes {
        if let (Some(r), Some(at)) = (&ev.requested_reviewer, ev.created_at) {
            let e = asked_at.entry(reviewer_name(r)).or_insert(at);
            *e = at.max(*e);
        }
    }
    let pending: Vec<Who> = raw
        .review_requests
        .iter()
        .flat_map(|n| &n.nodes)
        .map(|r| {
            // A team that this account may not see comes back empty.
            let r = r.requested_reviewer.as_ref();
            let name = r.map(reviewer_name).unwrap_or_default();
            Who {
                at: asked_at.get(&name).copied(),
                team: r.is_none_or(|r| r.login.is_none()),
                name,
            }
        })
        .collect();
    let is_pending = |name: &str| pending.iter().any(|w| w.name == name);

    let opinions: Vec<&Review> = raw.opinions.iter().flat_map(|n| &n.nodes).collect();
    let who = |r: &&Review| Who {
        name: login(&r.author).to_owned(),
        team: false,
        at: r.submitted_at,
    };
    let blockers: Vec<Who> = opinions
        .iter()
        .filter(|r| r.state == ReviewState::ChangesRequested && !is_pending(login(&r.author)))
        .map(who)
        .collect();
    let approved: Vec<&&Review> = opinions
        .iter()
        .filter(|r| r.state == ReviewState::Approved)
        .collect();
    let approvals: Vec<Who> = approved.iter().map(|r| who(r)).collect();
    let pushed_after_approval = !approved.is_empty()
        && approved
            .iter()
            .all(|r| r.commit.as_ref().is_none_or(|c| c.oid != raw.head_ref_oid));

    let reviews: &[Review] = raw.reviews.as_ref().map_or(&[], |n| &n.nodes);
    let others = |r: &&Review| !is_me(&r.author);
    let reviewed = reviews
        .iter()
        .filter(others)
        .any(|r| r.author.as_ref().is_none_or(|a| !a.is_bot()));

    let threads: Vec<Note> = raw
        .review_threads
        .nodes
        .iter()
        .filter(|t| !t.is_resolved)
        .filter_map(|t| {
            let last = t.comments.nodes.last()?;
            // If I spoke last, or asked that person to look again, it is their turn.
            if is_me(&last.author) || is_pending(login(&last.author)) {
                return None;
            }
            let bot = last.author.as_ref().is_some_and(Actor::is_bot);
            if bot && !rules.count_bots {
                return None;
            }
            Some(Note {
                author: login(&last.author).to_owned(),
                bot,
                path: Some(t.path.clone()),
                line: t.line,
                at: last.created_at,
                url: clean(&last.url),
                excerpt: excerpt(&clean(&last.body_text), None, EXCERPT_CHARS),
            })
        })
        .collect();

    // Reviews with only a text. Settled once I write something or push.
    let my_last = [
        raw.commits.nodes.last().map(|c| c.commit.committed_date),
        raw.comments
            .nodes
            .iter()
            .filter(|c| is_me(&c.author))
            .map(|c| c.created_at)
            .max(),
        reviews
            .iter()
            .filter(|r| is_me(&r.author))
            .filter_map(|r| r.submitted_at)
            .max(),
    ]
    .into_iter()
    .flatten()
    .max()
    .unwrap_or(0);
    let mut last_by: HashMap<&str, &Review> = HashMap::new();
    for r in reviews.iter().filter(others) {
        // Replies to lines come with an empty text and are counted as threads.
        if r.state == ReviewState::Commented && r.body_text.trim().is_empty() {
            continue;
        }
        last_by.insert(login(&r.author), r);
    }
    let mut comments: Vec<Note> = last_by
        .into_values()
        .filter(|r| r.state == ReviewState::Commented)
        .filter(|r| r.author.as_ref().is_none_or(|a| !a.is_bot()))
        .filter(|r| r.submitted_at.is_some_and(|at| at > my_last))
        .filter(|r| !is_pending(login(&r.author)))
        .map(|r| Note {
            author: login(&r.author).to_owned(),
            bot: false,
            path: None,
            line: None,
            at: r.submitted_at.unwrap_or(0),
            url: clean(&r.url),
            excerpt: excerpt(&clean(&r.body_text), None, EXCERPT_CHARS),
        })
        .collect();
    comments.sort_by_key(|c| c.at);

    let mut followups = Vec::new();
    for r in reviews.iter().filter(others) {
        if r.author.as_ref().is_some_and(Actor::is_bot) {
            continue;
        }
        if let Some(e) = find_followup(&r.body_text, &rules.followup_phrases) {
            followups.push(Followup {
                author: login(&r.author).to_owned(),
                url: clean(&r.url),
                excerpt: e,
            });
        }
    }
    for t in raw.review_threads.nodes.iter().filter(|t| !t.is_resolved) {
        let hit = t.comments.nodes.iter().find_map(|c| {
            if is_me(&c.author) || c.author.as_ref().is_some_and(Actor::is_bot) {
                return None;
            }
            find_followup(&c.body_text, &rules.followup_phrases).map(|e| (c, e))
        });
        if let Some((c, e)) = hit {
            followups.push(Followup {
                author: login(&c.author).to_owned(),
                url: clean(&c.url),
                excerpt: e,
            });
        }
    }

    let hold_label = raw
        .labels
        .iter()
        .flat_map(|n| &n.nodes)
        .find(|l| {
            rules
                .hold_labels
                .iter()
                .any(|h| h.to_lowercase() == l.name.to_lowercase())
        })
        .map(|l| l.name.clone());

    let mut threads = threads;
    let mut threads_truncated = raw.review_threads.total_count > raw.review_threads.nodes.len();
    if threads.len() > MAX_NOTES {
        threads.truncate(MAX_NOTES);
        threads_truncated = true;
    }
    followups.truncate(MAX_NOTES);
    Detail {
        blockers,
        approvals,
        pending,
        reviewed,
        pushed_after_approval,
        threads,
        threads_truncated,
        comments,
        followups,
        hold_label,
        missing: false,
    }
}

/// Keeps only the checks that failed.
pub fn failed_checks(raw: &RawChecks) -> Vec<Check> {
    let mut out: Vec<Check> = Vec::new();
    for c in raw
        .status_check_rollup
        .iter()
        .flat_map(|r| &r.contexts.nodes)
    {
        let check = match c {
            Context::CheckRun {
                name,
                conclusion: Some(c),
                details_url,
            } if matches!(
                c.as_str(),
                "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE"
            ) =>
            {
                Check {
                    name: name.clone(),
                    url: details_url.as_deref().map(clean),
                }
            }
            Context::StatusContext {
                context,
                state,
                target_url,
            } if matches!(state.as_str(), "FAILURE" | "ERROR") => Check {
                name: context.clone(),
                url: target_url.as_deref().map(clean),
            },
            _ => continue,
        };
        if !out.iter().any(|o| o.name == check.name) {
            out.push(check);
        }
    }
    out.truncate(MAX_CHECKS);
    out
}

/// Turns a card into the facts for the rules. `None` until the details are here.
pub fn facts(pr: &Pr, viewer: &str) -> Option<Facts> {
    let blank = Detail::default();
    let d = match &pr.detail {
        Some(d) => d,
        None if pr.state != crate::classify::PrState::Open => &blank,
        None => return None,
    };
    Some(Facts {
        state: pr.state,
        draft: pr.draft,
        ci: pr.ci,
        merge: pr.merge,
        decision: pr.decision,
        blockers: d.blockers.len(),
        approvals: d.approvals.len(),
        // Without details, do not claim that nobody was asked.
        pending: d.pending.len() + usize::from(d.missing),
        threads: d.threads.len(),
        comments: d.comments.len(),
        reviewed: d.reviewed,
        solo: pr
            .repo
            .split('/')
            .next()
            .is_some_and(|o| o.eq_ignore_ascii_case(viewer)),
        parent_open: pr.parent.is_some(),
        queued: pr.queued,
    })
}

/// Since when it has been like this. If someone waits for me, it counts from their comment.
pub fn since(pr: &Pr, reason: Reason) -> Ts {
    let Some(d) = &pr.detail else {
        return pr.merged_at.unwrap_or(pr.updated_at);
    };
    let oldest = |v: &[Who]| v.iter().filter_map(|w| w.at).min();
    let waiting_on_me = [
        oldest(&d.blockers),
        d.threads.iter().map(|t| t.at).min(),
        d.comments.iter().map(|c| c.at).min(),
    ]
    .into_iter()
    .flatten()
    .min();
    match reason {
        Reason::Merged => pr.merged_at,
        Reason::Draft => Some(pr.created_at),
        Reason::AwaitingReview | Reason::AwaitingRereview => oldest(&d.pending),
        Reason::Approved | Reason::CheckingMerge | Reason::InMergeQueue | Reason::ParentOpen => {
            d.approvals.iter().filter_map(|w| w.at).max()
        }
        Reason::ChangesRequested
        | Reason::OpenThreads
        | Reason::OpenComments
        | Reason::Conflict
        | Reason::CiFailed => waiting_on_me,
        _ => None,
    }
    .unwrap_or(pr.entered_at)
}

/// People, in the words of the chosen language.
pub fn people(v: &[Who], l: &Labels) -> String {
    let one = |w: &Who| match (w.team, w.name.as_str()) {
        (_, "") => l.hidden_team.to_owned(),
        (true, n) => n.to_owned(),
        (false, "ghost") => l.former_user.to_owned(),
        (false, n) => (l.person)(n),
    };
    match v {
        [] => String::new(),
        [w] => one(w),
        [w, rest @ ..] => (l.and_others)(&one(w), rest.len()),
    }
}

/// What a card says under its title: the situation, then how long it has lasted.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub what: String,
    /// Other things going on.
    pub also: Vec<String>,
    pub wait: Option<String>,
    /// `what` in a few cells.
    pub short: String,
    /// Cells of the longest usual `wait`.
    pub wait_room: usize,
    /// `short` is somebody's name, which can be of any length.
    pub is_name: bool,
}

pub const SEP: &str = " · ";

impl Line {
    pub fn joined(&self) -> String {
        let mut parts = vec![self.what.as_str()];
        parts.extend(self.also.iter().map(String::as_str));
        parts.extend(self.wait.as_deref());
        parts.join(SEP)
    }

    /// The words on the left and the wait on the right, for a row of `max`
    /// cells. The side notes go first, then the long wording. Where even the
    /// short one leaves no room, a name is cut but a reason stays whole, and
    /// the wait goes.
    pub fn fitted(&self, max: usize) -> (String, Option<&str>) {
        let wait = self.wait.as_deref();
        let room = max.saturating_sub(wait.map_or(0, |w| text::width(w) + 1));
        // The long wording must fit beside any age. Otherwise cards with the
        // same reason would differ, and change their words as they get older.
        let steady = room.min(max.saturating_sub(self.wait_room + 1));
        let mut full = vec![self.what.as_str()];
        full.extend(self.also.iter().map(String::as_str));
        let fits = [full.join(SEP), self.what.clone(), self.short.clone()]
            .into_iter()
            .enumerate()
            .find(|(i, s)| text::width(s) <= if *i < 2 { steady } else { room })
            .map(|(_, s)| s);
        match fits {
            Some(s) => (s, wait),
            None if self.is_name && room >= 5 => (self.short.clone(), wait),
            None => (self.short.clone(), None),
        }
    }
}

pub fn why(pr: &Pr, now: Ts, l: &Labels) -> Line {
    let short = &l.short;
    let same = |s: &str| (s.to_owned(), s.to_owned());
    let two = |long: &str, brief: &str| (long.to_owned(), brief.to_owned());
    let Some(reason) = pr.reason else {
        let (what, short) = same(l.loading);
        return Line {
            what,
            also: vec![],
            wait: None,
            short,
            wait_room: 0,
            is_name: false,
        };
    };
    let blank = Detail::default();
    let d = pr.detail.as_ref().unwrap_or(&blank);
    let (what, brief) = match reason {
        Reason::Conflict => two(l.conflict, short.conflict),
        Reason::CiFailed => match pr.failed_checks.as_slice() {
            [] => two(l.ci_failed, short.ci_failed),
            [one] => ((l.ci_failed_one)(&one.name), short.ci_failed.to_owned()),
            many => ((l.ci_failed_many)(many.len()), short.ci_failed.to_owned()),
        },
        Reason::ChangesRequested if d.threads.is_empty() => {
            let long = if d.blockers.is_empty() {
                l.changes_requested.to_owned()
            } else {
                (l.changes_requested_by)(&people(&d.blockers, l))
            };
            (long, short.changes_requested.to_owned())
        }
        Reason::ChangesRequested | Reason::OpenThreads => {
            let n = d.threads.len();
            let long = if d.threads_truncated {
                (l.threads_or_more)(n)
            } else {
                (l.threads)(n)
            };
            (long, (short.comments)(n))
        }
        Reason::OpenComments => {
            let n = d.comments.len();
            ((l.comments)(n), (short.comments)(n))
        }
        Reason::Behind => two(l.behind, short.behind),
        Reason::Blocked => two(l.blocked, short.blocked),
        Reason::NoReviewer => two(l.no_reviewer, short.no_reviewer),
        Reason::RereviewNotRequested => two(l.rereview_not_requested, short.rereview_not_requested),
        Reason::Draft => same(l.draft),
        Reason::AwaitingReview | Reason::AwaitingRereview if d.missing => {
            two(l.details_missing, short.details_missing)
        }
        Reason::AwaitingReview => {
            let brief = match d.pending.as_slice() {
                [w] if !w.team && !w.name.is_empty() => w.name.clone(),
                [w, rest @ ..] if !w.team && !w.name.is_empty() => {
                    (l.and_others)(&w.name, rest.len())
                }
                v => people(v, l),
            };
            (people(&d.pending, l), brief)
        }
        Reason::AwaitingRereview => (
            (l.rereview_by)(&people(&d.pending, l)),
            short.rereview.to_owned(),
        ),
        Reason::CiRunning if d.approvals.is_empty() => two(l.ci_running, short.ci_running),
        Reason::CiRunning => two(l.approved_ci_running, short.ci_running),
        Reason::CheckingMerge => two(l.checking_merge, short.checking_merge),
        Reason::ParentOpen => {
            let n = pr.parent.unwrap_or(0);
            ((l.parent_first)(n), (short.parent_first)(n))
        }
        Reason::InMergeQueue => two(l.in_merge_queue, short.in_merge_queue),
        Reason::Approved if pr.ci == Ci::None => two(l.approved_no_ci, short.approved),
        Reason::Approved => two(l.approved, short.approved),
        Reason::NoReviewNeeded if pr.ci == Ci::None => {
            two(l.no_review_needed, short.no_review_needed)
        }
        Reason::NoReviewNeeded => two(l.no_review_needed, short.no_review_needed),
        Reason::Merged => two(l.merged, short.merged),
    };
    let mut also: Vec<&str> = Vec::new();
    for r in &pr.also {
        match r {
            Reason::Conflict => also.push(l.conflict),
            Reason::CiFailed => also.push(l.ci_failed),
            Reason::ChangesRequested => also.push(l.changes_requested),
            // Already said by the count, or by the request for changes.
            Reason::OpenThreads
                if reason == Reason::ChangesRequested
                    || pr.also.contains(&Reason::ChangesRequested) => {}
            Reason::OpenThreads => also.push(l.also_threads),
            Reason::OpenComments => also.push(l.also_comments),
            Reason::CiRunning => also.push(l.ci_running),
            _ => {}
        }
    }
    if reason == Reason::Approved && d.pushed_after_approval {
        also.push(l.pushed_after_approval);
    }
    Line {
        what,
        also: also.into_iter().map(str::to_owned).collect(),
        wait: if reason == Reason::Merged {
            pr.merged_at.map(text::hm)
        } else {
            Some(text::span(now - pr.since, l))
        },
        short: brief,
        wait_room: text::width(&(l.hours)(23)),
        is_name: reason == Reason::AwaitingReview && !d.missing,
    }
}

/// Leaves out a prefix such as `fix(search): `, which fills a narrow card
/// without telling much.
pub fn without_prefix(title: &str) -> &str {
    let kind = title
        .find(|c: char| !c.is_ascii_lowercase())
        .unwrap_or(title.len());
    let rest = &title[kind..];
    let rest = match rest.strip_prefix('(') {
        Some(r) => r.split_once(')').map_or("", |(_, r)| r),
        None => rest,
    };
    match rest.strip_prefix('!').unwrap_or(rest).strip_prefix(": ") {
        Some(r) if (2..=10).contains(&kind) && !r.trim().is_empty() => r.trim_start(),
        _ => title,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn raw(v: serde_json::Value) -> RawDetail {
        let mut base = json!({
            "id": "P1", "headRefOid": "h2",
            "commits": {"nodes": [{"commit": {"committedDate": "2026-01-10T00:00:00Z"}}]},
            "reviews": {"nodes": []}, "opinions": {"nodes": []},
            "reviewRequests": {"nodes": []}, "asked": {"nodes": []},
            "labels": {"nodes": []}, "comments": {"nodes": []},
            "reviewThreads": {"totalCount": 0, "nodes": []}
        });
        for (k, val) in v.as_object().unwrap() {
            base[k] = val.clone();
        }
        serde_json::from_value(base).unwrap()
    }
    fn user(name: &str) -> serde_json::Value {
        json!({"__typename": "User", "login": name})
    }
    fn review(name: &str, state: &str, day: u32, body: &str) -> serde_json::Value {
        json!({"state": state, "bodyText": body, "submittedAt": format!("2026-01-{day:02}T00:00:00Z"),
               "url": "https://github.com/x", "author": user(name), "commit": {"oid": "h1"}})
    }
    fn thread(resolved: bool, comments: &[(&str, &str)]) -> serde_json::Value {
        let c: Vec<_> = comments
            .iter()
            .map(|(a, b)| json!({"bodyText": b, "createdAt": "2026-01-11T00:00:00Z", "url": "u", "author": user(a)}))
            .collect();
        json!({"isResolved": resolved, "path": "src/a.ts", "line": 3, "comments": {"nodes": c}})
    }
    fn digest(v: serde_json::Value) -> Detail {
        detail(&raw(v), "me", &Rules::default())
    }

    #[test]
    fn threads_wait_on_the_last_speaker() {
        let d = digest(json!({"reviewThreads": {"totalCount": 4, "nodes": [
            thread(false, &[("aki", "ここは?")]),
            thread(false, &[("aki", "ここは?"), ("me", "直しました")]),
            thread(true, &[("aki", "済み")]),
            thread(false, &[("aki", "a"), ("me", "b"), ("aki", "まだです")]),
        ]}}));
        assert_eq!(d.threads.len(), 2);
        assert_eq!(d.threads[1].excerpt, "まだです");
    }

    #[test]
    fn prefix_goes_only_when_it_is_one() {
        for (title, want) in [
            ("fix(search): keep the order", "keep the order"),
            ("feat!: drop the old flag", "drop the old flag"),
            ("refactor(ui)!: 画面を分ける", "画面を分ける"),
            ("ci: Compare", "Compare"),
            ("Fix: keep", "Fix: keep"),
            ("fix", "fix"),
            ("fix(search)", "fix(search)"),
            ("fix(: x", "fix(: x"),
            ("検索: 直す", "検索: 直す"),
            ("see https://example.com", "see https://example.com"),
        ] {
            assert_eq!(without_prefix(title), want);
        }
    }

    #[test]
    fn hidden_entries_are_skipped() {
        let d = digest(json!({"reviewThreads": {"totalCount": 2, "nodes": [null,
            thread(false, &[("aki", "why?")])]}, "labels": null, "reviews": {"nodes": [null]}}));
        assert_eq!(d.threads.len(), 1);
    }

    #[test]
    fn asking_again_clears_that_reviewers_points() {
        let v = json!({
            "opinions": {"nodes": [review("aki", "CHANGES_REQUESTED", 11, "")]},
            "reviewThreads": {"totalCount": 2, "nodes": [
                thread(false, &[("aki", "直して")]), thread(false, &[("bo", "こっちも")])]}
        });
        let d = digest(v.clone());
        assert_eq!((d.blockers.len(), d.threads.len()), (1, 2));
        let mut v = v;
        v["reviewRequests"] = json!({"nodes": [{"requestedReviewer": user("aki")}]});
        v["asked"] = json!({"nodes": [
            {"createdAt": "2026-01-01T00:00:00Z", "requestedReviewer": user("aki")},
            {"createdAt": "2026-01-12T00:00:00Z", "requestedReviewer": user("aki")}]});
        let d = digest(v);
        assert_eq!((d.blockers.len(), d.threads.len()), (0, 1));
        assert_eq!(d.pending[0].at, text::parse_ts("2026-01-12T00:00:00Z"));
    }

    #[test]
    fn body_only_comment_review_needs_an_answer() {
        let r = json!({"nodes": [review("aki", "COMMENTED", 11, "全体に命名がずれています")]});
        assert_eq!(digest(json!({"reviews": r})).comments.len(), 1);
        // An answer in the conversation settles it.
        let d = digest(json!({"reviews": r, "comments": {"nodes": [
            {"createdAt": "2026-01-12T00:00:00Z", "author": user("me")}]}}));
        assert!(d.comments.is_empty());
        // So does a push.
        let d = digest(json!({"reviews": r, "commits": {"nodes": [
            {"commit": {"committedDate": "2026-01-13T00:00:00Z"}}]}}));
        assert!(d.comments.is_empty());
        // An approval by the same person ends the wait.
        let d = digest(json!({"reviews": {"nodes": [
            review("aki", "COMMENTED", 11, "気になる点"), review("aki", "APPROVED", 12, "")]}}));
        assert!(d.comments.is_empty());
        // An empty text, as with replies to lines, does not count.
        let d = digest(json!({"reviews": {"nodes": [review("aki", "COMMENTED", 11, " ")]}}));
        assert!(d.comments.is_empty() && d.reviewed);
    }

    #[test]
    fn bot_threads_count_but_bot_summaries_do_not() {
        let bot = json!({"__typename": "Bot", "login": "lintbot"});
        let mut r = review("x", "COMMENTED", 11, "まとめ");
        r["author"] = bot.clone();
        let mut t = thread(false, &[("x", "未使用の変数")]);
        t["comments"]["nodes"][0]["author"] = bot;
        let v =
            json!({"reviews": {"nodes": [r]}, "reviewThreads": {"totalCount": 1, "nodes": [t]}});
        let d = digest(v.clone());
        assert_eq!(
            (d.threads.len(), d.comments.len(), d.reviewed),
            (1, 0, false)
        );
        assert!(d.threads[0].bot);
        let quiet = Rules {
            count_bots: false,
            ..Rules::default()
        };
        assert!(detail(&raw(v), "me", &quiet).threads.is_empty());
    }

    #[test]
    fn followup_is_a_literal_match_on_others_words() {
        let p = Rules::default().followup_phrases;
        for hit in [
            "ここは別PRで大丈夫です",
            "別の PR でお願いします",
            "別 pr で",
            "別プルリクで",
        ] {
            assert!(find_followup(hit, &p).is_some(), "{hit}");
        }
        for miss in ["この別名PRは", "LGTM", "別の画面で確認"] {
            assert!(find_followup(miss, &p).is_none(), "{miss}");
        }
        let d = digest(json!({
            "reviews": {"nodes": [review("aki", "APPROVED", 11, "LGTM。検索は別PRで"), review("me", "COMMENTED", 11, "別PRでやります")]},
            "reviewThreads": {"totalCount": 2, "nodes": [
                thread(false, &[("aki", "命名は別PRで")]), thread(true, &[("aki", "別PRで")])]}
        }));
        assert_eq!(d.followups.len(), 2);
    }

    #[test]
    fn approval_on_an_old_commit_is_noted() {
        let mut v = json!({"opinions": {"nodes": [review("aki", "APPROVED", 11, "")]}});
        assert!(digest(v.clone()).pushed_after_approval);
        v["opinions"]["nodes"][0]["commit"]["oid"] = json!("h2");
        assert!(!digest(v).pushed_after_approval);
    }

    #[test]
    fn hold_label_ignores_case() {
        let d = digest(json!({"labels": {"nodes": [{"name": "Do Not Merge"}]}}));
        assert_eq!(d.hold_label.as_deref(), Some("Do Not Merge"));
    }

    #[test]
    fn only_failed_checks_remain() {
        let raw: RawChecks = serde_json::from_value(json!({"id": "P1", "statusCheckRollup": {"contexts": {"nodes": [
            {"__typename": "CheckRun", "name": "lint", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
            {"__typename": "CheckRun", "name": "lint", "conclusion": "FAILURE", "detailsUrl": "https://ci/2"},
            {"__typename": "CheckRun", "name": "test", "conclusion": null, "detailsUrl": null},
            {"__typename": "CheckRun", "name": "docs", "conclusion": "SKIPPED", "detailsUrl": null},
            {"__typename": "StatusContext", "context": "deploy", "state": "ERROR", "targetUrl": null}
        ]}}})).unwrap();
        let names: Vec<_> = failed_checks(&raw).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["lint", "deploy"]);
    }
}
