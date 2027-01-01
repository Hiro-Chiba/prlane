//! State of the board. Merges answers and notices changes. No input or output here.

use crate::classify::{Ci, Mergeability, PrState, classify};
use crate::config::Scope;
use crate::digest;
use crate::files::Local;
use crate::later;
use crate::model::{Aside, Board, Check, Detail, FILE_VERSION, Followup, Pr};
use crate::query::Light;
use crate::text::{DAY, Ts, day_start};
use std::cmp::Reverse;
use std::collections::HashMap;

/// How long follow-ups stay once they are done.
pub const KEEP_FOLLOWUP_SECS: i64 = 14 * DAY;
/// Merged pull requests that are kept for their follow-ups. The ones merged
/// first go when there are more.
pub const MAX_KEPT: usize = 200;

/// Whether something of it is still to be read.
fn is_unread(p: &Pr) -> bool {
    !p.in_sync() || p.detail.as_ref().is_some_and(|d| d.unread)
}

#[derive(Debug)]
pub struct Store {
    pub board: Board,
    /// Whether one full round is done. Before that, nothing counts as a change.
    primed: bool,
    /// What was noted here. Says which follow-ups are done.
    pub local: Local,
}

impl Store {
    /// Carries on from the saved board, which shows something at once and saves queries.
    pub fn new(host: &str, previous: Option<Board>, scope: &Scope) -> Store {
        let mut board = previous
            .filter(|b| b.version == FILE_VERSION)
            .unwrap_or_default();
        board.version = FILE_VERSION;
        for p in &mut board.prs {
            // Read by 0.1.5 or older, which knew less about follow-ups.
            let old = |d: &Detail| d.followups.iter().any(|f| f.id.is_empty());
            if p.detail.as_ref().is_some_and(old) {
                p.detail_key = 0;
            }
        }
        let mut s = Store {
            board,
            primed: false,
            local: Local::default(),
        };
        if s.board.host != host {
            s.clear();
            s.board = Board {
                version: FILE_VERSION,
                host: host.to_owned(),
                aside: std::mem::take(&mut s.board.aside),
                ..Board::default()
            };
        }
        s.limit(scope);
        s
    }

    /// Whether a list of GitHub would not bring it back, although something on
    /// it is left to do.
    fn is_kept(&self, p: &Pr) -> bool {
        p.state == PrState::Merged && later::left(p, &self.local).0 > 0
    }

    fn put_aside(&mut self, pr: Pr) {
        // An open one may be merged meanwhile, with an approval that nobody
        // read, and so may one that is merged already.
        if pr.state == PrState::Open || is_unread(&pr) || self.is_kept(&pr) {
            self.board.aside.push(Aside {
                host: self.board.host.clone(),
                viewer: self.board.viewer.clone(),
                pr,
            });
        }
    }

    fn clear(&mut self) {
        for p in std::mem::take(&mut self.board.prs) {
            self.put_aside(p);
        }
    }

    /// Only these repositories from now on. Brings back what was put aside.
    pub fn limit(&mut self, scope: &Scope) {
        let all = std::mem::take(&mut self.board.prs);
        let (stay, go) = all.into_iter().partition(|p| scope.includes(&p.repo));
        self.board.prs = stay;
        for p in go {
            self.put_aside(p);
        }
        let b = &mut self.board;
        let (back, mut aside): (Vec<Aside>, _) = std::mem::take(&mut b.aside)
            .into_iter()
            .partition(|a| a.host == b.host && a.viewer == b.viewer && scope.includes(&a.pr.repo));
        for mut p in back.into_iter().map(|a| a.pr) {
            if !b.prs.iter().any(|o| o.id == p.id) {
                // A lot may have happened since.
                p.detail_at = 0;
                b.prs.push(p);
            }
        }
        // A list still has the open ones, so they go first when there are too many.
        aside.sort_by_key(|a| (a.pr.state == PrState::Open, Reverse(a.pr.merged_at)));
        aside.truncate(MAX_KEPT);
        b.aside = aside;
    }

