//! Text for the terminal: making it safe, fitting it into cells, writing times.

use crate::ui_labels::Labels;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use serde::{Deserialize, Deserializer};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Seconds since the Unix epoch.
pub type Ts = i64;

pub const MINUTE: i64 = 60;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;

pub fn now() -> Ts {
    Timestamp::now().as_second()
}

/// Makes text written by others safe to show. Drops characters that could drive the terminal or disguise the text, and joins lines.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars() {
        if c.is_whitespace() || c == '\u{2800}' {
            gap = !out.is_empty();
            continue;
        }
        if c.is_control() || is_invisible(c) {
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(c);
    }
    out
}

/// Characters that show nothing but change the meaning, such as zero width and bidirectional ones.
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
        | '\u{180B}'..='\u{180F}'
        | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
        | '\u{FFF0}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}')
}

/// Cleaned on arrival. Nothing else reaches the screen or the files.
pub fn de_clean<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(clean(&String::deserialize(d)?))
}

pub fn width(s: &str) -> usize {
    s.width()
}

/// Fits text into `max` cells and marks the cut.
pub fn fit(s: &str, max: usize, ascii: bool) -> String {
    if s.width() <= max {
        return s.to_owned();
    }
    let mark = if ascii { ".." } else { "…" };
    let room = max.saturating_sub(mark.width());
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > room {
            break;
        }
        used += w;
        out.push(c);
    }
    if max >= mark.width() {
        out.push_str(mark);
    }
    out
}

/// Breaks lines by width. Japanese has no spaces between words, so any character can end a line.
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let max = max.max(2);
    let mut lines = vec![String::new()];
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > max {
            lines.push(String::new());
            used = 0;
        }
        used += w;
        lines.last_mut().expect("starts with one line").push(c);
    }
    lines
}

/// Cuts out a part that keeps the place at `around` visible.
pub fn excerpt(s: &str, around: Option<usize>, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_owned();
    }
    let start = around
        .unwrap_or(0)
        .saturating_sub(max_chars / 3)
        .min(total - max_chars);
    let mut out: String = s.chars().skip(start).take(max_chars).collect();
    if start > 0 {
        out.insert(0, '…');
    }
    if start + max_chars < total {
        out.push('…');
    }
    out
}

/// A duration in its largest unit.
pub fn span(secs: i64, l: &Labels) -> String {
    match secs.max(0) {
        s if s < MINUTE => l.now.to_owned(),
        s if s < HOUR => (l.minutes)(s / MINUTE),
        s if s < DAY => (l.hours)(s / HOUR),
        s => (l.days)(s / DAY),
    }
}

/// Like `span`, but counts seconds too. For things that move every second.
pub fn short_span(secs: i64, l: &Labels) -> String {
    if (0..MINUTE).contains(&secs) {
        (l.seconds)(secs)
    } else {
        span(secs, l)
    }
}

fn local(ts: Ts) -> ZonedDateTime {
    Timestamp::from_second(ts)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(TimeZone::system())
}

pub fn hms(ts: Ts) -> String {
    local(ts).strftime("%H:%M:%S").to_string()
}

pub fn hm(ts: Ts) -> String {
    local(ts).strftime("%H:%M").to_string()
}

pub fn month_day(ts: Ts) -> String {
    local(ts).strftime("%-m/%-d").to_string()
}

pub fn iso(ts: Ts) -> String {
    local(ts).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

pub fn day_start(ts: Ts) -> Ts {
    start_of(local(ts).date(), ts)
}

pub fn month_start(ts: Ts) -> Ts {
    start_of(local(ts).date().first_of_month(), ts)
}

/// jiff moves a midnight skipped by daylight saving to the first real time.
fn start_of(day: Date, fallback: Ts) -> Ts {
    day.to_zoned_datetime(TimeZone::system())
        .map_or(fallback, |z| z.timestamp().as_second())
}

/// Reads GitHub's ISO 8601 dates.
pub fn de_ts<'de, D: Deserializer<'de>>(d: D) -> Result<Ts, D::Error> {
    let s = String::deserialize(d)?;
    parse_ts(&s).ok_or_else(|| serde::de::Error::custom("bad date"))
}

pub fn de_opt_ts<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Ts>, D::Error> {
    Option::<String>::deserialize(d)?
        .map(|s| parse_ts(&s).ok_or_else(|| serde::de::Error::custom("bad date")))
        .transpose()
}

pub fn parse_ts(s: &str) -> Option<Ts> {
    s.parse::<Timestamp>().ok().map(Timestamp::as_second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_removes_terminal_control_and_disguise() {
        assert_eq!(clean("a\x1b[31mred\x07\n b\u{9b}2J"), "a[31mred b2J");
        assert_eq!(clean("abc\u{202e}fdp.exe"), "abcfdp.exe");
        assert_eq!(clean("  日本 語\t\r\n続き  "), "日本 語 続き");
        assert_eq!(clean("x\u{200b}\u{feff}y\u{e0041}"), "xy");
    }

    #[test]
    fn fit_counts_columns_not_chars() {
        assert_eq!(fit("検索画面を直す", 14, false), "検索画面を直す");
        assert_eq!(fit("検索画面を直す", 9, false), "検索画面…");
        assert_eq!(fit("検索画面を直す", 8, false), "検索画…");
        assert_eq!(fit("検索画面を直す", 9, true), "検索画..");
        for max in 0..20 {
            assert!(width(&fit("検a索b画c面d", max, false)) <= max);
        }
    }

    #[test]
    fn wrap_never_exceeds() {
        for line in wrap("検索画面のreadme.mdを直す", 7) {
            assert!(width(&line) <= 7, "{line}");
        }
    }

    #[test]
    fn excerpt_keeps_the_match() {
        let s = format!("{}ここは別PRで{}", "あ".repeat(100), "い".repeat(100));
        assert!(excerpt(&s, Some(103), 30).contains("別PR"));
        assert_eq!(excerpt("短い", None, 30), "短い");
    }

    #[test]
    fn spans() {
        let l = crate::ui_labels::choose(Some("ja"));
        assert_eq!(span(-5, l), "今");
        assert_eq!(span(61, l), "1分");
        assert_eq!(span(7_300, l), "2時間");
        assert_eq!(span(86_400 * 3, l), "3日");
        assert_eq!(short_span(12, l), "12秒");
    }

    #[test]
    fn day_and_month_bounds() {
        let t = now();
        assert!(day_start(t) <= t && t - day_start(t) < 86_400 + 3_600);
        assert!(month_start(t) <= day_start(t));
    }
}
