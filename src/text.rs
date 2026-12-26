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

/// Like `clean`, but keeps the lines, their indent and tabs, for texts and code.
pub fn clean_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for line in s.lines() {
        for c in line.chars() {
            match c {
                '\t' => out.push(c),
                c if c.is_whitespace() || c == '\u{2800}' => out.push(' '),
                c if c.is_control() || is_invisible(c) => {}
                c => out.push(c),
            }
        }
        out.truncate(out.trim_end_matches([' ', '\t']).len());
        out.push('\n');
    }
    let end = out.trim_end().len();
    out.truncate(end);
    let start = out.len() - out.trim_start_matches('\n').len();
    out.split_off(start)
}

/// At most `max` characters, and how many were left out.
pub fn cut(mut s: String, max: usize) -> (String, usize) {
    let Some((at, _)) = s.char_indices().nth(max) else {
        return (s, 0);
    };
    let rest = s[at..].chars().count();
    s.truncate(at);
    (s, rest)
}

/// Characters that show nothing but change the meaning, such as zero width and bidirectional ones.
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
        | '\u{180B}'..='\u{180F}'
        | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
        | '\u{FFF0}'..='\u{FFFB}' | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0000}'..='\u{E0FFF}')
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

/// Breaks lines by width. Chinese and Japanese have no spaces between words, so any of their
/// characters can end a line. Words of other languages stay whole where they can.
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let max = max.max(2);
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{AC00}'..='\u{D7A3}');
    // Accents that follow their letter have no width of their own.
    let in_word = |c: char| match c.width() {
        Some(0) => true,
        Some(1) => c.is_alphanumeric() || c == '_',
        _ => hangul(c),
    };
    let mut lines = Vec::new();
    let mut line = String::new();
    for c in s.chars() {
        if width(&line) + c.width().unwrap_or(0) > max {
            let kept = line.trim_end_matches(in_word).len();
            let word = if in_word(c) && kept > 0 {
                line.split_off(kept)
            } else {
                String::new()
            };
            lines.push(std::mem::replace(&mut line, word));
            if c == ' ' {
                continue;
            }
        }
        line.push(c);
    }
    lines.push(line);
    lines
}

