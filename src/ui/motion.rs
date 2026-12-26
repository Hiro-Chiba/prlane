//! Slides cards from where they are to where they belong. Pure arithmetic, no
//! clock of its own, so every frame can be tested.

use std::collections::HashMap;

/// `cubic-bezier(.4, 0, .4, 1)`. A card only moves by whole cells, often four
/// in all, so an even rhythm counts for more than a long soft end.
const CURVE: (f32, f32, f32, f32) = (0.4, 0.0, 0.4, 1.0);
/// A short way takes less time than a long one, or it would be a few steps
/// with rests between them.
const SHORTEST_MS: f32 = 240.0;
const BASE_MS: f32 = 200.0;
const CELL_MS: f32 = 10.0;
/// A row is about as high as two columns are wide.
const ROW_CELLS: f32 = 2.0;
const LONGEST_MS: f32 = 600.0;
/// A slant would be a staircase, since a row is as high as two columns. So a
/// card first goes straight across, which tells the news at once, and then to
/// its row. This part of the whole time belongs to both, while one ends and
/// the other begins so slowly that hardly a cell changes.
const TURN: f32 = 0.12;
/// No slide takes longer.
pub const LENGTH_MS: u64 = 900;
/// No two frames are closer than this.
const FRAME_MS: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug)]
struct Track {
    from: (f32, f32),
    to: Spot,
    start: u64,
    length: u64,
    /// New on the screen, and its place may still be taken.
    waits: bool,
}

#[derive(Debug, Default)]
pub struct Motion {
    /// Width and height of a card.
    pub size: (u16, u16),
    tracks: HashMap<String, Track>,
}

