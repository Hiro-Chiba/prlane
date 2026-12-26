//! This month's merges as a big number. A digit that changes rolls like an old
//! clock: the new one comes down from above and pushes the old one out below.
//! The color tells how many there are. Pure arithmetic, like `motion`.

use crate::ui::theme::{NUMBER_BLUE, NUMBER_GOLD, NUMBER_GREEN, NUMBER_PURPLE};

/// Where each color starts. Change the steps here, and nowhere else.
const LEVELS: [(u32, Paint); 5] = [
    (0, Paint::Plain(NUMBER_GREEN)),
    (30, Paint::Plain(NUMBER_BLUE)),
    (100, Paint::Plain(NUMBER_PURPLE)),
    (300, Paint::Plain(NUMBER_GOLD)),
    (500, Paint::Rainbow),
];

/// Half a row is the smallest step there is, and a digit has only six of them.
/// Spread over a longer time or a curve they are seen one by one, so all digits
/// move together at this beat.
const BEAT_MS: u64 = 60;
/// One digit rolls this long, and each digit to the left starts a bit later.
pub const ROLL_MS: u64 = STEP as u64 * BEAT_MS;
const LATER_MS: u64 = 2 * BEAT_MS;
/// Making room for one more digit, or closing up after one less.
const SHIFT_MS: u64 = WIDE as u64 * BEAT_MS;
/// The rainbow passes a place once in this time, and is this many cells wide.
const FLOW_MS: u64 = 6_000;
const FLOW_CELLS: f32 = 18.0;
/// The least time between frames of a roll, and how closely they meet the beat.
/// The rainbow goes on for as long as the board is in use, so it takes fewer.
const ROLL_FRAME_MS: u64 = 15;
const ROLL_NEAR_MS: usize = 3;
const FLOW_FRAME_MS: u64 = 33;

/// Dots of a digit, three by five, and one empty row until the next digit.
const DIGITS: [&[u8; 15]; 10] = [
    b"111101101101111",
    b"010110010010111",
    b"111001111100111",
    b"111001111001111",
    b"101101111001001",
    b"111100111001111",
    b"111100111101111",
    b"111001001001001",
    b"111101111101111",
    b"111101111001111",
];
const STEP: i32 = 6;
const WIDE: u16 = 4;

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    Plain(Rgb),
    Rainbow,
}

fn paint(n: u32) -> Paint {
    let level = LEVELS.iter().rev().find(|(from, _)| n >= *from);
    level.unwrap_or(&LEVELS[0]).1
}

/// The soft colors of the lanes, all the way round.
fn rainbow(turn: f32) -> Rgb {
    let part = |shift: f32| {
        let h = (turn + shift).rem_euclid(1.0) * 6.0;
        let v = (h - 3.0).abs().clamp(1.0, 2.0) - 1.0;
        (128.0 + 127.0 * v).round() as u8
    };
    (part(0.0), part(2.0 / 3.0), part(1.0 / 3.0))
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let one = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * k).round() as u8;
    (one(a.0, b.0), one(a.1, b.1), one(a.2, b.2))
}

/// Two dots, one above the other, as they fit in one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub x: u16,
    pub y: u16,
    pub top: Option<Rgb>,
    pub bottom: Option<Rgb>,
}

#[derive(Debug, Default)]
pub struct Number {
    /// One color for every number, instead of the levels.
    plain: Option<Rgb>,
    known: bool,
    from: u32,
    to: u32,
    start: u64,
    /// How far the rainbow has come. It stands still while nobody looks.
    flow: u64,
    flowing: bool,
    seen: u64,
}

/// One place of the number, counted from the right.
struct Place {
    old: Option<u8>,
    new: Option<u8>,
    /// How far the new digit has come, from 0 to 1.
    k: f32,
    /// Left edge in cells.
    x: u16,
}

fn digits(n: u32) -> Vec<u8> {
    n.to_string().bytes().rev().map(|b| b - b'0').collect()
}

fn part(now: u64, start: u64, length: u64) -> f32 {
    (now.saturating_sub(start) as f32 / length as f32).min(1.0)
}

impl Number {
    pub fn plain(color: Rgb) -> Number {
        Number {
            plain: Some(color),
            ..Number::default()
        }
    }