/// Cuts out a part that keeps the place at `around` visible. Begins and ends with a sentence
/// where one is near.
pub fn excerpt(s: &str, around: Option<usize>, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let total = chars.len();
    if total <= max_chars {
        return s.to_owned();
    }
    let at = around.unwrap_or(0);
    let begins = |i: usize| {
        let before = chars[..i].iter().rev().find(|c| **c != ' ');
        let spaced = chars[i - 1] == ' ';
        chars[i] != ' '
            && before.is_some_and(|c| {
                matches!(c, '。' | '！' | '？') || spaced && matches!(c, '.' | '!' | '?')
            })
    };
    let earliest = at.saturating_sub(max_chars / 3).min(total - max_chars);
    let start = if earliest == 0 {
        0
    } else {
        (earliest..=at.min(total - 1))
            .find(|&i| begins(i))
            .unwrap_or(earliest)
    };
    let latest = (start + max_chars).min(total);
    let end = if latest == total {
        total
    } else {
        // A sentence that would leave less than half is not near.
        (start.max(at) + 1..=latest)
            .rev()
            .find(|&i| i >= start + max_chars / 2 && begins(i))
            .unwrap_or(latest)
    };
    let mut out: String = chars[start..end].iter().collect();
    if start > 0 && !begins(start) {
        out.insert(0, '…');
    }
    if end < total {
        out.truncate(out.trim_end().len());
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
    fn clean_lines_keeps_the_shape_only() {
        assert_eq!(
            clean_lines("\n\r\na  b \t\r\n\n\tif x {\u{3000}y\n\n"),
            "a  b\n\n\tif x { y"
        );
        assert_eq!(clean_lines("  indent\n    more"), "  indent\n    more");
        for s in ["", "\n", " \t\n ", "\u{200b}"] {
            assert_eq!(clean_lines(s), "", "{s:?}");
        }
    }

    #[test]
    fn cut_counts_characters() {
        for (max, want, left) in [
            (0, "", 3),
            (2, "日本", 1),
            (3, "日本語", 0),
            (4, "日本語", 0),
        ] {
            assert_eq!(cut("日本語".into(), max), (want.to_owned(), left));
        }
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
        // As long as allowed, and one more.
        let s = "あ".repeat(31);
        assert_eq!(excerpt(&s[3..], None, 30), &s[3..]);
        assert_eq!(excerpt(&s, None, 30), format!("{}…", &s[3..]));
        assert_eq!(excerpt(&s, Some(30), 30), format!("…{}", &s[3..]));
    }

    #[test]
    fn excerpt_begins_and_ends_with_a_sentence() {
        let s = "Thanks a lot for this. The name can change in a separate PR. It is used twice. \
                 Everything else here looks good to me and can go in";
        let at = s.find("separate").unwrap();
        assert_eq!(
            excerpt(s, Some(at), 80),
            "The name can change in a separate PR. It is used twice.…"
        );
        assert_eq!(
            excerpt(s, None, 70),
            "Thanks a lot for this. The name can change in a separate PR.…"
        );
        let s = format!(
            "{}。型は別PRで直します。{}",
            "あ".repeat(60),
            "い".repeat(60)
        );
        assert!(excerpt(&s, Some(63), 40).starts_with("型は別PRで"));
    }

    #[test]
    fn wrap_keeps_words_whole() {
        assert_eq!(
            wrap("型から is_enabled を外す", 14),
            ["型から ", "is_enabled を", "外す"]
        );
        assert_eq!(wrap("one two", 3), ["one", "two"]);
        assert_eq!(wrap("ler configuração", 14), ["ler ", "configuração"]);
        assert_eq!(
            wrap("a configurac\u{327}a\u{303}o", 12),
            ["a ", "configurac\u{327}a\u{303}o"]
        );
        assert_eq!(wrap("чтение настроек", 12), ["чтение ", "настроек"]);
        assert_eq!(wrap("설정 불러오기", 12), ["설정 ", "불러오기"]);
        assert_eq!(wrap("读取设置文件", 7), ["读取设", "置文件"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("", 5), [""]);
    }

    #[test]
    fn spans() {
        let l = crate::ui_labels::choose(Some("ja"));
        assert_eq!(span(-5, l), "今");
        for (secs, want) in [
            (0, "今"),
            (59, "今"),
            (60, "1分"),
            (119, "1分"),
            (120, "2分"),
            (3_599, "59分"),
            (3_600, "1時間"),
            (86_399, "23時間"),
            (86_400, "1日"),
            (172_799, "1日"),
            (172_800, "2日"),
        ] {
            assert_eq!(span(secs, l), want, "{secs}");
        }
        assert_eq!(short_span(0, l), "0秒");
        assert_eq!(short_span(59, l), "59秒");
        assert_eq!(short_span(60, l), "1分");
    }

    /// Runs the rest of the test `name` again in a process of that time zone,
    /// because it is read once per process. Tells whether this is that process.
    fn in_zone(zone: &str, name: &str) -> bool {
        const ASKED: &str = "PRLANE_TEST_ZONE";
        if std::env::var_os(ASKED).is_some() {
            return true;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("text::tests::{name}")])
            .env(ASKED, "1")
            .env("TZ", zone)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("1 passed"), "{said}");
        false
    }

    fn at(s: &str) -> Ts {
        parse_ts(s).unwrap()
    }

    #[test]
    fn day_and_month_turn_at_midnight_in_japan() {
        if !in_zone("Asia/Tokyo", "day_and_month_turn_at_midnight_in_japan") {
            return;
        }
        let turn = at("2026-12-31T15:00:00Z");
        assert_eq!(month_start(turn - 1), at("2026-11-30T15:00:00Z"));
        assert_eq!(day_start(turn - 1), at("2026-12-30T15:00:00Z"));
        assert_eq!((month_start(turn), day_start(turn)), (turn, turn));
        assert_eq!(iso(turn), "2027-01-01T00:00:00+09:00");
    }

    /// Days of 23 and 25 hours.
    #[test]
    fn days_with_a_change_of_the_clock() {
        if !in_zone("America/New_York", "days_with_a_change_of_the_clock") {
            return;
        }
        for (start, hours) in [("2026-03-08T05:00:00Z", 23), ("2026-11-01T04:00:00Z", 25)] {
            let (start, end) = (at(start), at(start) + hours * HOUR);
            assert_eq!(day_start(start - 1), start - DAY);
            assert_eq!(day_start(start), start);
            assert_eq!(day_start(end - 1), start);
            assert_eq!(day_start(end), end);
        }
        // The month that starts before the change ends after it.
        let november = at("2026-11-01T04:00:00Z");
        assert_eq!(month_start(at("2026-12-01T05:00:00Z") - 1), november);
        assert_eq!(iso(november), "2026-11-01T00:00:00-04:00");
    }

    /// Where the clock skips midnight, the day starts at one.
    #[test]
    fn a_day_without_a_midnight() {
        if !in_zone("America/Santiago", "a_day_without_a_midnight") {
            return;
        }
        let start = at("2026-09-06T04:00:00Z");
        assert_eq!(iso(start), "2026-09-06T01:00:00-03:00");
        assert_eq!(day_start(start), start);
        assert_eq!(day_start(start + HOUR), start);
        assert_eq!(day_start(start - 1), at("2026-09-05T04:00:00Z"));
    }

    #[test]
    fn day_and_month_bounds() {
        let t = now();
        assert!(day_start(t) <= t && t - day_start(t) < 86_400 + 3_600);
        assert!(month_start(t) <= day_start(t));
    }
}
