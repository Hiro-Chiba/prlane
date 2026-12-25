//! Puts a pull request into one column. Pure rules without input, output or a clock.
//!
//! Uses only the standard library, small enums and integers, and a test below tries every
//! combination. This part alone could later be rewritten in a language with proofs.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    NeedsWork,
    InReview,
    Ready,
    Merged,
}

impl Column {
    pub const ALL: [Column; 4] = [
        Column::NeedsWork,
        Column::InReview,
        Column::Ready,
        Column::Merged,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Fixed name used by `status --json`. Display names live in `ui_labels`.
    pub fn code(self) -> &'static str {
        match self {
            Column::NeedsWork => "needs_work",
            Column::InReview => "in_review",
            Column::Ready => "ready",
            Column::Merged => "merged",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ci {
    /// There are no checks.
    None,
    Running,
    Failed,
    Passed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mergeability {
    Ok,
    Conflict,
    /// Has to catch up with the base before it can be merged.
    Behind,
    /// A rule such as branch protection is not met.
    Blocked,
    /// GitHub is still working it out.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approved,
    ChangesRequested,
    ReviewRequired,
    /// The repository does not require reviews.
    Unset,
}

/// The facts the rules look at. No names and no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub state: PrState,
    pub draft: bool,
    pub ci: Ci,
    pub merge: Mergeability,
    pub decision: Decision,
    /// People who requested changes and have not been asked to look again.
    pub blockers: usize,
    pub approvals: usize,
    /// People and teams asked for a review right now.
    pub pending: usize,
    /// Unresolved threads that wait for my answer.
    pub threads: usize,
    /// Reviews with only a text that I have not reacted to.
    pub comments: usize,
    /// Whether anyone has reviewed it at all.
    pub reviewed: bool,
    /// My own repository, where merging without a review is fine.
    pub solo: bool,
    /// Based on the branch of another open pull request of mine.
    pub parent_open: bool,
    pub queued: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Conflict,
    CiFailed,
    ChangesRequested,
    OpenThreads,
    OpenComments,
    Behind,
    Blocked,
    NoReviewer,
    RereviewNotRequested,
    Draft,
    AwaitingReview,
    AwaitingRereview,
    CiRunning,
    CheckingMerge,
    ParentOpen,
    InMergeQueue,
    Approved,
    NoReviewNeeded,
    Merged,
}

impl Reason {
    /// What to do next. Printed as `next` by `status --json`.
    pub fn next(self) -> &'static str {
        match self {
            Reason::Conflict => "resolve_conflict",
            Reason::CiFailed => "fix_ci",
            Reason::ChangesRequested => "address_review",
            Reason::OpenThreads | Reason::OpenComments => "answer_comments",
            Reason::Behind => "update_branch",
            Reason::Blocked => "check_merge_rules",
            Reason::NoReviewer | Reason::RereviewNotRequested => "request_review",
            Reason::Draft => "finish_draft",
            Reason::AwaitingReview
            | Reason::AwaitingRereview
            | Reason::CiRunning
            | Reason::CheckingMerge
            | Reason::ParentOpen
            | Reason::InMergeQueue => "wait",
            Reason::Approved | Reason::NoReviewNeeded => "merge",
            Reason::Merged => "none",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub column: Column,
    pub reason: Reason,
    /// Does not decide the column, but is worth showing.
    pub also: Vec<Reason>,
}

/// Open and merged ones always get exactly one column. Only closed ones get `None`.
pub fn classify(f: &Facts) -> Option<Verdict> {
    match f.state {
        PrState::Closed => None,
        PrState::Merged => Some(verdict(Column::Merged, Reason::Merged, vec![])),
        PrState::Open => Some(classify_open(f)),
    }
}

fn verdict(column: Column, reason: Reason, also: Vec<Reason>) -> Verdict {
    Verdict {
        column,
        reason,
        also,
    }
}

fn classify_open(f: &Facts) -> Verdict {
    let approved = f.blockers == 0
        && (f.decision == Decision::Approved || (f.decision == Decision::Unset && f.approvals > 0));
    // In my own repository, with nobody asked and nothing required, treat it as approved.
    let review_optional =
        f.solo && f.decision == Decision::Unset && f.blockers == 0 && f.pending == 0;
    let settled = approved || review_optional;
    let changes_requested =
        f.blockers > 0 || (f.decision == Decision::ChangesRequested && f.pending == 0);

    // What is stuck on me, most urgent first.
    let mut mine = Vec::new();
    if f.merge == Mergeability::Conflict {
        mine.push(Reason::Conflict);
    }
    if f.ci == Ci::Failed {
        mine.push(Reason::CiFailed);
    }
    if changes_requested {
        mine.push(Reason::ChangesRequested);
    }
    let mut talk = Vec::new();
    if f.threads > 0 {
        talk.push(Reason::OpenThreads);
    }
    if f.comments > 0 {
        talk.push(Reason::OpenComments);
    }

    if f.draft {
        mine.append(&mut talk);
        return verdict(Column::NeedsWork, Reason::Draft, mine);
    }

    // Once approved, leftover comments do not hold it back and are only shown.
    let blocked_by_talk = settled && f.merge == Mergeability::Blocked && f.ci != Ci::Running;
    let mut also = Vec::new();
    if settled && !blocked_by_talk {
        also = talk;
    } else {
        mine.append(&mut talk);
    }
    if !mine.is_empty() {
        let first = mine.remove(0);
        mine.append(&mut also);
        if f.ci == Ci::Running {
            mine.push(Reason::CiRunning);
        }
        return verdict(Column::NeedsWork, first, mine);
    }

    if f.queued {
        return verdict(Column::InReview, Reason::InMergeQueue, also);
    }

    if settled {
        let (column, reason) = if f.ci == Ci::Running {
            (Column::InReview, Reason::CiRunning)
        } else if f.parent_open {
            (Column::InReview, Reason::ParentOpen)
        } else {
            match f.merge {
                Mergeability::Ok if approved => (Column::Ready, Reason::Approved),
                Mergeability::Ok => (Column::Ready, Reason::NoReviewNeeded),
                Mergeability::Unknown => (Column::InReview, Reason::CheckingMerge),
                Mergeability::Behind => (Column::NeedsWork, Reason::Behind),
                Mergeability::Blocked => (Column::NeedsWork, Reason::Blocked),
                Mergeability::Conflict => (Column::NeedsWork, Reason::Conflict),
            }
        };
        if approved && reason != Reason::Approved {
            also.insert(0, Reason::Approved);
        }
        return verdict(column, reason, also);
    }

    if f.ci == Ci::Running {
        also.push(Reason::CiRunning);
    }
    if f.pending > 0 {
        let reason = if f.reviewed {
            Reason::AwaitingRereview
        } else {
            Reason::AwaitingReview
        };
        verdict(Column::InReview, reason, also)
    } else if f.reviewed {
        verdict(Column::NeedsWork, Reason::RereviewNotRequested, also)
    } else {
        verdict(Column::NeedsWork, Reason::NoReviewer, also)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOLS: [bool; 2] = [false, true];

    fn waiting() -> Facts {
        Facts {
            state: PrState::Open,
            draft: false,
            ci: Ci::Passed,
            merge: Mergeability::Ok,
            decision: Decision::ReviewRequired,
            blockers: 0,
            approvals: 0,
            pending: 1,
            threads: 0,
            comments: 0,
            reviewed: false,
            solo: false,
            parent_open: false,
            queued: false,
        }
    }

    fn approved() -> Facts {
        Facts {
            decision: Decision::Approved,
            approvals: 1,
            pending: 0,
            reviewed: true,
            ..waiting()
        }
    }

    fn got(f: Facts) -> (Column, Reason) {
        let v = classify(&f).expect("has a lane");
        (v.column, v.reason)
    }

    /// Every combination of facts, with 0 and 1 standing for the counts.
    fn every_fact() -> Vec<Facts> {
        let mut out = Vec::new();
        for state in [PrState::Open, PrState::Merged, PrState::Closed] {
            for ci in [Ci::None, Ci::Running, Ci::Failed, Ci::Passed] {
                for merge in [
                    Mergeability::Ok,
                    Mergeability::Conflict,
                    Mergeability::Behind,
                    Mergeability::Blocked,
                    Mergeability::Unknown,
                ] {
                    for decision in [
                        Decision::Approved,
                        Decision::ChangesRequested,
                        Decision::ReviewRequired,
                        Decision::Unset,
                    ] {
                        for bits in 0u32..1 << 10 {
                            let b = |i: u32| BOOLS[(bits >> i & 1) as usize];
                            out.push(Facts {
                                state,
                                draft: b(0),
                                ci,
                                merge,
                                decision,
                                blockers: b(1) as usize,
                                approvals: b(2) as usize,
                                pending: b(3) as usize,
                                threads: b(4) as usize,
                                comments: b(5) as usize,
                                reviewed: b(6),
                                solo: b(7),
                                parent_open: b(8),
                                queued: b(9),
                            });
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_combination_keeps_the_promises() {
        let all = every_fact();
        assert_eq!(all.len(), 3 * 4 * 5 * 4 * 1024);
        for f in &all {
            let v = classify(f);
            // Open and merged ones always have a column, closed ones never.
            assert_eq!(v.is_some(), f.state != PrState::Closed, "{f:?}");
            let Some(v) = v else { continue };
            assert_eq!(
                v.column == Column::Merged,
                f.state == PrState::Merged,
                "{f:?}"
            );
            assert!(!v.also.contains(&v.reason), "said twice {f:?} {v:?}");
            if f.state != PrState::Open {
                continue;
            }
            // "Ready to merge" is never said too early.
            if v.column == Column::Ready {
                assert!(!f.draft && !f.parent_open && !f.queued, "{f:?}");
                assert!(matches!(f.ci, Ci::None | Ci::Passed), "{f:?}");
                assert_eq!(f.merge, Mergeability::Ok, "{f:?}");
                assert_eq!(f.blockers, 0, "{f:?}");
                assert!(
                    f.decision == Decision::Approved
                        || (f.decision == Decision::Unset && (f.approvals > 0 || f.solo)),
                    "{f:?}"
                );
                assert_eq!(v.reason.next(), "merge");
            }
            // Failures, conflicts, requested changes and drafts are always my work.
            if f.draft || f.ci == Ci::Failed || f.merge == Mergeability::Conflict || f.blockers > 0
            {
                assert_eq!(v.column, Column::NeedsWork, "{f:?}");
            }
            // In review, there is always someone or something to wait for.
            if v.column == Column::InReview {
                assert!(
                    f.pending > 0
                        || f.queued
                        || f.parent_open
                        || f.ci == Ci::Running
                        || f.merge == Mergeability::Unknown,
                    "{f:?}"
                );
                assert_eq!(v.reason.next(), "wait");
            }
        }
    }

    #[test]
    fn plain_flow() {
        assert_eq!(got(waiting()), (Column::InReview, Reason::AwaitingReview));
        assert_eq!(got(approved()), (Column::Ready, Reason::Approved));
        assert_eq!(
            got(Facts {
                pending: 0,
                ..waiting()
            }),
            (Column::NeedsWork, Reason::NoReviewer)
        );
    }

    #[test]
    fn rereview_moves_the_ball() {
        let asked = Facts {
            decision: Decision::ChangesRequested,
            blockers: 1,
            pending: 0,
            reviewed: true,
            ..waiting()
        };
        assert_eq!(got(asked), (Column::NeedsWork, Reason::ChangesRequested));
        // GitHub still says "changes requested", but after asking again it is their turn.
        let re_requested = Facts {
            blockers: 0,
            pending: 1,
            ..asked
        };
        assert_eq!(
            got(re_requested),
            (Column::InReview, Reason::AwaitingRereview)
        );
    }

    #[test]
    fn comment_only_review_is_my_turn() {
        let f = Facts {
            threads: 2,
            reviewed: true,
            ..waiting()
        };
        assert_eq!(got(f), (Column::NeedsWork, Reason::OpenThreads));
        let f = Facts {
            comments: 1,
            ..waiting()
        };
        assert_eq!(got(f), (Column::NeedsWork, Reason::OpenComments));
    }

    #[test]
    fn leftover_threads_do_not_hide_a_mergeable_pr() {
        let f = Facts {
            threads: 1,
            ..approved()
        };
        let v = classify(&f).unwrap();
        assert_eq!(v.column, Column::Ready);
        assert_eq!(v.also, vec![Reason::OpenThreads]);
        // Where conversations must be resolved, GitHub blocks it, so it is my work.
        assert_eq!(
            got(Facts {
                merge: Mergeability::Blocked,
                ..f
            }),
            (Column::NeedsWork, Reason::OpenThreads)
        );
    }

    #[test]
    fn approved_but_not_mergeable_yet() {
        for (change, want) in [
            (
                Facts {
                    ci: Ci::Running,
                    ..approved()
                },
                (Column::InReview, Reason::CiRunning),
            ),
            (
                Facts {
                    merge: Mergeability::Unknown,
                    ..approved()
                },
                (Column::InReview, Reason::CheckingMerge),
            ),
            (
                Facts {
                    parent_open: true,
                    ..approved()
                },
                (Column::InReview, Reason::ParentOpen),
            ),
            (
                Facts {
                    merge: Mergeability::Behind,
                    ..approved()
                },
                (Column::NeedsWork, Reason::Behind),
            ),
            (
                Facts {
                    merge: Mergeability::Blocked,
                    ..approved()
                },
                (Column::NeedsWork, Reason::Blocked),
            ),
        ] {
            assert_eq!(got(change), want);
        }
    }

    #[test]
    fn own_repository_needs_no_reviewer() {
        let f = Facts {
            solo: true,
            decision: Decision::Unset,
            pending: 0,
            ..waiting()
        };
        assert_eq!(got(f), (Column::Ready, Reason::NoReviewNeeded));
        // When someone was asked, wait for them even in my own repository.
        assert_eq!(
            got(Facts { pending: 1, ..f }),
            (Column::InReview, Reason::AwaitingReview)
        );
    }

    #[test]
    fn draft_keeps_its_problems_visible() {
        let v = classify(&Facts {
            draft: true,
            ci: Ci::Failed,
            ..waiting()
        })
        .unwrap();
        assert_eq!((v.column, v.reason), (Column::NeedsWork, Reason::Draft));
        assert_eq!(v.also, vec![Reason::CiFailed]);
    }
}
