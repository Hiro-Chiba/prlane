//! Which cards go where, and in what order. Shared by the screen and `status`.
//!
//! Hiding cards by repository, label or text would be added here. It never
//! touches what is fetched.

use crate::classify::{Column, PrState, Reason};
use crate::files::Local;
use crate::later;
use crate::model::{Board, Pr};
use crate::store::KEEP_FOLLOWUP_SECS;
use crate::text::{Ts, day_start};

/// Positions in `board.prs`, by column.
pub type Columns = [Vec<usize>; 4];

pub fn columns(board: &Board, local: &Local, now: Ts) -> Columns {
    let mut out = Columns::default();
    for (i, pr) in board.prs.iter().enumerate() {
        if let Some(c) = pr.column
            && (c != Column::Merged || merged_today(pr, now) || recent(pr, local, now))
        {
            out[c.index()].push(i);
        }
    }
    for (c, v) in Column::ALL.into_iter().zip(&mut out) {
        v.sort_by_key(|&i| {
            let pr = &board.prs[i];
            let group = match c {
                // Drafts and parked cards never push down what needs an answer.
                Column::NeedsWork if pr.reason == Some(Reason::Draft) => 2,
                Column::Merged => u8::from(!merged_today(pr, now)),
                _ => u8::from(hold(pr, local).is_some()),
            };
            // Longest wait first. Merged ones are news, so newest first.
            let age = if c == Column::Merged {
                -pr.since
            } else {
                pr.since
            };
            (group, age, pr.repo.clone(), pr.number)
        });
    }
    out
}

pub fn merged_today(pr: &Pr, now: Ts) -> bool {
    pr.state == PrState::Merged && pr.merged_at.is_some_and(|at| at >= day_start(now))
}

/// Merged on an earlier day, with something left to do. After two weeks only
/// the list of follow-ups has it, or the lane would fill up.
fn recent(pr: &Pr, local: &Local, now: Ts) -> bool {
    let at = pr.merged_at.unwrap_or(now);
    at >= now - KEEP_FOLLOWUP_SECS && open_followups(pr, local) > 0
}

/// Why this pull request is parked, if it is. Empty when no reason was given.
pub fn hold<'a>(pr: &'a Pr, local: &'a Local) -> Option<&'a str> {
    if pr.state != PrState::Open {
        return None;
    }
    local
        .holds
        .get(&pr.id)
        .map(|h| h.reason.as_str())
        .or_else(|| pr.detail.as_ref()?.hold_label.as_deref())
}

/// Follow-ups that are not dealt with yet.
pub fn open_followups(pr: &Pr, local: &Local) -> usize {
    later::left(pr, local).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::files::{Done, Hold};

    #[test]
    fn longest_wait_comes_first_and_drafts_last() {
        let now = crate::text::now();
        let (board, _) = demo::board(now, crate::ui_labels::choose(Some("ja")));
        let cols = columns(&board, &Local::default(), now);
        let mine: Vec<_> = cols[0].iter().map(|&i| &board.prs[i]).collect();
        assert!(mine.len() >= 3);
        let (drafts, rest): (Vec<_>, Vec<_>) =
            mine.iter().partition(|p| p.reason == Some(Reason::Draft));
        assert!(!drafts.is_empty());
        assert_eq!(mine.last().unwrap().reason, Some(Reason::Draft));
        assert!(
            rest.windows(2)
                .all(|w: &[&&crate::model::Pr]| w[0].since <= w[1].since)
        );
    }

    #[test]
    fn the_demo_keeps_its_order_at_any_time_of_day() {
        let start = day_start(crate::text::now());
        for after in [60, 3_600, 3 * 3_600, 12 * 3_600] {
            let now = start + after;
            let (b, _) = crate::demo::board(now, crate::ui_labels::choose(Some("en")));
            let merged = &columns(&b, &Local::default(), now)[Column::Merged.index()];
            let numbers: Vec<_> = merged.iter().map(|&i| b.prs[i].number).collect();
            assert_eq!(numbers, [12, 29], "{after}");
            assert!(merged.iter().all(|&i| merged_today(&b.prs[i], now)));
        }
    }

    #[test]
    fn today_begins_at_midnight() {
        let now = crate::text::now();
        let (board, _) = demo::board(now, crate::ui_labels::choose(Some("ja")));
        let mut pr = board.prs[0].clone();
        pr.state = PrState::Merged;
        for (at, want) in [(day_start(now) - 1, false), (day_start(now), true)] {
            pr.merged_at = Some(at);
            assert_eq!(merged_today(&pr, now), want, "{at}");
        }
    }

    #[test]
    fn parked_cards_sink_and_finished_followups_leave() {
        let now = crate::text::now();
        let (board, _) = demo::board(now, crate::ui_labels::choose(Some("ja")));
        let mut local = Local::default();
        let cols = columns(&board, &local, now);
        let first = &board.prs[cols[2][0]];
        assert!(cols[2].len() >= 2);
        local.holds.insert(
            first.id.clone(),
            Hold {
                reason: "release".into(),
                at: now,
            },
        );
        let after = columns(&board, &local, now);
        assert_eq!(board.prs[*after[2].last().unwrap()].id, first.id);
        assert_eq!(hold(first, &local), Some("release"));

        let pr = board
            .prs
            .iter()
            .find(|p| p.column == Some(Column::Merged) && open_followups(p, &local) > 0)
            .unwrap();
        let mut done = Done { count: 1, at: now };
        local.done.insert(pr.id.clone(), done.clone());
        assert_eq!(open_followups(pr, &local), 0);
        // A new follow-up brings it back.
        done.count = 0;
        local.done.insert(pr.id.clone(), done);
        assert_eq!(open_followups(pr, &local), 1);
    }
}
