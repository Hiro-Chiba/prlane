//! State of the board. Merges answers and notices changes. No input or output here.

use crate::classify::{Ci, Mergeability, PrState, classify};
use crate::config::Scope;
use crate::digest;
use crate::model::{Board, Check, Detail, FILE_VERSION, Pr};
use crate::query::Light;
use crate::text::{DAY, Ts, day_start};
use std::collections::HashMap;

/// How long merged pull requests with follow-ups stay after their day.
const KEEP_FOLLOWUP_SECS: i64 = 14 * DAY;

#[derive(Debug)]
pub struct Store {
    pub board: Board,
    /// Whether one full round is done. Before that, nothing counts as a change.
    primed: bool,
}

impl Store {
    /// Carries on from the saved board, which shows something at once and saves queries.
    pub fn new(host: &str, previous: Option<Board>, scope: &Scope) -> Store {
        let mut board = previous
            .filter(|b| b.version == FILE_VERSION && b.host == host)
            .unwrap_or_default();
        board.version = FILE_VERSION;
        board.host = host.to_owned();
        board.prs.retain(|p| scope.includes(&p.repo));
        Store {
            board,
            primed: false,
        }
    }

    /// Another account must not see the previous one's board.
    pub fn set_viewer(&mut self, login: &str) {
        if self.board.viewer != login {
            self.board.prs.clear();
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

    pub fn remove(&mut self, id: &str) {
        self.board.prs.retain(|p| p.id != id);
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
        if let Some(pr) = self.get_mut(id) {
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
            pr.detail.get_or_insert_with(|| Detail {
                missing: true,
                ..Detail::default()
            });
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
        self.board.prs.retain(|p| match p.state {
            PrState::Open => true,
            PrState::Closed => false,
            PrState::Merged => {
                let at = p.merged_at.unwrap_or(now);
                let homework = p.detail.as_ref().is_some_and(|d| !d.followups.is_empty());
                at >= today || (homework && at >= now - KEEP_FOLLOWUP_SECS)
            }
        });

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
            followups: vec![crate::model::Followup {
                author: "aki".into(),
                url: "u".into(),
                excerpt: "別PRで".into(),
            }],
            ..Detail::default()
        };
        load(&mut s, light(2, merged), homework);
        s.refile(at + 60);
        assert_eq!(s.board.prs.len(), 2);
        s.refile(at + 3 * 86_400);
        assert_eq!(s.board.prs.len(), 1);
        s.refile(at + 14 * 86_400);
        assert_eq!(s.board.prs.len(), 1);
        s.refile(at + 14 * 86_400 + 1);
        assert!(s.board.prs.is_empty());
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