/// Progress along the curve for elapsed time `t`, both from 0 to 1.
pub fn ease(t: f32) -> f32 {
    let (x1, y1, x2, y2) = CURVE;
    let at = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

impl Track {
    fn way(&self) -> (f32, f32) {
        (
            self.to.x as f32 - self.from.0,
            self.to.y as f32 - self.from.1,
        )
    }

    fn at(&self, now: u64) -> (f32, f32) {
        let t = now.saturating_sub(self.start) as f32 / self.length.max(1) as f32;
        if t >= 1.0 {
            return (self.to.x as f32, self.to.y as f32);
        }
        let (dx, dy) = self.way();
        let (across, down) = if dx == 0.0 || dy == 0.0 {
            (t, t)
        } else {
            let (across, down) = legs((dx, dy));
            let (turn, half) = (across / (across + down), TURN / 2.0);
            (t / (turn + half), (t - turn + half) / (1.0 - turn + half))
        };
        let part = |t: f32| ease(t.clamp(0.0, 1.0));
        (
            self.from.0 + dx * part(across),
            self.from.1 + dy * part(down),
        )
    }

    fn spot(&self, now: u64) -> Spot {
        let (x, y) = self.at(now);
        Spot {
            x: x.round() as i32,
            y: y.round() as i32,
        }
    }

    /// It has arrived with its last step, even if the curve goes on.
    fn moving(&self, now: u64) -> bool {
        now < self.start + self.length && self.spot(now) != self.to
    }

    /// Whether the rest of the way of a card of this size leads over `place`.
    fn crosses(&self, place: Spot, (w, h): (u16, u16), now: u64) -> bool {
        let here = self.spot(now);
        let near = |a: i32, b: i32, at: i32, size: u16| {
            a.min(b) < at + i32::from(size) && at < a.max(b) + i32::from(size)
        };
        near(here.x, self.to.x, place.x, w) && near(here.y, self.to.y, place.y, h)
    }
}

/// How long it takes to go across, and up or down.
fn legs((dx, dy): (f32, f32)) -> (f32, f32) {
    let leg = |cells: f32| (BASE_MS + CELL_MS * cells.abs()).clamp(SHORTEST_MS, LONGEST_MS);
    (leg(dx), leg(dy * ROW_CELLS))
}

/// How long the longest of these ways takes.
fn length(ways: impl Iterator<Item = (f32, f32)>) -> u64 {
    let ms = ways.map(|way| match (way, legs(way)) {
        ((0.0, _), (_, down)) => down,
        ((_, 0.0), (across, _)) => across,
        (_, (across, down)) => (across + down) * (1.0 - TURN),
    });
    (ms.fold(0.0, f32::max).round() as u64).min(LENGTH_MS)
}

impl Motion {
    /// Tells where every visible card belongs now. With `slide`, a card that
    /// was somewhere else sets off from the place it is drawn at, even when it
    /// is still on its way, and a new one waits until its place is free.
    /// Without, everything snaps.
    ///
    /// All cards that stay in their lanes start together and take the same
    /// time. They are then at the same part of their ways at any moment, so
    /// those that do not touch before and after do not touch in between. One
    /// that changes lanes passes over the others and has its own time.
    pub fn aim(&mut self, targets: &[(&str, Spot)], now: u64, slide: bool) {
        let turned = targets.iter().any(|(id, to)| {
            let t = self.tracks.get(*id);
            t.is_some_and(|t| !t.waits && t.to != *to)
        });
        let mut next = HashMap::with_capacity(targets.len());
        for &(id, to) in targets {
            let here = |from, waits| Track {
                from,
                to,
                start: now,
                length: 0,
                waits,
            };
            let home = (to.x as f32, to.y as f32);
            let track = match self.tracks.get(id) {
                _ if turned && !slide => here(home, false),
                Some(t) if t.to == to && (t.waits || !turned) => *t,
                Some(t) if slide && !t.waits => here(t.at(now), false),
                // One that nobody has seen yet has no place to set off from.
                t => here(home, t.is_none_or(|t| t.waits)),
            };
            next.insert(id.to_owned(), track);
        }
        if turned && slide {
            for changes_lane in [false, true] {
                let same = |t: &Track| (t.way().0 != 0.0) == changes_lane;
                let ms = length(next.values().filter(|t| same(t)).map(Track::way));
                for t in next.values_mut().filter(|t| same(t)) {
                    t.length = ms;
                }
            }
        }
        self.tracks = next;
        self.let_in(now);
    }

    /// Shows new cards where no other one is on its way any more.
    fn let_in(&mut self, now: u64) {
        let size = self.size;
        let ways: Vec<Track> = self
            .tracks
            .values()
            .filter(|t| t.moving(now))
            .copied()
            .collect();
        for t in self.tracks.values_mut().filter(|t| t.waits) {
            t.waits = ways.iter().any(|w| w.crosses(t.to, size, now));
        }
    }

    pub fn waits(&self, id: &str) -> bool {
        self.tracks.get(id).is_some_and(|t| t.waits)
    }

    /// Where to draw a card, and whether it is still on its way.
    pub fn spot(&self, id: &str, now: u64) -> Option<(Spot, bool)> {
        self.tracks.get(id).map(|t| (t.spot(now), t.moving(now)))
    }

    #[cfg(test)]
    pub fn is_moving(&self, now: u64) -> bool {
        self.tracks.values().any(|t| t.moving(now))
    }

    /// In how many milliseconds a card is in another cell. Frames in between
    /// would show nothing new.
    pub fn next_step(&self, now: u64) -> Option<u64> {
        let moving: Vec<(&Track, Spot)> = self
            .tracks
            .values()
            .filter(|t| t.moving(now))
            .map(|t| (t, t.spot(now)))
            .collect();
        let end = moving.iter().map(|(t, _)| t.start + t.length).max()?;
        let changed = |ms: &u64| moving.iter().any(|(t, s)| t.spot(now + ms) != *s);
        let last = end.saturating_sub(now).max(FRAME_MS);
        Some((FRAME_MS..last).find(changed).unwrap_or(last))
    }

    /// Whatever is drawn next is there at once, as on a new screen.
    pub fn forget(&mut self) {
        self.tracks.clear();
    }

    /// Ends every slide at once.
    pub fn settle(&mut self) {
        for t in self.tracks.values_mut() {
            t.from = (t.to.x as f32, t.to.y as f32);
            t.waits = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Spot = Spot { x: 0, y: 0 };
    const B: Spot = Spot { x: 40, y: 8 };

    #[test]
    fn curve_starts_and_ends_exactly_and_never_goes_back() {
        assert!(ease(0.0).abs() < 1e-3 && (ease(1.0) - 1.0).abs() < 1e-3);
        let v: Vec<f32> = (0..=100).map(|i| ease(i as f32 / 100.0)).collect();
        assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-4));
    }

    #[test]
    fn slides_then_stops() {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        assert!(!m.is_moving(0), "a new card appears in place");
        m.aim(&[("a", B)], 1_000, true);
        assert_eq!(m.spot("a", 1_000), Some((A, true)));
        let (mid, moving) = m.spot("a", 1_250).unwrap();
        assert!(moving && mid.x > 0 && mid.x < 40);
        assert_eq!(m.spot("a", 1_000 + LENGTH_MS), Some((B, false)));
        assert!(!m.is_moving(1_000 + LENGTH_MS));
    }

    #[test]
    fn a_change_on_the_way_turns_without_a_jump() {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        m.aim(&[("a", B)], 0, true);
        let before = m.spot("a", 300).unwrap().0;
        m.aim(&[("a", A)], 300, true);
        assert_eq!(m.spot("a", 300).unwrap().0, before);
        assert_eq!(m.spot("a", 300 + LENGTH_MS).unwrap().0, A);
    }

    #[test]
    fn same_target_keeps_going_and_scrolling_snaps() {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        m.aim(&[("a", B)], 0, true);
        let want = m.spot("a", 400);
        m.aim(&[("a", B)], 200, true);
        assert_eq!(m.spot("a", 400), want);
        m.aim(&[("a", A)], 400, false);
        assert_eq!(m.spot("a", 400), Some((A, false)));
    }

    /// Another one leaves the place, passes it, or stops right below.
    #[test]
    fn a_new_card_waits_for_those_on_their_way() {
        let at = |y| Spot { x: 0, y };
        for (from, to) in [(0, 40), (-8, 40), (0, 3)] {
            let mut m = Motion {
                size: (10, 3),
                ..Motion::default()
            };
            m.aim(&[("old", at(from))], 0, true);
            // Its place reaches from row 0 to row 2.
            m.aim(&[("old", at(to)), ("new", at(0))], 0, true);
            assert!(m.waits("new"), "{from} to {to}");
            for now in 0..=LENGTH_MS {
                m.aim(&[("old", at(to)), ("new", at(0))], now, false);
                let old = m.spot("old", now).unwrap().0.y;
                assert_eq!(m.waits("new"), old < 3, "{old} at {now}");
            }
            assert!(!m.is_moving(LENGTH_MS));
        }
        // Beside it, or with nothing on the way, it is there at once.
        let mut m = Motion {
            size: (10, 3),
            ..Motion::default()
        };
        m.aim(&[("old", at(3))], 0, true);
        m.aim(&[("old", at(6)), ("new", at(0))], 0, true);
        assert!(!m.waits("new"));
        m.aim(&[("old", at(6)), ("next", at(40))], LENGTH_MS, true);
        assert!(!m.waits("next"));
    }

    /// Choosing a card does not stop those on their way. Scrolling and catching
    /// up put every card in its place, or they would cover each other.
    #[test]
    fn without_a_slide_nothing_sets_off() {
        let mut m = Motion {
            size: (10, 3),
            ..Motion::default()
        };
        let far = Spot { x: 0, y: 30 };
        m.aim(&[("old", A), ("known", far)], 0, true);
        m.aim(&[("old", B), ("known", far)], 0, true);
        m.aim(&[("old", B), ("known", far), ("new", A)], 10, false);
        assert!(m.is_moving(10) && m.waits("new"));
        m.aim(&[("old", B), ("known", A), ("new", far)], 20, false);
        assert!(!m.is_moving(20) && !m.waits("new"));
        assert!(!m.waits("known"), "one in view would vanish");
        assert_eq!(m.spot("known", 20), Some((A, false)));
    }

    /// Every place of a card on its way, and when it gets there.
    fn steps(to: Spot) -> Vec<(u64, Spot)> {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        m.aim(&[("a", to)], 0, true);
        let mut seen = vec![(0, A)];
        while let Some(ms) = m.next_step(seen.last().unwrap().0) {
            let now = seen.last().unwrap().0 + ms;
            seen.push((now, m.spot("a", now).unwrap().0));
        }
        seen
    }

    /// The longest rest between two steps is what looks like a stutter. With
    /// one length for all it was 193 ms for the first of these.
    #[test]
    fn cards_move_in_an_even_rhythm() {
        for (x, y, count, rest) in [
            (0, 4, 4, 60),
            (0, 8, 8, 60),
            (30, 0, 30, 50),
            (30, 8, 38, 60),
        ] {
            let seen = steps(Spot { x, y });
            assert_eq!(seen.last().unwrap().1, Spot { x, y });
            assert!(seen.len() <= count + 1, "{x} {y}: {seen:?}");
            assert!(seen.windows(2).all(|w| w[0].1 != w[1].1), "an empty frame");
            // How long the first step takes does not show.
            let longest = seen[1..].windows(2).map(|w| w[1].0 - w[0].0).max();
            assert!(longest.unwrap() <= rest, "{x} {y}: {seen:?}");
        }
        for (x, y) in [(28, 4), (28, -4), (-28, 16), (55, 4), (84, 40)] {
            let seen = steps(Spot { x, y });
            let down = seen.iter().position(|(_, s)| s.y != 0).unwrap();
            assert!(
                seen[down..].iter().all(|(_, s)| (x - s.x).abs() <= 2),
                "a staircase: {seen:?}"
            );
        }
        assert!(steps(Spot { x: 300, y: 60 }).last().unwrap().0 <= LENGTH_MS);
    }

    /// One card goes to the next lane, and those in both lanes make room.
    #[test]
    fn a_card_that_changes_lanes_does_not_slow_down_the_others() {
        let at = |x, y| Spot { x, y };
        let mut m = Motion {
            size: (28, 3),
            ..Motion::default()
        };
        m.aim(
            &[("goes", at(0, 0)), ("up", at(0, 4)), ("down", at(30, 0))],
            0,
            true,
        );
        m.aim(
            &[("goes", at(30, 0)), ("up", at(0, 0)), ("down", at(30, 4))],
            0,
            true,
        );
        assert!(m.tracks["up"].length < m.tracks["goes"].length);
        assert_eq!(m.tracks["up"].length, m.tracks["down"].length);
    }

    /// Whatever comes in on the way, those of one lane keep their distance.
    #[test]
    fn a_change_on_the_way_never_puts_one_card_on_another() {
        let at = |y| Spot { x: 0, y };
        for slide in [true, false] {
            for news in (0..LENGTH_MS).step_by(50) {
                let mut m = Motion {
                    size: (10, 3),
                    ..Motion::default()
                };
                m.aim(&[("a", at(20)), ("b", at(24)), ("c", at(28))], 0, true);
                m.aim(&[("a", at(0)), ("b", at(4)), ("c", at(8))], 0, true);
                // "a" and "b" stay on their way, and "c" goes elsewhere.
                let last = [("a", at(0)), ("b", at(4)), ("c", at(12))];
                m.aim(&last, news, slide);
                for now in news..=news + LENGTH_MS {
                    let y = |id| m.spot(id, now).unwrap().0.y;
                    assert!(y("a") + 3 <= y("b") && y("b") + 3 <= y("c"), "{news} {now}");
                }
            }
        }
    }

    /// Nobody has seen it yet, so it does not come from anywhere.
    #[test]
    fn a_waiting_card_that_is_sent_elsewhere_does_not_slide() {
        let mut m = Motion {
            size: (10, 3),
            ..Motion::default()
        };
        let far = Spot { x: 0, y: 30 };
        m.aim(&[("old", A)], 0, true);
        m.aim(&[("old", B), ("new", A)], 0, true);
        assert!(m.waits("new"));
        m.aim(&[("old", B), ("new", far)], 100, true);
        assert_eq!(m.spot("new", 100), Some((far, false)));
        assert!(!m.waits("new"));
        // A window of another size ends all waiting.
        m.aim(&[("old", A), ("new", far), ("third", B)], LENGTH_MS, true);
        assert!(m.waits("third"));
        m.settle();
        assert!(!m.waits("third"));
    }

    #[test]
    fn leaving_cards_are_forgotten() {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        m.aim(&[], 10, true);
        assert_eq!(m.spot("a", 10), None);
    }
}
