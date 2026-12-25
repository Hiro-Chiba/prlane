//! Slides cards from where they are to where they belong. Pure arithmetic, no
//! clock of its own, so every frame can be tested.

use std::collections::HashMap;

/// Length and curve of the approved design, `cubic-bezier(.3, 0, .1, 1)`.
pub const LENGTH_MS: u64 = 900;
const CURVE: (f32, f32, f32, f32) = (0.3, 0.0, 0.1, 1.0);
/// At 16, a card on its way to the next lane skips cells where it is fastest.
pub const FRAME_MS: u64 = 8;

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
}

#[derive(Debug, Default)]
pub struct Motion {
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
    fn at(&self, now: u64) -> (f32, f32) {
        let t = now.saturating_sub(self.start) as f32 / LENGTH_MS as f32;
        if t >= 1.0 {
            return (self.to.x as f32, self.to.y as f32);
        }
        let k = ease(t);
        (
            self.from.0 + (self.to.x as f32 - self.from.0) * k,
            self.from.1 + (self.to.y as f32 - self.from.1) * k,
        )
    }

    fn moving(&self, now: u64) -> bool {
        now < self.start + LENGTH_MS && self.from != (self.to.x as f32, self.to.y as f32)
    }
}

impl Motion {
    /// Tells where every visible card belongs now. With `slide`, a card that
    /// was somewhere else sets off from the place it is drawn at, even when it
    /// is still on its way. Without, everything snaps.
    pub fn aim(&mut self, targets: &[(&str, Spot)], now: u64, slide: bool) {
        let mut next = HashMap::with_capacity(targets.len());
        for &(id, to) in targets {
            let here = |from| Track {
                from,
                to,
                start: now,
            };
            let home = (to.x as f32, to.y as f32);
            let track = match self.tracks.get(id) {
                Some(t) if t.to == to => *t,
                Some(t) if slide => here(t.at(now)),
                _ => here(home),
            };
            next.insert(id.to_owned(), track);
        }
        self.tracks = next;
    }

    /// Where to draw a card, and whether it is still on its way.
    pub fn spot(&self, id: &str, now: u64) -> Option<(Spot, bool)> {
        self.tracks.get(id).map(|t| {
            let (x, y) = t.at(now);
            let s = Spot {
                x: x.round() as i32,
                y: y.round() as i32,
            };
            (s, t.moving(now))
        })
    }

    pub fn is_moving(&self, now: u64) -> bool {
        self.tracks.values().any(|t| t.moving(now))
    }

    /// Ends every slide at once.
    pub fn settle(&mut self) {
        for t in self.tracks.values_mut() {
            t.from = (t.to.x as f32, t.to.y as f32);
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
        // The steepest frame decides how smooth it looks on a character grid.
        assert!(v[50] > 0.8, "{}", v[50]);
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

    #[test]
    fn leaving_cards_are_forgotten() {
        let mut m = Motion::default();
        m.aim(&[("a", A)], 0, true);
        m.aim(&[], 10, true);
        assert_eq!(m.spot("a", 10), None);
    }
}