    fn paint(&self, n: u32) -> Paint {
        self.plain.map_or_else(|| paint(n), Paint::Plain)
    }

    /// Tells the number of now. Without `animate` it is simply there, and so is
    /// the first one. One that comes during a roll waits for its end.
    /// `flowing` is whether a rainbow may move.
    pub fn aim(&mut self, n: u32, known: bool, now: u64, animate: bool, flowing: bool) {
        if self.flowing {
            self.flow = (self.flow + now.saturating_sub(self.seen)) % FLOW_MS;
        }
        self.seen = now;
        if !(self.known && animate) {
            (self.from, self.to) = (n, n);
        } else if !self.is_rolling(now) {
            self.from = self.to;
            if self.to != n {
                (self.to, self.start) = (n, now);
            }
        }
        self.known = known;
        let shown = [self.from, self.to]
            .map(|n| self.paint(n))
            .contains(&Paint::Rainbow);
        self.flowing = flowing && animate && shown;
    }

    /// When the roll of a place begins.
    fn delay(&self, place: usize) -> u64 {
        let wait = place as u64 * LATER_MS;
        if place >= digits(self.from).len() {
            wait.max(SHIFT_MS)
        } else {
            wait
        }
    }

    /// When the last digit has arrived.
    fn rolled(&self) -> u64 {
        let (a, b) = (digits(self.from), digits(self.to));
        let last = (0..a.len().max(b.len()))
            .rev()
            .find(|&i| a.get(i) != b.get(i));
        last.map_or(self.start, |i| self.start + self.delay(i) + ROLL_MS)
    }

    fn end(&self) -> u64 {
        let less = digits(self.to).len() < digits(self.from).len();
        self.rolled() + if less { SHIFT_MS } else { 0 }
    }

    pub fn is_rolling(&self, now: u64) -> bool {
        self.from != self.to && now < self.end()
    }

    /// How long a frame may stay, when it does not stay for good.
    pub fn frame_ms(&self, now: u64) -> Option<u64> {
        let flow = self.flowing.then_some(FLOW_FRAME_MS);
        if !self.is_rolling(now) {
            return flow;
        }
        // Frames in between would show nothing new.
        let (big, small) = (self.big(now), self.small(now));
        let last = flow.unwrap_or(u64::MAX).min(self.end() - now);
        let step = (ROLL_FRAME_MS..last)
            .step_by(ROLL_NEAR_MS)
            .find(|ms| self.big(now + ms) != big || self.small(now + ms) != small);
        Some(step.unwrap_or(last))
    }

    fn places(&self, now: u64) -> Vec<Place> {
        let (a, b) = (digits(self.from), digits(self.to));
        // Room is made before the first new digit comes, and closed after the
        // last old one has gone.
        let begin = if b.len() < a.len() {
            self.rolled()
        } else {
            self.start
        };
        let k = part(now, begin, SHIFT_MS);
        let len = a.len() as f32 + (b.len() as f32 - a.len() as f32) * k;
        (0..a.len().max(b.len()))
            .map(|i| {
                let len = if i < a.len() { len } else { b.len() as f32 };
                Place {
                    old: a.get(i).copied(),
                    new: b.get(i).copied(),
                    k: part(now, self.start + self.delay(i), ROLL_MS),
                    x: (f32::from(WIDE) * (len - 1.0 - i as f32)).round().max(0.0) as u16,
                }
            })
            .collect()
    }

    fn color(&self, n: u32, x: u16) -> Rgb {
        match self.paint(n) {
            Paint::Plain(c) => c,
            Paint::Rainbow => {
                rainbow(f32::from(x) / FLOW_CELLS - self.flow as f32 / FLOW_MS as f32)
            }
        }
    }

    /// The color of a digit that stays while the others roll.
    fn blend(&self, x: u16, now: u64) -> Rgb {
        let length = self.rolled().saturating_sub(self.start).max(1);
        let k = part(now, self.start, length);
        mix(self.color(self.from, x), self.color(self.to, x), k)
    }