    /// Another account must not see the previous one's board.
    pub fn set_viewer(&mut self, login: &str) {
        if self.board.viewer != login {
            self.clear();
            self.board.organizations = None;
            self.board.month_merged_organizations = None;
            self.board.viewer = login.to_owned();
        }
    }

    pub fn is_primed(&self) -> bool {
        self.primed
    }

    pub fn prime(&mut self) {
        self.primed = true;
    }

    pub fn get(&self, id: &str) -> Option<&Pr> {
        self.board.prs.iter().find(|p| p.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Pr> {
        self.board.prs.iter_mut().find(|p| p.id == id)
    }

    /// GitHub does not show it any more. That may be for a while, such as
    /// without single sign-on, so a merged one stays while something on it is
    /// left to do. It is looked at again as if it had been read.
    pub fn hidden(&mut self, id: &str, now: Ts) {
        let Some(at) = self.board.prs.iter().position(|p| p.id == id) else {
            return;
        };
        if self.is_kept(&self.board.prs[at]) {
            let p = &mut self.board.prs[at];
            p.detail_key = p.light_key;
            p.detail_at = now;
        } else {
            self.board.prs.remove(at);
        }
    }

    pub fn apply_light(&mut self, l: Light) {
        let light_key = l.detail_key();
        let (state, ci, mut merge, decision) = (l.state(), l.ci(), l.merge(), l.decision());
        let Some(pr) = self.get_mut(&l.id) else {
            self.board.prs.push(Pr {
                id: l.id,
                repo: l.repository.name_with_owner,
                number: l.number,
                title: l.title,
                url: l.url,
                branch: l.head_ref_name,
                base: l.base_ref_name,
                head: l.head_ref_oid,
                state,
                draft: l.is_draft,
                created_at: l.created_at,
                updated_at: l.updated_at,
                merged_at: l.merged_at,
                ci,
                merge,
                merge_checking: false,
                decision,
                queued: l.is_in_merge_queue,
                comments_total: l.total_comments_count.unwrap_or(0),
                light_key,
                detail: None,
                detail_key: 0,
                detail_at: 0,
                failed_checks: Vec::new(),
                checks_at: 0,
                parent: None,
                column: None,
                reason: None,
                also: Vec::new(),
                since: l.updated_at,
                entered_at: l.updated_at,
                moved_at: 0,
            });
            return;
        };
        let same_head = pr.head == l.head_ref_oid;
        // Every merge makes GitHub work out mergeability again, and it says "unknown" for a
        // moment. Keep the last answer for the same commit so that cards do not jump back and forth.
        let checking =
            merge == Mergeability::Unknown && same_head && pr.merge != Mergeability::Unknown;
        if checking {
            merge = pr.merge;
        }
        if ci != Ci::Failed || pr.ci != Ci::Failed || !same_head {
            pr.failed_checks.clear();
            pr.checks_at = 0;
        }
        pr.repo = l.repository.name_with_owner;
        pr.title = l.title;
        pr.url = l.url;
        pr.branch = l.head_ref_name;
        pr.base = l.base_ref_name;
        pr.head = l.head_ref_oid;
        pr.state = state;
        pr.draft = l.is_draft;
        pr.updated_at = l.updated_at;
        pr.merged_at = l.merged_at;
        pr.ci = ci;
        pr.merge = merge;
        pr.merge_checking = checking;
        pr.decision = decision;
        pr.queued = l.is_in_merge_queue;
        pr.comments_total = l.total_comments_count.unwrap_or(0);
        pr.light_key = light_key;
    }

    pub fn apply_detail(&mut self, id: &str, detail: Detail, now: Ts) {
        self.apply_part(id, detail, now, |_| false, false);
    }

    /// An answer that had no room for everything. `unseen` says which
    /// follow-ups may be in the rest, and `more` that the rest comes next.
    pub fn apply_part(
        &mut self,
        id: &str,
        mut detail: Detail,
        now: Ts,
        unseen: impl Fn(&Followup) -> bool,
        more: bool,
    ) {
        if let Some(pr) = self.get_mut(id) {
            let old = pr.detail.take().unwrap_or_default();
            let merged = pr.state == PrState::Merged;
            later::carry_over(&mut detail.followups, &old.followups, merged, unseen);
            detail.maybe = old.maybe;
            // A merged one would leave the board before the rest is here.
            detail.unread = merged && more;
            pr.detail_key = pr.light_key;
            pr.detail = Some(detail);
            pr.detail_at = now;
        }
    }

    /// The details could not be read. Keeps the old ones, or marks them as missing.
    pub fn detail_failed(&mut self, id: &str, now: Ts) {
        if let Some(pr) = self.get_mut(id) {
            pr.detail_key = pr.light_key;
            pr.detail_at = now;
            let merged = pr.state == PrState::Merged;
            let d = pr.detail.get_or_insert_with(|| Detail {
                missing: true,
                ..Detail::default()
            });
            // It is tried again with the next look.
            d.unread = merged;
        }
    }

    pub fn apply_checks(&mut self, id: &str, checks: Vec<Check>, now: Ts) {
        if let Some(pr) = self.get_mut(id) {
            pr.failed_checks = checks;
            pr.checks_at = now;
        }
    }

    /// The names could not be read. The card says "CI failed" without them.
    pub fn checks_failed(&mut self, id: &str, now: Ts) {
        if let Some(pr) = self.get_mut(id) {
            pr.checks_at = now;
        }
    }

    /// Decides the column of every card again.
    pub fn refile(&mut self, now: Ts) {
        let today = day_start(now);
        later::connect(&mut self.board);
        for p in &mut self.board.prs {
            later::note_time(p, now);
        }
        self.board.prs.retain(|p| match p.state {
            PrState::Open => true,
            PrState::Closed => false,
            PrState::Merged => {
                let at = p.merged_at.unwrap_or(now);
                let homework = !later::all(p).is_empty();
                let leaves_at = later::leaves_at(p, &self.local, KEEP_FOLLOWUP_SECS);
                // The approval may have come after the last look, so one merged
                // while prlane was closed is read once more before it goes.
                let unread = is_unread(p) && at >= now - KEEP_FOLLOWUP_SECS;
                at >= today || unread || homework && leaves_at.is_none_or(|at| at >= now)
            }
        });
        // Too many are kept, so those that are done go first, then the oldest.
        let local = &self.local;
        let worth = |p: &Pr| {
            let at = p.merged_at.filter(|_| p.state == PrState::Merged)?;
            let unread = p.detail.as_ref().is_none_or(|d| d.unread);
            (at < today).then(|| (unread || later::left(p, local).0 > 0, at))
        };
        let mut kept: Vec<_> = self.board.prs.iter().filter_map(worth).collect();
        if kept.len() > MAX_KEPT {
            kept.sort_unstable();
            let first = kept[kept.len() - MAX_KEPT];
            self.board
                .prs
                .retain(|p| worth(p).is_none_or(|w| w >= first));
        }

        // A branch built on another open pull request of mine has to wait for it.
        let heads: HashMap<(String, String), u32> = self
            .board
            .prs
            .iter()
            .filter(|p| p.state == PrState::Open)
            .map(|p| ((p.repo.clone(), p.branch.clone()), p.number))
            .collect();
        let viewer = self.board.viewer.clone();
        let primed = self.primed;
        let mut loading = 0;
        for pr in &mut self.board.prs {
            pr.parent = heads
                .get(&(pr.repo.clone(), pr.base.clone()))
                .copied()
                .filter(|n| *n != pr.number && pr.state == PrState::Open);
            if pr.state == PrState::Open && !pr.in_sync() {
                loading += usize::from(pr.column.is_none());
                continue;
            }
            let Some(v) = digest::facts(pr, &viewer).and_then(|f| classify(&f)) else {
                continue;
            };
            let known = pr.column.is_some();
            if pr.column != Some(v.column) || pr.reason != Some(v.reason) {
                if pr.column != Some(v.column) && primed {
                    pr.moved_at = now;
                }
                if known || primed {
                    pr.entered_at = now;
                }
                pr.column = Some(v.column);
                pr.reason = Some(v.reason);
            }
            pr.also = v.also;
            pr.since = digest::since(pr, v.reason);
        }
        self.board.loading = loading;
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::classify::{Column, Reason};
    use crate::model::Who;
    use serde_json::json;

    pub fn light(n: u32, edit: impl FnOnce(&mut serde_json::Value)) -> Light {
        let mut v = json!({
            "id": format!("PR_{n}"), "number": n, "title": "Title", "url": format!("https://github.com/example/web/pull/{n}"),
            "state": "OPEN", "isDraft": false, "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z",
            "mergedAt": null, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "reviewDecision": "APPROVED",
            "headRefOid": "h1", "headRefName": format!("feat-{n}"), "baseRefName": "main", "isInMergeQueue": false,
            "totalCommentsCount": 0, "repository": {"nameWithOwner": "example/web"}, "statusCheckRollup": {"state": "SUCCESS"}
        });
        edit(&mut v);
        serde_json::from_value(v).unwrap()
    }

    fn store() -> Store {
        let mut s = Store::new("github.com", None, &Scope::default());
        s.set_viewer("me");
        s
    }
    fn load(s: &mut Store, l: Light, d: Detail) {
        let id = l.id.clone();
        s.apply_light(l);
        s.apply_detail(&id, d, 1);
    }
    fn approved() -> Detail {
        Detail {
            approvals: vec![Who {
                name: "aki".into(),
                team: false,
                at: Some(5),
            }],
            reviewed: true,
            ..Detail::default()
        }
    }
    fn column(s: &Store, n: u32) -> Option<Column> {
        s.get(&format!("PR_{n}")).unwrap().column
    }

    #[test]
    fn first_load_is_not_a_change() {
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        s.refile(1_000);
        assert_eq!(column(&s, 1), Some(Column::Ready));
        assert_eq!(s.get("PR_1").unwrap().moved_at, 0);
        s.prime();
        s.apply_light(light(1, |v| {
            v["statusCheckRollup"]["state"] = json!("FAILURE")
        }));
        s.refile(2_000);
        assert_eq!(column(&s, 1), Some(Column::NeedsWork));
        assert_eq!(s.get("PR_1").unwrap().moved_at, 2_000);
    }

    #[test]
    fn a_moment_of_unknown_does_not_move_the_card() {
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        s.refile(1_000);
        s.prime();
        let unknown = |v: &mut serde_json::Value| {
            v["mergeable"] = json!("UNKNOWN");
            v["mergeStateStatus"] = json!("UNKNOWN");
        };
        s.apply_light(light(1, unknown));
        s.refile(1_001);
        assert_eq!(column(&s, 1), Some(Column::Ready));
        assert!(s.get("PR_1").unwrap().merge_checking);
        // A new commit does not reuse the old answer.
        let l = light(1, |v| {
            unknown(v);
            v["headRefOid"] = json!("h2");
        });
        load(&mut s, l, approved());
        s.refile(1_002);
        assert_eq!(s.get("PR_1").unwrap().reason, Some(Reason::CheckingMerge));
    }

    #[test]
    fn waits_for_the_detail_before_moving() {
        let mut s = store();
        s.apply_light(light(1, |_| {}));
        s.refile(1_000);
        assert_eq!((column(&s, 1), s.board.loading), (None, 1));
        s.apply_detail("PR_1", approved(), 1_000);
        s.refile(1_000);
        s.prime();
        // While only the list is new, the card stays put.
        s.apply_light(light(1, |v| {
            v["reviewDecision"] = json!("CHANGES_REQUESTED");
            v["updatedAt"] = json!("2026-01-03T00:00:00Z");
        }));
        s.refile(1_001);
        assert_eq!(column(&s, 1), Some(Column::Ready));
        s.detail_failed("PR_1", 1_002);
        s.refile(1_002);
        assert_eq!(column(&s, 1), Some(Column::NeedsWork));
    }

    #[test]
    fn unreadable_detail_does_not_claim_anything() {
        let mut s = store();
        s.apply_light(light(1, |v| v["reviewDecision"] = json!("REVIEW_REQUIRED")));
        s.detail_failed("PR_1", 1);
        s.refile(1_000);
        let pr = s.get("PR_1").unwrap();
        assert_eq!(pr.column, Some(Column::InReview));
        assert_eq!(
            digest::why(pr, 1_000, crate::ui_labels::choose(Some("ja"))).what,
            "詳細を取得できません"
        );
    }

    #[test]
    fn stacked_pr_waits_for_its_parent() {
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        load(
            &mut s,
            light(2, |v| v["baseRefName"] = json!("feat-1")),
            approved(),
        );
        s.refile(1_000);
        assert_eq!(column(&s, 1), Some(Column::Ready));
        assert_eq!(column(&s, 2), Some(Column::InReview));
        assert_eq!(s.get("PR_2").unwrap().parent, Some(1));
        s.apply_light(light(1, |v| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!("2026-01-05T00:00:00Z");
        }));
        s.refile(crate::text::parse_ts("2026-01-05T00:00:01Z").unwrap());
        assert_eq!(column(&s, 2), Some(Column::Ready));
    }

    #[test]
    fn homework_outlives_the_day() {
        let merged = |v: &mut serde_json::Value| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!("2026-01-05T00:00:00Z");
        };
        let at = crate::text::parse_ts("2026-01-05T00:00:00Z").unwrap();
        let mut s = store();
        load(&mut s, light(1, merged), Detail::default());
        let homework = Detail {
            followups: vec![crate::later::tests::followup("a")],
            ..Detail::default()
        };
        load(&mut s, light(2, merged), homework);
        s.refile(at + 60);
        assert_eq!(s.board.prs.len(), 2);
        s.refile(at + 3 * 86_400);
        assert_eq!(s.board.prs.len(), 1);
        // As long as it takes.
        s.refile(at + 400 * 86_400);
        assert_eq!(s.board.prs.len(), 1);
        let mark = |at| crate::files::Mark {
            pr: "PR_2".into(),
            done: true,
            but: None,
            at,
        };
        s.local.followups.insert("a".into(), mark(at));
        s.refile(at + 14 * 86_400);
        assert_eq!(s.board.prs.len(), 1);
        s.refile(at + 14 * 86_400 + 1);
        assert!(s.board.prs.is_empty());
    }

    /// Done by another pull request long after the merge, it is shown as done
    /// for as long as any other.
    #[test]
    fn what_was_done_late_stays_for_a_while() {
        let at = crate::text::parse_ts("2026-01-05T00:00:00Z").unwrap();
        let mut s = store();
        let homework = Detail {
            followups: vec![later::tests::followup("1")],
            ..Detail::default()
        };
        let merged = |v: &mut serde_json::Value| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!("2026-01-05T00:00:00Z");
        };
        load(&mut s, light(1, merged), homework);
        let work = Detail {
            mentions: later::mentions("https://github.com/example/web/pull/1#discussion_r1"),
            ..Detail::default()
        };
        load(&mut s, light(2, |_| {}), work);
        let day = 40 * 86_400;
        s.refile(at + day);
        s.apply_light(light(2, |v| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!(crate::text::iso(at + day));
        }));
        s.refile(at + day);
        s.refile(at + day + 14 * 86_400);
        assert!(s.get("PR_1").is_some());
        s.refile(at + day + 14 * 86_400 + 1);
        assert!(s.get("PR_1").is_none());
    }

    /// As many as are kept, and one more.
    #[test]
    fn those_merged_first_go_when_there_are_too_many() {
        let now = crate::text::parse_ts("2026-06-05T00:00:00Z").unwrap();
        for (n, first) in [(MAX_KEPT, 1), (MAX_KEPT + 1, 2)] {
            let mut s = store();
            for i in (1..=n as u32).rev() {
                let at = crate::text::iso(now - 100 * 86_400 + i64::from(i));
                let merged = |v: &mut serde_json::Value| {
                    v["state"] = json!("MERGED");
                    v["mergedAt"] = json!(at);
                };
                let homework = Detail {
                    followups: vec![later::tests::followup("a")],
                    ..Detail::default()
                };
                load(&mut s, light(i, merged), homework);
            }
            // Neither open ones nor those of today are counted.
            load(&mut s, light(9_000, |_| {}), approved());
            s.refile(now);
            assert_eq!(s.board.prs.len(), MAX_KEPT + 1);
            let merged = s.board.prs.iter().filter(|p| p.state == PrState::Merged);
            assert_eq!(merged.map(|p| p.number).min(), Some(first));
            // Those that are done go before any that is not.
            let done = crate::files::Mark {
                pr: String::new(),
                done: true,
                but: None,
                at: now,
            };
            if n > MAX_KEPT {
                let last = s.board.prs.iter_mut().find(|p| p.number == n as u32);
                let f = &mut last.unwrap().detail.as_mut().unwrap().followups[0];
                f.id = "done".into();
                s.local.followups.insert("done".into(), done);
                let merged = |v: &mut serde_json::Value| {
                    v["state"] = json!("MERGED");
                    v["mergedAt"] = json!("2026-01-05T00:00:00Z");
                };
                let homework = Detail {
                    followups: vec![later::tests::followup("a")],
                    ..Detail::default()
                };
                load(&mut s, light(5_000, merged), homework);
                s.refile(now);
                assert!(s.get("PR_5000").is_some());
                assert!(s.get(&format!("PR_{n}")).is_none());
            }
        }
    }

    /// As many as are kept, and one more.
    #[test]
    fn those_put_aside_are_limited_too() {
        for n in [MAX_KEPT, MAX_KEPT + 1] {
            let mut s = store();
            for i in 1..=n as u32 {
                let at = crate::text::iso(1_700_000_000 + i64::from(i));
                let merged = |v: &mut serde_json::Value| {
                    v["state"] = json!("MERGED");
                    v["mergedAt"] = json!(at);
                };
                let homework = Detail {
                    followups: vec![later::tests::followup("a")],
                    ..Detail::default()
                };
                load(&mut s, light(i, merged), homework);
            }
            load(&mut s, light(9_000, |_| {}), approved());
            let none = Scope {
                exclude: vec!["example/web".into()],
                ..Scope::default()
            };
            s.limit(&none);
            // A list would bring back an open one, so it is the first to go.
            assert_eq!((s.board.prs.len(), s.board.aside.len()), (0, MAX_KEPT));
            let first = s.board.aside.iter().map(|a| a.pr.number).min();
            assert_eq!(first, Some((n - MAX_KEPT + 1) as u32));
        }
    }

    /// Merged while prlane was closed, so what was read of it is from before the
    /// approval.
    #[test]
    fn one_merged_unseen_waits_for_a_last_look() {
        let at = crate::text::parse_ts("2026-01-05T00:00:00Z").unwrap();
        for (days, kept) in [(3, 1), (14, 1), (15, 0)] {
            let mut s = store();
            load(&mut s, light(1, |_| {}), approved());
            s.apply_light(light(1, |v| {
                v["state"] = json!("MERGED");
                v["mergedAt"] = json!("2026-01-05T00:00:00Z");
            }));
            s.refile(at + days * 86_400);
            assert_eq!(s.board.prs.len(), kept, "{days}");
            if kept == 1 {
                s.apply_detail("PR_1", Detail::default(), at + days * 86_400);
                s.refile(at + days * 86_400);
                assert!(s.board.prs.is_empty(), "nothing was left for later");
            }
        }
    }

    /// GitHub gave up on it, so nobody knows yet what the approval says.
    #[test]
    fn one_merged_that_cannot_be_read_waits_too() {
        let at = crate::text::parse_ts("2026-01-05T00:00:00Z").unwrap();
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        s.apply_light(light(1, |v| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!("2026-01-05T00:00:00Z");
        }));
        s.detail_failed("PR_1", at + 3 * DAY);
        s.refile(at + 3 * DAY);
        assert!(s.get("PR_1").is_some());
    }

    /// What 0.1.5 saved is read, and those with follow-ups are asked for again,
    /// because the merged ones would not come back with a list.
    #[test]
    fn a_board_of_an_older_version_is_brought_up_to_date() {
        let mut s = store();
        let with = Detail {
            followups: vec![later::tests::followup("1")],
            ..Detail::default()
        };
        load(&mut s, light(1, |_| {}), with);
        load(&mut s, light(2, |_| {}), Detail::default());
        let mut json = serde_json::to_value(&s.board).unwrap();
        for p in json["prs"].as_array_mut().unwrap() {
            let d = p["detail"].as_object_mut().unwrap();
            for name in ["followups_left_out", "maybe", "mentions"] {
                d.remove(name);
            }
            for f in d["followups"].as_array_mut().unwrap() {
                let f = f.as_object_mut().unwrap();
                f.retain(|k, _| ["author", "url", "excerpt"].contains(&k.as_str()));
            }
        }
        let old: Board = serde_json::from_value(json).unwrap();
        let s2 = Store::new("github.com", Some(old), &Scope::default());
        let known = |n: usize| s2.board.prs[n].detail_key == s2.board.prs[n].light_key;
        assert_eq!((known(0), known(1)), (false, true));
        // Up to date ones are not asked for again.
        let s3 = Store::new("github.com", Some(s.board), &Scope::default());
        assert!(s3.board.prs.iter().all(|p| p.detail_key == p.light_key));
    }

    /// Read again, a follow-up keeps what was found out about it.
    #[test]
    fn a_second_look_keeps_the_connection() {
        let mut s = store();
        let homework = |resolved| Detail {
            followups: vec![crate::model::Followup {
                resolved: Some(resolved),
                ..later::tests::followup("1")
            }],
            ..Detail::default()
        };
        let merged = |v: &mut serde_json::Value| {
            v["state"] = json!("MERGED");
            v["mergedAt"] = json!("2026-01-05T00:00:00Z");
        };
        let now = crate::text::parse_ts("2026-01-05T01:00:00Z").unwrap();
        load(&mut s, light(1, merged), homework(false));
        let work = Detail {
            mentions: later::mentions("https://github.com/example/web/pull/1#discussion_r1"),
            ..Detail::default()
        };
        load(&mut s, light(2, |_| {}), work.clone());
        s.refile(now);
        let state = |s: &Store| {
            let pr = s.get("PR_1").unwrap();
            later::standing(pr, &later::all(pr)[0], &crate::files::Local::default())
        };
        assert_eq!(state(&s), later::Standing::HasPr);
        // Merged and gone by the next day.
        load(&mut s, light(2, merged), work);
        s.refile(now);
        assert_eq!(state(&s), later::Standing::Done);
        s.refile(now + 2 * DAY);
        assert_eq!(s.board.prs.len(), 1);
        s.apply_detail("PR_1", homework(false), 9);
        s.refile(now + 2 * DAY);
        assert_eq!(state(&s), later::Standing::Done);
        // The very first look at a merged one already counts as seen open.
        assert!(later::all(s.get("PR_1").unwrap())[0].open_after_merge);
    }

    #[test]
    fn a_repository_can_get_another_name() {
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        s.apply_light(light(1, |v| {
            v["repository"] = json!({"nameWithOwner": "example/site"});
        }));
        assert_eq!(s.get("PR_1").unwrap().repo, "example/site");
    }

    #[test]
    fn closed_and_other_account_disappear() {
        let mut s = store();
        load(&mut s, light(1, |_| {}), approved());
        load(
            &mut s,
            light(2, |v| v["state"] = json!("CLOSED")),
            approved(),
        );
        s.refile(1_000);
        assert_eq!(s.board.prs.len(), 1);
        s.set_viewer("someone-else");
        assert!(s.board.prs.is_empty());
    }
}
