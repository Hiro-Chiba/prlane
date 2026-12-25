//! How long to wait before asking GitHub again. Arithmetic only.
//!
//! The quota is shared with `gh` and other tools, so this backs off early and leaves some.

use crate::text::Ts;

/// Part of the limit left to other tools, as a divisor (10%).
pub const RESERVE_DIVISOR: u32 = 10;
/// The longest stretch when little is left. Turns 5 seconds into 5 minutes.
const MAX_STRETCH: f64 = 60.0;
/// Rest for three times as long as the answer took, to stay clear of GitHub's CPU limit.
const LATENCY_FACTOR: u64 = 3;

#[derive(Clone, Copy, Debug)]
pub struct Quota {
    pub limit: u32,
    pub remaining: u32,
    pub reset_at: Ts,
}

#[derive(Clone, Debug)]
pub struct Pace {
    pub watch_secs: u32,
    pub list_secs: u32,
    pub quota: Option<Quota>,
    /// Points per query, smoothed from what was really charged.
    watch_cost: f64,
    list_cost: f64,
    latency_ms: u64,
    failures: u32,
}

impl Pace {
    pub fn new(watch_secs: u32, list_secs: u32) -> Pace {
        Pace {
            watch_secs,
            list_secs,
            quota: None,
            watch_cost: 1.0,
            list_cost: 4.0,
            latency_ms: 0,
            failures: 0,
        }
    }

    pub fn spent_watch(&mut self, cost: u32) {
        self.watch_cost = smooth(self.watch_cost, cost);
    }

    pub fn spent_list(&mut self, cost: u32) {
        self.list_cost = smooth(self.list_cost, cost);
    }

    pub fn took(&mut self, ms: u64) {
        self.latency_ms = (self.latency_ms * 3 + ms) / 4;
    }

    /// By how much to stretch the intervals, 1 or more.
    pub fn stretch(&self, now: Ts) -> f64 {
        let Some(q) = self.quota else { return 1.0 };
        let left = (q.reset_at - now) as f64;
        if left <= 0.0 {
            return 1.0;
        }
        let usable = f64::from(q.remaining.saturating_sub(q.limit / RESERVE_DIVISOR));
        let per_sec = self.watch_cost / f64::from(self.watch_secs)
            + self.list_cost / f64::from(self.list_secs);
        let need = per_sec * left;
        if usable <= 0.0 {
            return MAX_STRETCH;
        }
        (need / usable).clamp(1.0, MAX_STRETCH)
    }

    /// Seconds until the next watch.
    pub fn watch_delay(&self, now: Ts) -> u32 {
        let slow = (self.latency_ms * LATENCY_FACTOR).div_ceil(1000) as u32;
        stretched(self.watch_secs, self.stretch(now)).max(slow)
    }

    pub fn list_delay(&self, now: Ts) -> u32 {
        stretched(self.list_secs, self.stretch(now)).max(self.watch_delay(now))
    }

    /// When the quota comes back, if it is used up.
    pub fn blocked_until(&self, now: Ts) -> Option<Ts> {
        self.quota
            .filter(|q| q.remaining == 0 && q.reset_at > now)
            .map(|q| q.reset_at + 1)
    }

    pub fn succeeded(&mut self) {
        self.failures = 0;
    }

    /// Longer after every failure in a row: 5, 10, 20, 40, 60 seconds.
    pub fn failed(&mut self) -> u32 {
        self.failures += 1;
        (5u32 << (self.failures - 1).min(4)).min(60)
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }
}

fn smooth(old: f64, new: u32) -> f64 {
    old * 0.8 + f64::from(new) * 0.2
}

fn stretched(base: u32, by: f64) -> u32 {
    (f64::from(base) * by).ceil() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pace(remaining: u32, secs_left: i64) -> Pace {
        let mut p = Pace::new(5, 30);
        p.quota = Some(Quota {
            limit: 5_000,
            remaining,
            reset_at: secs_left,
        });
        p
    }

    #[test]
    fn plenty_left_means_five_seconds() {
        assert_eq!(pace(5_000, 3_600).watch_delay(0), 5);
        assert_eq!(pace(5_000, 3_600).list_delay(0), 30);
    }

    #[test]
    fn slows_down_as_the_quota_shrinks() {
        let d: Vec<u32> = [5_000, 1_500, 1_000, 700, 501, 500, 0]
            .map(|r| pace(r, 3_600).watch_delay(0))
            .to_vec();
        assert!(d.windows(2).all(|w| w[0] <= w[1]), "{d:?}");
        assert_eq!(d[0], 5);
        assert_eq!(*d.last().unwrap(), 300);
    }

    /// The part for other tools is touched only at the slowest pace, and once
    /// the quota is back nothing is slow any more.
    #[test]
    fn the_reserve_starts_at_a_tenth() {
        assert_eq!(pace(500, 3_600).stretch(0), MAX_STRETCH);
        assert!(pace(501, 3).stretch(0) < 2.0);
        assert_eq!(pace(0, 900).watch_delay(899), 300);
        assert_eq!(pace(0, 900).watch_delay(900), 5);
    }

    /// Whatever is left at the start, the part for other tools stays untouched.
    #[test]
    fn never_eats_the_reserve() {
        for start in (600..=5_000).step_by(100) {
            let mut p = pace(start, 3_600);
            let (mut now, mut next_watch, mut next_list) = (0, 0, 0);
            while now < 3_600 {
                let spend = |p: &mut Pace, c: u32| {
                    let q = p.quota.as_mut().unwrap();
                    q.remaining = q.remaining.saturating_sub(c);
                };
                if now >= next_list {
                    spend(&mut p, 4);
                    next_list = now + i64::from(p.list_delay(now));
                }
                if now >= next_watch {
                    spend(&mut p, 1);
                    next_watch = now + i64::from(p.watch_delay(now));
                }
                now += 1;
            }
            let left = p.quota.unwrap().remaining;
            assert!(left >= 480, "from {start}, {left} left");
        }
    }

    #[test]
    fn slow_answers_get_room() {
        let mut p = pace(5_000, 3_600);
        for _ in 0..20 {
            p.took(4_000);
        }
        assert!(p.watch_delay(0) >= 11);
    }

    #[test]
    fn retry_backs_off_and_recovers() {
        let mut p = Pace::new(5, 30);
        let waits: Vec<u32> = (0..6).map(|_| p.failed()).collect();
        assert_eq!(waits, [5, 10, 20, 40, 60, 60]);
        p.succeeded();
        assert_eq!(p.failed(), 5);
    }

    #[test]
    fn empty_quota_waits_for_the_reset() {
        assert_eq!(pace(0, 900).blocked_until(0), Some(901));
        assert_eq!(pace(1, 900).blocked_until(0), None);
        assert_eq!(pace(0, 900).blocked_until(899), Some(901));
        assert_eq!(pace(0, 900).blocked_until(900), None);
    }
}