    /// Three rows of cells.
    pub fn big(&self, now: u64) -> Vec<Cell> {
        let mut out = Vec::new();
        for p in self.places(now) {
            let same = p.old == p.new;
            let gone = if same {
                STEP
            } else {
                (p.k * STEP as f32).round() as i32
            };
            let dot = |row: i32, col: u16| {
                let on = |digit: Option<u8>, row: i32| {
                    digit.is_some_and(|d| {
                        (0..5).contains(&row)
                            && DIGITS[usize::from(d)][row as usize * 3 + usize::from(col)] == b'1'
                    })
                };
                let x = p.x + col;
                if on(p.new, row - gone + STEP) {
                    Some(if same {
                        self.blend(x, now)
                    } else {
                        self.color(self.to, x)
                    })
                } else if on(p.old, row - gone) {
                    Some(self.color(self.from, x))
                } else {
                    None
                }
            };
            for y in 0..3u16 {
                for col in 0..3 {
                    let (top, bottom) =
                        (dot(i32::from(y) * 2, col), dot(i32::from(y) * 2 + 1, col));
                    if top.or(bottom).is_some() {
                        let x = p.x + col;
                        out.push(Cell { x, y, top, bottom });
                    }
                }
            }
        }
        out
    }

    /// The same number in one row. A digit changes halfway through its roll.
    pub fn small(&self, now: u64) -> Vec<(char, Rgb)> {
        let mut out: Vec<(char, Rgb)> = Vec::new();
        for p in self.places(now).iter().rev() {
            let digit = if p.k < 0.5 { p.old } else { p.new };
            if let Some(d) = digit {
                // Spread as wide as the big one, so that all colors show.
                let x = out.len() as u16 * WIDE;
                let c = if p.old == p.new {
                    self.blend(x, now)
                } else {
                    self.color(if p.k < 0.5 { self.from } else { self.to }, x)
                };
                out.push((char::from(b'0' + d), c));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolling(from: u32, to: u32) -> Number {
        let mut n = Number::default();
        n.aim(from, true, 0, true, true);
        n.aim(to, true, 0, true, true);
        n
    }

    fn text(n: &Number, now: u64) -> String {
        n.small(now).iter().map(|(c, _)| *c).collect()
    }

    fn picture(n: &Number, now: u64) -> Vec<String> {
        let mut rows = vec![vec![' '; 16]; 3];
        for c in n.big(now) {
            rows[usize::from(c.y)][usize::from(c.x)] = match (c.top, c.bottom) {
                (Some(_), Some(_)) => '█',
                (Some(_), None) => '▀',
                _ => '▄',
            };
        }
        rows.iter()
            .map(|r| r.iter().collect::<String>().trim_end().to_owned())
            .collect()
    }

    #[test]
    fn a_new_digit_comes_from_above() {
        let n = rolling(48, 49);
        assert_eq!(picture(&n, 0), ["█ █ █▀█", "▀▀█ █▀█", "  ▀ ▀▀▀"]);
        // Halfway, the foot of the 9 is above the head of the 8.
        assert_eq!(picture(&n, ROLL_MS / 2), ["█ █ ▄▄█", "▀▀█ ▄▄▄", "  ▀ █▄█"]);
        assert_eq!(picture(&n, ROLL_MS), ["█ █ █▀█", "▀▀█ ▀▀█", "  ▀ ▀▀▀"]);
        assert!(n.is_rolling(ROLL_MS - 1) && !n.is_rolling(ROLL_MS));
        assert!(!rolling(48, 48).is_rolling(0));
    }

    /// Any change ends on the right number, never leaves the box and never
    /// lets two digits share a cell.
    #[test]
    fn every_change_is_clean() {
        let some = [
            0, 1, 7, 9, 10, 29, 30, 99, 100, 299, 300, 499, 500, 736, 999, 1_000,
        ];
        for a in some {
            for b in some {
                let n = rolling(a, b);
                for now in (0..n.end() + 50).step_by(20) {
                    let cells = n.big(now);
                    let mut seen: Vec<_> = cells.iter().map(|c| (c.x, c.y)).collect();
                    let all = seen.len();
                    seen.sort_unstable();
                    seen.dedup();
                    assert_eq!(seen.len(), all, "{a} to {b} at {now}");
                    let wide = WIDE * a.max(b).to_string().len() as u16;
                    assert!(cells.iter().all(|c| c.x < wide && c.y < 3));
                }
                assert_eq!(text(&n, 0), a.to_string(), "{a} to {b}");
                assert_eq!(text(&n, n.end()), b.to_string(), "{a} to {b}");
                assert_eq!(picture(&n, n.end()), picture(&rolling(b, b), 0));
            }
        }
    }

    /// Uneven steps look like dropped frames.
    #[test]
    fn all_digits_move_at_one_beat() {
        for (a, b) in [(48, 49), (99, 100), (299, 300), (100, 99)] {
            let n = rolling(a, b);
            let shape = |t| n.big(t).iter().map(|c| (c.x, c.y)).collect::<Vec<_>>();
            let steps: Vec<u64> = (1..=n.end())
                .filter(|&t| shape(t) != shape(t - 1) || picture(&n, t) != picture(&n, t - 1))
                .collect();
            assert!(steps.len() >= STEP as usize, "{a} to {b}: {steps:?}");
            for pair in steps.windows(2) {
                let gap = pair[1] - pair[0];
                let late = gap % BEAT_MS;
                assert!(
                    gap <= 2 * BEAT_MS + 1 && late.min(BEAT_MS - late) <= 1,
                    "{a} to {b}: {steps:?}"
                );
            }
        }
    }

    #[test]
    fn the_last_digit_goes_first() {
        let n = rolling(299, 300);
        let arrived = |i: u64| i * LATER_MS + ROLL_MS / 2;
        assert_eq!(text(&n, arrived(0)), "290");
        assert_eq!(text(&n, arrived(1)), "200");
        assert_eq!(text(&n, arrived(2)), "300");
    }

    #[test]
    fn news_waits_for_the_end_of_a_roll() {
        let mut n = rolling(48, 49);
        n.aim(50, true, ROLL_MS / 2, true, true);
        assert_eq!(n.to, 49);
        n.aim(50, true, ROLL_MS, true, true);
        assert_eq!((n.from, n.to, n.start), (49, 50, ROLL_MS));
    }

    #[test]
    fn the_first_number_and_no_animation_do_not_roll() {
        let mut n = Number::default();
        n.aim(0, false, 0, true, true);
        n.aim(736, true, 10, true, true);
        assert!(!n.is_rolling(10));
        n.aim(737, true, 20, false, true);
        assert!(!n.is_rolling(20) && n.frame_ms(20).is_none());
        assert_eq!(text(&n, 20), "737");
    }

    #[test]
    fn colors_follow_the_steps() {
        let at = |v| rolling(v, v).small(0)[0].1;
        assert_eq!(at(0), at(29));
        assert_eq!(at(30), at(99));
        for (a, b) in [(29, 30), (99, 100), (299, 300), (499, 500)] {
            assert_ne!(at(a), at(b));
            // On the way, each digit has the color of the number it is from.
            let n = rolling(a, b);
            let old = n.color(a, 0);
            assert!(n.big(0).iter().all(|c| c.top.or(c.bottom) == Some(old)));
        }
        // A digit that stays changes its color little by little.
        let n = rolling(23, 33);
        let mid = n.small(ROLL_MS / 2 + LATER_MS)[1].1;
        assert!(mid != n.color(23, 0) && mid != n.color(33, 0));
    }

    #[test]
    fn the_rainbow_flows_to_the_right_and_rests() {
        let mut n = rolling(500, 500);
        let before = n.color(500, 3);
        assert_eq!(n.frame_ms(0), Some(FLOW_FRAME_MS));
        // One cell further, one cell's time later.
        n.aim(500, true, FLOW_MS / FLOW_CELLS as u64, true, true);
        let after = n.color(500, 4);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 2;
        assert!(near(before.0, after.0) && near(before.1, after.1) && near(before.2, after.2));
        n.aim(500, true, 1_000, true, false);
        let rest = n.flow;
        n.aim(500, true, 9_000, true, false);
        assert_eq!(n.flow, rest);
        assert_eq!(n.frame_ms(9_000), None);
        // Other numbers need no frames at all.
        assert_eq!(rolling(499, 499).frame_ms(0), None);
        assert_eq!(rainbow(0.0), (255, 128, 128));
    }
}
