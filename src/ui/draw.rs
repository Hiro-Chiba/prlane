//! Turns the state into cells. Cards are drawn last, so one on its way passes
//! over the frames and the cards at rest.

use crate::classify::Column;
use crate::config::Density;
use crate::conflict_report::{self, Tone as Said};
use crate::digest::{SEP, people, without_prefix};
use crate::followups;
use crate::later::{self, Standing};
use crate::model::{Detail, Note, Pr};
use crate::status::card_line;
use crate::talk::{self, Item, State};
use crate::text::{self, Ts, fit, short_span, width, wrap};
use crate::ui::app::{Anchor, App, Hit, LIT_SECS, Mode};
use crate::ui::can_open;
use crate::ui::motion::Spot;
use crate::ui::number::{Cell, Rgb};
use crate::ui::theme::{Depth, Theme, Tone};
use crate::view;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

const CARD_ROWS: u16 = 3;
/// Cells of a big digit, with the gap behind it.
const BIG_DIGIT: u16 = 4;
/// Lines of code above a comment. The one it is about is the last.
const CODE_LINES: usize = 3;
const MIN_WIDTH: u16 = 24;
const MIN_HEIGHT: u16 = 9;
/// Lanes of 19 cells. Every reason fits there without being cut.
const FOUR_ACROSS: u16 = 79;
/// From here, four lanes are wide enough whatever the height.
const FOUR_WIDE: u16 = 100;
const TWO_ACROSS: u16 = 44;
/// Two by two halves the height, so each lane must still show four cards.
/// Between `FOUR_ACROSS` and `FOUR_WIDE` it has to be worth more than that.
const TWO_DOWN: u16 = 30;
const TWO_DOWN_WIDE: u16 = 36;
/// The longest error that fits in the corner, beside the time of the next try.
const CORNER_ERROR: usize = 24;
/// Longer lines are hard to follow back to their start.
const READING_WIDTH: usize = 80;
const BIG_NUMBER_HEIGHT: u16 = 22;

struct Lines {
    h: &'static str,
    v: &'static str,
    corners: [&'static str; 4],
    /// The lane in use has a stronger top. Its sides stay thin, because a
    /// strong side is the scroll bar.
    strong_h: &'static str,
    strong_top: [&'static str; 2],
    thumb: &'static str,
    bar: &'static str,
    /// The first row of a card that touches the one above.
    bar_top: &'static str,
    dot: &'static str,
    on: &'static str,
    off: &'static str,
    /// Begun, but not done.
    half: &'static str,
}

const FINE: Lines = Lines {
    h: "─",
    v: "│",
    corners: ["┌", "┐", "└", "┘"],
    strong_h: "━",
    strong_top: ["┍", "┑"],
    thumb: "┃",
    bar: "▌",
    bar_top: "▖",
    dot: "●",
    on: "✓",
    off: " ",
    half: "~",
};
const ASCII: Lines = Lines {
    h: "-",
    v: "|",
    corners: ["+", "+", "+", "+"],
    strong_h: "=",
    strong_top: ["+", "+"],
    thumb: "#",
    bar: "|",
    bar_top: "|",
    dot: "*",
    on: "x",
    off: " ",
    half: "~",
};

struct Pen<'a> {
    buf: &'a mut Buffer,
    ascii: bool,
}

impl Pen<'_> {
    /// Writes at most `max` cells and returns how many were used.
    fn put(&mut self, x: u16, y: u16, s: &str, max: u16, style: Style) -> u16 {
        let area = self.buf.area;
        if y >= area.bottom() || x >= area.right() || max == 0 {
            return 0;
        }
        let max = max.min(area.right() - x);
        let swapped;
        let s = if self.ascii && s.contains(['·', '…', '↑', '↓']) {
            swapped = s
                .replace('·', "-")
                .replace('…', "..")
                .replace('↑', "^")
                .replace('↓', "v");
            swapped.as_str()
        } else {
            s
        };
        let s = fit(s, max.into(), self.ascii);
        self.buf.set_stringn(x, y, &s, max.into(), style);
        width(&s) as u16
    }

    fn right(&mut self, right: u16, y: u16, parts: &[(&str, Style)]) {
        let total: usize = parts.iter().map(|(s, _)| width(s)).sum();
        let mut x = right.saturating_sub(total as u16);
        for (s, style) in parts {
            x += self.put(x, y, s, right.saturating_sub(x), *style);
        }
    }

    fn keys(&mut self, x: u16, y: u16, max: u16, keys: &[(&str, &str)], key: Style) -> u16 {
        let mut at = x;
        for (i, (k, what)) in keys.iter().enumerate() {
            let gap = if i == 0 { 0 } else { 2 };
            let need = gap + width(k) + 1 + width(what);
            if usize::from(at - x) + need > max.into() {
                break;
            }
            at += gap as u16;
            at += self.put(at, y, k, max, key) + 1;
            at += self.put(at, y, what, max, Style::new());
        }
        at
    }

    /// `lead` is how many cells of the line come before the title.
    fn frame(&mut self, r: Rect, title: &str, style: Style, bold: bool, lead: u16) {
        let g = if self.ascii { &ASCII } else { &FINE };
        if r.width < 2 || r.height < 2 {
            return;
        }
        let (top, [left_top, right_top]) = if bold {
            (g.strong_h, g.strong_top)
        } else {
            (g.h, [g.corners[0], g.corners[1]])
        };
        let (right, bottom) = (r.right() - 1, r.bottom() - 1);
        for x in r.x + 1..right {
            self.put(x, r.y, top, 1, style);
            self.put(x, bottom, g.h, 1, style);
        }
        for y in r.y + 1..bottom {
            self.put(r.x, y, g.v, 1, style);
            self.put(right, y, g.v, 1, style);
        }
        for (x, y, c) in [
            (r.x, r.y, left_top),
            (right, r.y, right_top),
            (r.x, bottom, g.corners[2]),
            (right, bottom, g.corners[3]),
        ] {
            self.put(x, y, c, 1, style);
        }
        if r.width > 6 && !title.is_empty() {
            let s = if bold {
                style.add_modifier(Modifier::BOLD)
            } else {
                style
            };
            let t = fit(title, usize::from(r.width - 4 - lead), self.ascii);
            let room = r.width - 2 - lead;
            self.put(r.x + 1 + lead, r.y, &format!(" {t} "), room, s);
        }
    }

    fn clear(&mut self, r: Rect) {
        let r = r.intersection(self.buf.area);
        for y in r.top()..r.bottom() {
            // Half of a wide character may stick out on the left. Left alone,
            // it would hide the first cell written here.
            if r.x > self.buf.area.x && width(self.buf[(r.x - 1, y)].symbol()) > 1 {
                self.buf[(r.x - 1, y)].reset();
            }
            for x in r.left()..r.right() {
                self.buf[(x, y)].reset();
            }
        }
    }
}

/// Where the frame of each visible lane goes.
struct Plan {
    lanes: Vec<(usize, Rect)>,
    big: bool,
    /// The row for a notice.
    notice: u16,
    /// The row for the names of the lanes, when only one of them fits.
    tabs: Option<u16>,
}

/// Fits the board to the window. `notice` is whether there is something to say
/// above the lanes, which takes a row even where rows are short.
fn plan(area: Rect, col: usize, notice: bool) -> Plan {
    let (w, h) = (area.width, area.height);
    let two = if w >= FOUR_ACROSS {
        w < FOUR_WIDE && h >= TWO_DOWN_WIDE
    } else {
        w >= TWO_ACROSS && h >= TWO_DOWN
    };
    let four = w >= FOUR_ACROSS && !two;
    let single = !two && !four;
    let big = h >= BIG_NUMBER_HEIGHT && w >= TWO_ACROSS;
    let top = if big { 4 } else { 1 };
    let extra = if single {
        1 + u16::from(notice)
    } else {
        u16::from(big || notice)
    };
    let body = Rect {
        x: area.x,
        y: area.y + top + extra,
        width: w,
        height: h.saturating_sub(top + extra + 1),
    };
    let across = |n: u16, y: u16, h: u16| {
        let gaps = n - 1;
        let w = (body.width - gaps) / n;
        let extra = (body.width - gaps) % n;
        (0..n).map(move |i| Rect {
            x: body.x + i * (w + 1) + i.min(extra),
            y,
            width: w + u16::from(i < extra),
            height: h,
        })
    };
    let lanes = if four {
        across(4, body.y, body.height).enumerate().collect()
    } else if two {
        let h = body.height / 2;
        across(2, body.y, h)
            .chain(across(2, body.y + h, body.height - h))
            .enumerate()
            .collect()
    } else {
        vec![(col, body)]
    };
    Plan {
        lanes,
        big,
        notice: area.y + top,
        tabs: single.then(|| body.y - 1),
    }
}

/// Too long for the corner, so it goes above the lanes.
fn long_error(app: &App) -> Option<&String> {
    app.pulse.error.as_ref().filter(|e| width(e) > CORNER_ERROR)
}

pub fn draw(f: &mut Frame, app: &mut App, now: Ts, ms: u64) {
    let area = f.area();
    app.hits.clear();
    let mut p = Pen {
        buf: f.buffer_mut(),
        ascii: app.theme.ascii,
    };
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        p.put(
            area.x,
            area.y,
            app.labels.too_small,
            area.width,
            Style::new(),
        );
        return;
    }
    let notice = long_error(app).is_some() || app.pulse.warning.is_some();
    let plan = plan(area, app.col, notice);
    header(&mut p, app, area, &plan, now, ms);
    match &app.mode {
        Mode::Board | Mode::Hold { .. } => lanes(&mut p, app, &plan, now, ms),
        _ => {
            let body = Rect {
                y: plan.lanes[0].1.y,
                height: (area.bottom() - 1).saturating_sub(plan.lanes[0].1.y),
                ..area
            };
            sheet(&mut p, app, body, now);
        }
    }
    footer(&mut p, app, area, now);
    if let Mode::Hold { text, .. } = &app.mode {
        let x = app.labels.hold_prompt;
        let at = area.x + (width(x) + 2 + width(text)) as u16;
        f.set_cursor_position(Position::new(at.min(area.right() - 1), area.bottom() - 1));
    }
}

fn header(p: &mut Pen, app: &mut App, area: Rect, plan: &Plan, now: Ts, ms: u64) {
    let (l, t, b) = (app.labels, app.theme, app.board.clone());
    let muted = t.fg(Tone::Muted);
    let g = if p.ascii { &ASCII } else { &FINE };
    // Nothing moves beside a text that is being read.
    let reading = !matches!(app.mode, Mode::Board | Mode::Hold { .. });
    let flowing = app.focused && !reading && t.depth != Depth::None;
    let scope = app.scope();
    app.number.aim(
        b.month_merged(&scope),
        !b.viewer.is_empty(),
        ms,
        app.cfg.animation,
        flowing,
    );
    let today = b
        .prs
        .iter()
        .filter(|p| view::merged_today(p, now) && scope.includes(&p.repo))
        .count();
    let today = (l.today_merged)(today);
    let open = app.open_count();
    let count = open.and_then(|n| u32::try_from(n).ok());
    app.open.aim(
        count.unwrap_or(0),
        count.is_some(),
        ms,
        app.cfg.animation,
        false,
    );
    let both = open.map(|n| format!("{}{SEP}{today}", (l.open_count)(n)));

    let (tone, state) = if let Some(e) = &app.pulse.error {
        let wait = app.pulse.next_try_at - now;
        let retry = (l.retry_in)(&short_span(wait.max(1), l));
        // Only a short reason fits here. The full one goes in the notice row.
        let s = if width(e) <= CORNER_ERROR {
            format!("{e}{SEP}{retry}")
        } else {
            retry
        };
        (Tone::Red, s)
    } else if app.pulse.fetched_at == 0 {
        (Tone::Yellow, l.loading.to_owned())
    } else if b.loading > 0 {
        (Tone::Yellow, (l.loading_left)(b.loading))
    } else if !app.is_fresh(now) {
        let age = short_span(now - app.pulse.fetched_at, l);
        (Tone::Yellow, (l.updated_ago)(&age))
    } else if app.pulse.interval > app.cfg.watch_seconds * 2 {
        let every = short_span(app.pulse.interval.into(), l);
        (Tone::Yellow, (l.slowed_down)(&every))
    } else {
        (Tone::Green, l.just_updated.to_owned())
    };
    let state = format!("{} {state}", g.dot);
    let who = if b.viewer.is_empty() {
        String::new()
    } else {
        format!("@{}", b.viewer)
    };
    let limited = app
        .cfg
        .organizations_only
        .then_some(match &b.organizations {
            None => l.finding_organizations,
            Some(o) if o.is_empty() => l.no_organizations,
            Some(_) => l.organizations_only,
        });
    let repos = match (limited, app.cfg.exclude.len()) {
        (None, 0) => l.all_repos.to_owned(),
        (None, n) => (l.excluded_count)(n),
        (Some(s), 0) => s.to_owned(),
        (Some(s), n) => format!("{s}{SEP}{}", (l.excluded_count)(n)),
    };

    if plan.big {
        p.put(area.x, area.y, l.month_merged, area.width, muted);
        if p.ascii {
            small_number(p, area.x, area.y + 1, &app.number.small(ms), t);
        } else {
            big_number(p, area.x, area.y + 1, &app.number.big(ms), t);
        }
        let r = area.right();
        // Beside it where there is room, or else in words.
        let digits = count.map_or(0, |n| n.to_string().len() as u16 * BIG_DIGIT);
        let x = area.x + (width(l.month_merged) as u16).max(4 * BIG_DIGIT) + 3;
        let beside = x + (width(l.open) as u16).max(digits) + 3;
        let right = [
            width(&who) + 1 + width(&repos),
            width(&today),
            width(&state),
        ];
        let right = right.into_iter().max().unwrap_or(0) as u16;
        let today = if count.is_some() && beside + right <= r {
            p.put(x, area.y, l.open, area.width, muted);
            // At the foot of the number.
            let y = if p.ascii {
                small_number(p, x, area.y + 1, &app.open.small(ms), t);
                area.y + 1
            } else {
                big_number(p, x, area.y + 1, &app.open.big(ms), t);
                area.y + 3
            };
            let drafts = app.draft_count();
            let text = (l.draft_count)(drafts);
            if drafts > 0 && x + digits + width(&text) as u16 + 3 + right <= r {
                p.put(x + digits, y, &text, area.width, muted);
            }
            today
        } else {
            both.unwrap_or(today)
        };
        p.right(
            r,
            area.y,
            &[(&who, Style::new()), (" ", muted), (&repos, muted)],
        );
        let w = (width(&repos) as u16).min(area.width);
        app.hits
            .push((Rect::new(r - w, area.y, w, 1), Hit::Repositories));
        p.right(r, area.y + 1, &[(&today, muted)]);
        p.right(r, area.y + 2, &[(&state, t.fg(tone))]);
    } else {
        let mut x = area.x + p.put(area.x, area.y, l.month_merged, area.width, muted) + 1;
        x += small_number(p, x, area.y, &app.number.small(ms), t) + 2;
        let room = (area.right()).saturating_sub(x);
        if width(&state) < room.into() {
            p.right(area.right(), area.y, &[(&state, t.fg(tone))]);
            let left = usize::from(room) - width(&state);
            // Numbers for a part of the repositories say so where there is room.
            let full = limited.map(|s| format!("{today}{SEP}{s}"));
            let all = both
                .as_ref()
                .and_then(|b| Some(format!("{b}{SEP}{}", limited?)));
            let fits = |s: &&String| width(s) + 2 <= left;
            let texts = all.iter().chain(&full).chain(&both).chain([&today]);
            if let Some(s) = texts.into_iter().find(fits) {
                p.put(x, area.y, s, left as u16, muted);
            }
        } else {
            p.right(area.right(), area.y, &[(g.dot, t.fg(tone))]);
        }
    }

    let long = long_error(app);
    if let Some(s) = long.or(app.pulse.warning.as_ref()) {
        let tone = if long.is_some() {
            Tone::Red
        } else {
            Tone::Yellow
        };
        p.put(area.x, plan.notice, s, area.width, t.fg(tone));
    }
    if let Some(y) = plan.tabs {
        tabs(p, app, area, y, now);
    }
}

/// The names and sizes of all lanes, when only one of them is on the screen.
/// A lane that a card just moved to lights up, since the card cannot be seen.
fn tabs(p: &mut Pen, app: &mut App, area: Rect, y: u16, now: Ts) {
    let l = app.labels;
    let count = |i: usize| app.cols[i].len();
    // The fullest row that fits: air around long names, then no air, then
    // short names, and at last numbers only, beside the name in use.
    let rows = [
        (l.columns_short, " "),
        (l.columns_short, ""),
        (l.columns_tab, " "),
        (l.columns_tab, ""),
    ]
    .map(|(names, pad)| [0, 1, 2, 3].map(|i| format!("{pad}{} {}{pad}", names[i], count(i))));
    let fits = |r: &&[String; 4]| {
        r.iter().map(|s| width(s) + 1).sum::<usize>() <= usize::from(area.width) + 1
    };
    let row = rows.iter().find(fits).cloned().unwrap_or_else(|| {
        [0, 1, 2, 3].map(|i| {
            if i == app.col {
                format!(" {} {} ", l.columns_tab[i], count(i))
            } else {
                format!(" {} ", count(i))
            }
        })
    });
    let mut x = area.x;
    let mut hits = Vec::new();
    for c in Column::ALL {
        let i = c.index();
        let mut style = app.theme.fg(app.theme.lane(c));
        let news = app.cols[i]
            .iter()
            .any(|&n| app.board.prs[n].moved_at + LIT_SECS > now);
        if i == app.col {
            style = style.add_modifier(Modifier::BOLD | Modifier::REVERSED);
        } else if news {
            style = app.theme.lit().patch(style).add_modifier(Modifier::BOLD);
        }
        let used = p.put(x, y, &row[i], area.right().saturating_sub(x), style);
        hits.push((Rect::new(x, y, used, 1), Hit::Lane(i)));
        x += used + 1;
    }
    app.hits.extend(hits);
}

/// Two dots fit in one cell, which keeps them square.
fn big_number(p: &mut Pen, x: u16, y: u16, cells: &[Cell], t: Theme) {
    for c in cells {
        let (glyph, front, back) = match (c.top, c.bottom) {
            (Some(a), Some(b)) if a == b || t.depth == Depth::None => ("█", a, None),
            (Some(a), b) => ("▀", a, b),
            (None, Some(b)) => ("▄", b, None),
            (None, None) => continue,
        };
        let mut style = Style::new().fg(t.rgb(front));
        if let Some(back) = back {
            style = style.bg(t.rgb(back));
        }
        p.put(x + c.x, y + c.y, glyph, 1, style);
    }
}

/// Returns the cells used.
fn small_number(p: &mut Pen, x: u16, y: u16, number: &[(char, Rgb)], t: Theme) -> u16 {
    for (i, (digit, color)) in number.iter().enumerate() {
        let style = Style::new().fg(t.rgb(*color)).add_modifier(Modifier::BOLD);
        p.put(x + i as u16, y, &digit.to_string(), 1, style);
    }
    number.len() as u16
}

fn lanes(p: &mut Pen, app: &mut App, plan: &Plan, now: Ts, ms: u64) {
    // One spacing for all lanes, so that cards line up across them.
    let tight = match app.cfg.density {
        Density::Compact => true,
        Density::Roomy => false,
        Density::Auto => plan.lanes.iter().any(|(c, r)| {
            let need = app.cols[*c].len() * usize::from(CARD_ROWS + 1);
            need > usize::from(r.height.saturating_sub(2)) + 1
        }),
    };
    let gap = u16::from(!tight);
    let step = CARD_ROWS + gap;
    let titles: Vec<String> = plan
        .lanes
        .iter()
        .map(|&(c, r)| {
            let count = if Column::ALL[c] == Column::Merged {
                // Yesterday's leftovers are on the lane but are not "today".
                app.cols[c]
                    .iter()
                    .filter(|&&i| view::merged_today(&app.board.prs[i], now))
                    .count()
            } else {
                app.cols[c].len()
            };
            let room = usize::from(r.width.saturating_sub(4));
            [app.labels.columns, app.labels.columns_short]
                .map(|names| format!("{} {count}", names[c]))
                .into_iter()
                .reduce(|long, short| if width(&long) <= room { long } else { short })
                .unwrap_or_default()
        })
        .collect();
    // The titles start where the text of the cards does, if all of them can.
    let lead = titles
        .iter()
        .zip(&plan.lanes)
        .all(|(t, (_, r))| width(t) + 5 <= r.width.into());
    let mut places: Vec<(usize, Rect)> = Vec::new();
    for (&(c, r), title) in plan.lanes.iter().zip(&titles) {
        let tone = app.theme.lane(Column::ALL[c]);
        let style = app.theme.fg(tone);
        let total = app.cols[c].len();
        p.frame(r, title, style, c == app.col, u16::from(lead));
        app.hits.push((r, Hit::Lane(c)));
        let inner = Rect {
            x: r.x + 1,
            y: r.y + 1,
            width: r.width.saturating_sub(2),
            height: r.height.saturating_sub(2),
        };
        app.room[c] = usize::from((inner.height + gap) / step).max(1);
        if total == 0 {
            p.put(
                inner.x + 2,
                inner.y,
                app.labels.empty_column,
                inner.width.saturating_sub(3),
                app.theme.fg(Tone::Muted),
            );
            continue;
        }
        let room = app.room[c];
        let row = app.row(c);
        let top = &mut app.scroll[c];
        *top = (*top).min(total.saturating_sub(room)).min(row);
        if row >= *top + room {
            *top = row + 1 - room;
        }
        let top = *top;
        // One more than fits, cut at the frame, shows that the lane goes on.
        for (n, &i) in app.cols[c].iter().skip(top).take(room + 1).enumerate() {
            let y = inner.y + n as u16 * step;
            let height = CARD_ROWS.min(inner.bottom().saturating_sub(y));
            if height > 0 {
                places.push((i, Rect { y, height, ..inner }));
            }
        }
        let below = total.saturating_sub(top + room);
        if top + below > 0 {
            scroll_marks(p, app, r, title, tone, (top, below, room));
        }
    }

    let targets: Vec<(&str, Spot)> = places
        .iter()
        .map(|(i, r)| {
            let spot = Spot {
                x: r.x.into(),
                y: r.y.into(),
            };
            (app.board.prs[*i].id.as_str(), spot)
        })
        .collect();
    let slide = std::mem::take(&mut app.slide);
    if let Some((_, r)) = places.first() {
        app.motion.size = (r.width, CARD_ROWS);
    }
    app.motion.aim(&targets, ms, slide);

    let mut on_the_way = Vec::new();
    let mut hits = Vec::new();
    for (i, home) in &places {
        let pr = &app.board.prs[*i];
        if app.motion.waits(&pr.id) {
            continue;
        }
        let (spot, moving) = app
            .motion
            .spot(&pr.id, ms)
            .unwrap_or((Spot { x: 0, y: 0 }, false));
        let r = Rect {
            x: spot.x.max(0) as u16,
            y: spot.y.max(0) as u16,
            ..*home
        };
        hits.push((*home, Hit::Card(pr.id.clone())));
        if home.height > 1 {
            let title = Rect::new(home.x, home.y + 1, home.width, 1);
            hits.push((title, Hit::Open(pr.id.clone(), None)));
        }
        if moving {
            on_the_way.push((pr, r));
        } else {
            card(p, app, pr, r, false, tight, now);
        }
    }
    // The card that changed columns goes on top of those making room.
    on_the_way.sort_by_key(|(pr, _)| pr.moved_at);
    for (pr, r) in on_the_way {
        card(p, app, pr, r, true, tight, now);
    }
    app.hits.extend(hits);
}

/// A bar on the frame that shows where the visible part is.
fn scroll_bar(
    p: &mut Pen,
    app: &App,
    r: Rect,
    tone: Tone,
    (above, below, room): (usize, usize, usize),
) {
    let g = if p.ascii { &ASCII } else { &FINE };
    let track = usize::from(r.height.saturating_sub(2));
    if track > 1 {
        let total = above + room + below;
        let thumb = (track * room / total).clamp(2.min(track - 1), track - 1);
        let most = track - thumb;
        // The ends are kept for the ends: the bar touches them only there.
        let at = match (above, below) {
            (0, _) => 0,
            (_, 0) => most,
            _ => (most * above / (above + below))
                .clamp(1.min(most), most.saturating_sub(1).max(1.min(most))),
        };
        for y in at..at + thumb {
            p.put(
                r.right() - 1,
                r.y + 1 + y as u16,
                g.thumb,
                1,
                app.theme.thumb(tone),
            );
        }
    }
}

/// The bar, and how many cards are hidden above and below.
fn scroll_marks(
    p: &mut Pen,
    app: &App,
    r: Rect,
    title: &str,
    tone: Tone,
    (above, below, room): (usize, usize, usize),
) {
    scroll_bar(p, app, r, tone, (above, below, room));
    let style = app.theme.fg(tone);
    let l = app.labels;
    if above > 0 {
        let s = format!(" {} ", (l.more_above)(above));
        // The name of the lane comes first where both do not fit.
        if width(title) + width(&s) + 5 <= r.width.into() {
            p.right(r.right() - 1, r.y, &[(&s, style)]);
        }
    }
    if below > 0 {
        let s = format!(" {} ", (l.more_below)(below));
        if width(&s) + 4 <= r.width.into() {
            p.right(r.right() - 1, r.bottom() - 1, &[(&s, style)]);
        }
    }
}

fn card(p: &mut Pen, app: &App, pr: &Pr, r: Rect, moving: bool, tight: bool, now: Ts) {
    let r = r.intersection(p.buf.area);
    let Some(column) = pr.column else { return };
    if r.width < 4 {
        return;
    }
    let t = app.theme;
    let tone = t.fg(t.lane(column));
    let g = if p.ascii { &ASCII } else { &FINE };
    let lit = pr.moved_at + LIT_SECS > now;
    let chosen = app.col == column.index() && app.chosen[app.col].as_ref() == Some(&pr.id);
    if moving || lit {
        p.clear(r);
    }
    let base = if lit { t.lit() } else { Style::new() };
    // The bar and a blank on the left, a blank on the right.
    let text = r.width - 3;
    if lit && t.depth != Depth::None {
        for y in r.top()..r.bottom() {
            let s = " ".repeat((r.width - 1).into());
            p.put(r.x + 1, y, &s, r.width - 1, base);
        }
    }
    for y in r.top()..r.bottom() {
        let bar = if tight && y == r.y { g.bar_top } else { g.bar };
        p.put(r.x, y, bar, 1, tone);
    }
    p.put(
        r.x + 2,
        r.y,
        pr.repo_name(),
        text,
        if lit {
            base.patch(t.lit_muted())
        } else {
            t.fg(Tone::Muted)
        },
    );
    if r.height > 1 {
        let style = if chosen { t.chosen() } else { base };
        if chosen {
            // As wide as the text of the other cards.
            p.put(r.x + 2, r.y + 1, &" ".repeat(text.into()), text, style);
        }
        // The number is underlined like a link, because a click opens it.
        let number = format!("#{}", pr.number);
        let link = if app.cfg.mouse {
            style.add_modifier(Modifier::UNDERLINED)
        } else {
            style
        };
        let used = p.put(r.x + 2, r.y + 1, &number, text, link);
        let room = text.saturating_sub(used + 1);
        let title = if width(&pr.title) > room.into() {
            without_prefix(&pr.title)
        } else {
            &pr.title
        };
        p.put(
            r.x + 2 + used,
            r.y + 1,
            &format!(" {title}"),
            room + 1,
            style,
        );
    }
    if r.height > 2 {
        let line = card_line(pr, &app.local, now, app.labels);
        let (what, wait) = line.fitted(text.into());
        let (y, style) = (r.y + 2, base.patch(tone));
        let end = wait.map_or(0, |w| width(w) as u16 + 1);
        p.put(r.x + 2, y, &what, text.saturating_sub(end), style);
        if let Some(w) = wait {
            p.right(r.x + 2 + text, y, &[(w, style)]);
        }
    }
}

fn footer(p: &mut Pen, app: &App, area: Rect, now: Ts) {
    let y = area.bottom() - 1;
    let l = app.labels;
    let key = app.theme.fg(Tone::Green);
    let muted = app.theme.fg(Tone::Muted);
    let mut with_more;
    let keys = match &app.mode {
        Mode::Hold { text, .. } => {
            let mut x = area.x + p.put(area.x, y, l.hold_prompt, area.width, key) + 2;
            x += p.put(x, y, text, area.right().saturating_sub(x), Style::new()) + 3;
            let room = area.right().saturating_sub(x);
            p.keys(x, y, room, l.hold_footer, key);
            return;
        }
        Mode::Detail { id, .. } => {
            with_more = l.detail_footer.to_vec();
            if !app.anchors.is_empty() {
                with_more.push(l.detail_next);
            }
            let pr = app.find(id);
            if let Some(pr) = pr.filter(|p| !later::all(p).is_empty()) {
                let open = view::open_followups(pr, &app.local) > 0;
                with_more.push(if open { l.detail_done } else { l.detail_undo });
            }
            &with_more
        }
        Mode::Followups { .. } => l.followups_footer,
        Mode::Repos { .. } => l.repos_footer,
        Mode::Conflicts { .. } => l.conflicts_footer,
        Mode::Help => &[],
        Mode::Board => l.footer,
    };
    if let Some((m, _)) = app.message.as_ref().filter(|(_, end)| *end > now) {
        p.put(area.x, y, m, area.width, app.theme.fg(Tone::Yellow));
        return;
    }
    let quit = format!("{} {}", l.footer_quit.0, l.footer_quit.1);
    let quits = app.mode == Mode::Board;
    let reserve = if quits { width(&quit) as u16 + 2 } else { 0 };
    let room = area.width.saturating_sub(reserve);
    let at = p.keys(area.x, y, room, keys, key);
    if quits {
        p.put(at + 2, y, &quit, reserve, muted);
    }
}

type Styled = Vec<(String, Style)>;
/// A line, and the address it opens.
type Linked = (Styled, Option<String>);

/// Help, one pull request, or the list of repositories, in place of the lanes.
fn sheet(p: &mut Pen, app: &mut App, r: Rect, now: Ts) {
    let (l, t) = (app.labels, app.theme);
    // The board behind it does not react to clicks.
    app.hits.clear();
    let plain = Style::new();
    let muted = t.fg(Tone::Muted);
    let inner = r.width.saturating_sub(4);
    let mut lines: Vec<Styled> = Vec::new();
    let mut links: Vec<Option<String>> = Vec::new();
    let mut of = String::new();
    let mut top = 0;
    let mut anchors = Vec::new();
    let mut chosen = None;
    let mut lane = "";
    let (title, tone) = match &app.mode {
        Mode::Help => {
            let w = l.help.iter().map(|(k, _)| width(k)).max().unwrap_or(0);
            for (k, what) in l.help {
                let pad = " ".repeat(w - width(k) + 2);
                lines.push(vec![
                    ((*k).to_owned(), t.fg(Tone::Green)),
                    (pad, plain),
                    ((*what).to_owned(), plain),
                ]);
            }
            (l.help_title.to_owned(), Tone::Green)
        }
        Mode::Followups { at, .. } => {
            let w = usize::from(inner).min(READING_WIDTH);
            let (all, starts) = all_followups(app, w, p.ascii, now);
            (lines, links) = all.into_iter().unzip();
            if let Some(&from) = starts.get(*at) {
                for (_, style) in lines[from].iter_mut().skip(1) {
                    *style = style.patch(t.chosen());
                }
                // To its end, but never past its beginning.
                let to = starts.get(at + 1).map_or(lines.len(), |next| next - 1);
                let rows = usize::from(r.height.saturating_sub(2));
                top = to.saturating_sub(rows).min(from);
            }
            if lines.is_empty() {
                lines.push(vec![(l.followups_empty.to_owned(), muted)]);
            }
            (l.detail_followups.to_owned(), Tone::Green)
        }
        Mode::Conflicts { top: scroll } => {
            let w = usize::from(inner);
            let say = |tone, s: &str| -> Vec<Styled> {
                let style = match tone {
                    Said::Plain => plain,
                    Said::Bad => t.fg(Tone::Red),
                    Said::Good => t.fg(Tone::Green),
                    Said::Quiet => muted,
                };
                let room = w.saturating_sub(4);
                let indent = &s[..s.len() - s.trim_start().len()];
                let all = wrap(s.trim_start(), room.max(1)).into_iter();
                let all = all.map(|s| vec![(format!("{indent}{s}"), style)]);
                all.collect()
            };
            lines = match &app.conflicts {
                None => say(Said::Quiet, l.conflicts_checking),
                Some(Err(e)) => say(Said::Bad, &conflict_report::problem(e, l)),
                Some(Ok(r)) => {
                    let all = conflict_report::lines(r, l, now, p.ascii).into_iter();
                    all.flat_map(|(tone, s)| match s.as_str() {
                        "" => vec![vec![]],
                        s => say(tone, s),
                    })
                    .collect()
                }
            };
            let page = usize::from(r.height.saturating_sub(2));
            top = (*scroll).min(lines.len().saturating_sub(page));
            (l.conflicts_title.to_owned(), Tone::Red)
        }
        Mode::Repos { list, at } => {
            let g = if p.ascii { &ASCII } else { &FINE };
            for (i, repo) in list.iter().enumerate() {
                let out = app.cfg.excludes(repo);
                let mark = format!("[{}] ", if out { g.on } else { g.off });
                let style = if i == *at { t.chosen() } else { plain };
                lines.push(vec![(mark, t.fg(Tone::Red)), (repo.clone(), style)]);
            }
            if list.is_empty() {
                lines.push(vec![(l.repos_empty.to_owned(), muted)]);
            }
            top = (at + 1).saturating_sub(usize::from(r.height.saturating_sub(2)));
            (l.repos_title.to_owned(), Tone::Red)
        }
        Mode::Detail {
            id,
            top: scroll,
            at: gone_to,
        } => {
            let Some(pr) = app.find(id) else { return };
            let w = usize::from(inner).min(READING_WIDTH);
            let (all, at) = detail(app, pr, w, now);
            (lines, links) = all.into_iter().unzip();
            // The one gone to may be further down since the last frame.
            let same = |a: &Anchor| {
                let was = gone_to.and_then(|i| app.anchors.get(i));
                was.is_some_and(|w| (&w.url, &w.followup) == (&links[a.line], &a.followup))
            };
            chosen = gone_to.map(|i| i.min(at.len().saturating_sub(1)));
            chosen = chosen.filter(|_| !at.is_empty());
            if let Some(i) = chosen.filter(|i| !same(&at[*i])) {
                chosen = at.iter().position(same).or(Some(i));
            }
            if let Some(i) = chosen {
                for (_, style) in &mut lines[at[i].line] {
                    *style = style.patch(t.chosen());
                }
            }
            anchors = at;
            for a in &mut anchors {
                a.url.clone_from(&links[a.line]);
            }
            of.clone_from(id);
            let page = usize::from(r.height.saturating_sub(2));
            top = (*scroll).min(lines.len().saturating_sub(page));
            let tone = pr.column.map_or(Tone::Muted, |c| t.lane(c));
            lane = match pr.column {
                // Not always today.
                Some(Column::Merged) => l.merged,
                Some(c) => l.columns[c.index()],
                None => "",
            };
            // The number matters more than the owner.
            let mut title = format!("{} #{}", pr.repo, pr.number);
            if width(&title) + 4 > r.width.into() {
                title = format!("{} #{}", pr.repo_name(), pr.number);
            }
            (title, tone)
        }
        _ => return,
    };
    p.frame(r, &title, t.fg(tone), true, 0);
    // In words too, because the color alone does not reach everyone.
    if !lane.is_empty() && width(&title) + width(lane) + 9 <= r.width.into() {
        let name = format!(" {lane} ");
        p.right(r.right() - 2, r.y, &[(&name, t.fg(tone))]);
    }
    let rows: usize = r.height.saturating_sub(2).into();
    let mut hits = Vec::new();
    for (n, line) in lines.iter().skip(top).take(rows).enumerate() {
        if let Some(Some(url)) = links.get(top + n) {
            let row = Rect::new(r.x + 1, r.y + 1 + n as u16, r.width.saturating_sub(2), 1);
            hits.push((row, Hit::Open(of.clone(), Some(url.clone()))));
        }
        let mut x = r.x + 2;
        let right = r.right().saturating_sub(2);
        for (s, style) in line {
            x += p.put(x, r.y + 1 + n as u16, s, right.saturating_sub(x), *style);
        }
    }
    let below = lines.len().saturating_sub(top + rows);
    if top + below > 0 {
        if of.is_empty() {
            scroll_marks(p, app, r, &title, tone, (top, below, rows));
        } else {
            // Its lines are not worth counting, but its comments are.
            scroll_bar(p, app, r, tone, (top, below, rows));
            let all = anchors.len();
            let at = match (chosen, below) {
                (Some(i), _) => i + 1,
                (_, 0) => all,
                _ => anchors.iter().take_while(|a| a.line <= top).count().max(1),
            };
            let s = format!(" {at}/{all} ");
            if all > 1 && width(&s) + 4 <= r.width.into() {
                p.right(r.right() - 1, r.bottom() - 1, &[(&s, t.fg(tone))]);
            }
        }
    }
    // Keys pressed at the end must not have to be taken back.
    match &mut app.mode {
        Mode::Detail { top: to, at, .. } => {
            *to = top;
            *at = chosen;
        }
        Mode::Conflicts { top: to } => *to = top,
        _ => {}
    }
    app.anchors = anchors;
    app.page = rows;
    app.hits.extend(hits);
}

/// The last lines of the code that a comment is about, moved to the left
/// together. The sign of a changed line stays in front.
fn code(diff: &str) -> Vec<String> {
    let lines: Vec<String> = diff
        .lines()
        .filter(|s| !s.starts_with("@@") && !s.trim().is_empty())
        .map(|s| s.replace('\t', "    "))
        .collect();
    let last = &lines[lines.len().saturating_sub(CODE_LINES)..];
    let split = |s: &str| {
        let sign = s.chars().next().filter(|c| "+- ".contains(*c));
        let rest = if sign.is_some() { &s[1..] } else { s };
        (sign.unwrap_or(' '), rest.to_owned())
    };
    let blanks = |s: &str| s.len() - s.trim_start_matches(' ').len();
    let cut = last.iter().map(|s| blanks(&split(s).1)).min().unwrap_or(0);
    last.iter()
        .map(|s| {
            let (sign, rest) = split(s);
            format!("{sign} {}", &rest[cut..])
        })
        .collect()
}

/// How long ago, in as many words as fit.
fn ago(app: &App, at: Ts, w: usize, now: Ts) -> String {
    let l = app.labels;
    match now - at {
        age if age < text::MINUTE => l.now.to_owned(),
        age if w < TWO_ACROSS.into() => text::span(age, l),
        age => (l.ago)(&text::span(age, l)),
    }
}

/// The follow-ups of all pull requests, and the line where each begins.
fn all_followups(app: &App, w: usize, ascii: bool, now: Ts) -> (Vec<Linked>, Vec<usize>) {
    let (l, t) = (app.labels, app.theme);
    let g = if ascii { &ASCII } else { &FINE };
    let muted = t.fg(Tone::Muted);
    let mut out: Vec<Linked> = Vec::new();
    let mut starts = Vec::new();
    for e in app.followups() {
        if !out.is_empty() {
            out.push((vec![], None));
        }
        starts.push(out.len());
        let url = Some(e.what.url.clone());
        let (mark, style) = match e.standing {
            Standing::Open => (g.off, Style::new()),
            Standing::HasPr => (g.half, Style::new()),
            Standing::Done => (g.on, muted),
        };
        let name = e.pr.label();
        let state = followups::state(&e, l);
        let age = ago(app, e.what.at, w, now);
        let mark = format!("[{mark}] ");
        let room = w.saturating_sub(width(&mark));
        // The name matters most, then where it stands.
        let head = [
            format!("{name}{SEP}{state}{SEP}{age}"),
            format!("{name}{SEP}{state}"),
            name,
        ];
        let head = head.iter().find(|s| width(s) <= room).unwrap_or(&head[2]);
        let bold = style.add_modifier(Modifier::BOLD);
        out.push((
            vec![(mark, t.fg(Tone::Green)), (fit(head, room, ascii), bold)],
            url.clone(),
        ));
        let pad = "    ";
        let mut say = |s: &str, style: Style| {
            for part in wrap(s, w.saturating_sub(pad.len())) {
                out.push((vec![(format!("{pad}{part}"), style)], url.clone()));
            }
        };
        if let (Some(path), true) = (&e.what.path, w >= TWO_ACROSS.into()) {
            let line = e.what.line.map(|n| format!(":{n}")).unwrap_or_default();
            say(&format!("{path}{line}"), muted);
        }
        if let Some(about) = &e.what.about {
            say(about, muted);
        }
        say(
            &format!("{}: {}", followups::who(e.what, l), e.what.excerpt),
            style,
        );
        if let Some(maybe) = followups::maybe_line(&e, l) {
            say(&maybe, muted);
        }
    }
    (out, starts)
}

/// The lines, and where each failed check and comment begins.
fn detail(app: &App, pr: &Pr, w: usize, now: Ts) -> (Vec<Linked>, Vec<Anchor>) {
    let (l, t) = (app.labels, app.theme);
    let plain = Style::new();
    let muted = t.fg(Tone::Muted);
    let link = if app.cfg.mouse {
        muted.add_modifier(Modifier::UNDERLINED)
    } else {
        muted
    };
    let mut out: Vec<Linked> = Vec::new();
    for s in wrap(&pr.title, w) {
        out.push((vec![(s, plain.add_modifier(Modifier::BOLD))], None));
    }
    out.push((vec![], None));
    let reviewed = pr.detail.as_ref().is_some_and(|d| {
        !(d.blockers.is_empty() && d.approvals.is_empty() && d.pending.is_empty())
    });
    let names = [
        (l.detail_state, true),
        (l.detail_reviewers, reviewed),
        (l.detail_checks, !pr.failed_checks.is_empty()),
        (l.detail_branch, true),
    ];
    let shown = names.iter().filter(|(_, shown)| *shown);
    let indent = shown
        .map(|(n, _)| width(n) + 2)
        .max()
        .unwrap_or(0)
        .min(w / 2);
    let ago = |at: Ts| ago(app, at, w, now);
    let here = |line: usize| Anchor {
        line,
        ..Anchor::default()
    };
    let field = |out: &mut Vec<Linked>, name: &str, value: String, style: Style| {
        for (n, s) in wrap(&value, w.saturating_sub(indent))
            .into_iter()
            .enumerate()
        {
            let head = if n == 0 { name } else { "" };
            let head = fit(head, indent - 1, t.ascii);
            let pad = " ".repeat(indent - width(&head));
            out.push((vec![(head + &pad, muted), (s, style)], None));
        }
    };
    let tone = pr.column.map_or(Tone::Muted, |c| t.lane(c));
    let line = card_line(pr, &app.local, now, l).joined();
    field(&mut out, l.detail_state, line, t.fg(tone));
    let blank = Detail::default();
    let d = pr.detail.as_ref().unwrap_or(&blank);
    let mut name = l.detail_reviewers;
    for (who, state) in [
        (&d.blockers, l.review_changes),
        (&d.approvals, l.review_approved),
        (&d.pending, l.review_pending),
    ] {
        for w in who {
            let one = people(std::slice::from_ref(w), l);
            let age =
                w.at.map(|at| format!("{SEP}{}", ago(at)))
                    .unwrap_or_default();
            field(&mut out, name, format!("{one}  {state}{age}"), plain);
            name = "";
        }
    }
    let mut name = l.detail_checks;
    let mut anchors = Vec::new();
    for c in &pr.failed_checks {
        let first = out.len();
        let mut style = t.fg(Tone::Red);
        if app.cfg.mouse {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        field(&mut out, name, c.name.clone(), style);
        // Checks of other services have addresses anywhere, and those are not
        // opened. GitHub has a page that leads there.
        let url = c.url.clone().filter(|u| can_open(u, &app.board.host));
        let url = url.unwrap_or_else(|| format!("{}/checks", pr.url));
        for line in &mut out[first..] {
            line.1 = Some(url.clone());
        }
        anchors.push(here(first));
        name = "";
    }
    let arrow = if t.ascii { "->" } else { "→" };
    let branch = format!("{} {arrow} {}", pr.branch, pr.base);
    field(&mut out, l.detail_branch, branch, plain);
    // Not in a color, because each color stands for a lane.
    let section = |out: &mut Vec<Linked>, title: &str| {
        out.push((vec![], None));
        out.push((
            vec![(title.to_owned(), plain.add_modifier(Modifier::BOLD))],
            None,
        ));
    };
    let whole = app.talk.as_ref().filter(|(id, _)| *id == pr.id);
    let whole = whole.and_then(|(_, t)| t.as_ref());
    let (open, rest) = whole.map(|t| t.split()).unwrap_or_default();
    // A thread as it went, one below the other. The place and what became of
    // it stand behind the first name.
    let item = |out: &mut Vec<Linked>, i: &Item| {
        let short = w.saturating_sub(2);
        for (n, s) in i.said.iter().enumerate() {
            let mut head = s.author.clone();
            if s.bot {
                head = format!("{head} ({})", l.bot);
            }
            if n == 0 {
                head += &match (&i.path, i.line) {
                    (Some(p), Some(line)) => format!("  {p}:{line}"),
                    (Some(p), None) => format!("  {p}"),
                    _ => String::new(),
                };
            }
            let mut when = ago(s.at);
            if n == 0 && (i.state != State::Waiting || i.verdict.is_some()) {
                when = format!("{when}{SEP}{}", talk::tag(i, l));
            }
            let url = Some(s.url.clone());
            // Where both do not fit, neither is torn apart.
            if width(&head) + width(&when) + width(SEP) <= w {
                out.push((vec![(head + SEP + &when, link)], url.clone()));
            } else {
                for h in wrap(&head, w) {
                    out.push((vec![(h, link)], url.clone()));
                }
                out.push((vec![(when, link)], url.clone()));
            }
            if n == 0 && i.state == State::Waiting {
                for line in code(i.diff.as_deref().unwrap_or_default()) {
                    let bar = if t.ascii { "|" } else { "│" };
                    let line = fit(&line, short.saturating_sub(2), t.ascii);
                    out.push((vec![(format!("  {bar} {line}"), muted)], url.clone()));
                }
            }
            if n == 0 && i.left_out > 0 {
                let more = format!("  {}", (l.on_github)(i.left_out));
                out.push((vec![(more, muted)], url.clone()));
            }
            for line in s.text.text.lines() {
                for part in wrap(&line.replace('\t', "    "), short) {
                    out.push((vec![(format!("  {part}"), plain)], url.clone()));
                }
            }
            if s.text.cut > 0 {
                let more = format!("  {}", (l.text_cut)(s.text.cut));
                out.push((vec![(more, muted)], url.clone()));
            }
        }
    };
    if !open.is_empty() {
        section(&mut out, l.detail_threads);
    }
    for (n, i) in open.iter().enumerate() {
        if n > 0 {
            out.push((vec![], None));
        }
        anchors.push(here(out.len()));
        item(&mut out, i);
    }
    // Without the conversation, what the board knows.
    let notes = d.threads.iter().chain(&d.comments);
    let notes: Vec<&Note> = notes.filter(|_| whole.is_none()).collect();
    if !notes.is_empty() {
        section(&mut out, l.detail_threads);
    }
    for (i, n) in notes.into_iter().enumerate() {
        if i > 0 {
            out.push((vec![], None));
        }
        anchors.push(here(out.len()));
        let mut head = n.author.clone();
        if n.bot {
            head = format!("{head} ({})", l.bot);
        }
        if let Some(path) = &n.path {
            head = match n.line {
                Some(line) => format!("{head}  {path}:{line}"),
                None => format!("{head}  {path}"),
            };
        }
        let head = format!("{head}{SEP}{}", ago(n.at));
        out.push((vec![(head, link)], Some(n.url.clone())));
        for s in wrap(&n.excerpt, w.saturating_sub(2)) {
            out.push((vec![(format!("  {s}"), plain)], Some(n.url.clone())));
        }
    }
    if !d.followups.is_empty() {
        let mut title = (l.followups)(d.followups.len());
        if view::open_followups(pr, &app.local) == 0 {
            title = format!("{title}{SEP}{}", l.done);
        }
        section(&mut out, &title);
        for (i, e) in later::of(pr, &app.local).iter().enumerate() {
            if i > 0 {
                out.push((vec![], None));
            }
            let f = e.what;
            anchors.push(Anchor {
                followup: Some(f.id.clone()),
                ..here(out.len())
            });
            let head = format!("{}{SEP}{}", followups::who(f, l), followups::state(e, l));
            for s in wrap(&head, w) {
                out.push((vec![(s, link)], Some(f.url.clone())));
            }
            let about = f.about.iter().map(|s| (s.clone(), muted));
            let maybe = followups::maybe_line(e, l).map(|s| (s, muted));
            let said = std::iter::once((f.excerpt.clone(), plain));
            for (s, style) in about.chain(said).chain(maybe) {
                for s in wrap(&s, w.saturating_sub(2)) {
                    out.push((vec![(format!("  {s}"), style)], Some(f.url.clone())));
                }
            }
        }
    }
    if !rest.is_empty() {
        section(&mut out, &format!("{} {}", l.detail_history, rest.len()));
    }
    for (n, i) in rest.iter().enumerate() {
        if n > 0 {
            out.push((vec![], None));
        }
        anchors.push(here(out.len()));
        item(&mut out, i);
    }
    out.push((vec![], None));
    if let Some(n) = whole.map(|t| t.left_out).filter(|n| *n > 0) {
        out.push((vec![((l.on_github)(n), muted)], Some(pr.url.clone())));
    }
    out.push((vec![(pr.url.clone(), link)], Some(pr.url.clone())));
    (out, anchors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conflicts::Problem;
    use crate::model::{Board, Pulse};
    use crate::ui::app::Action;
    use crate::ui::app::tests::app;
    use crate::ui::motion::LENGTH_MS;
    use crate::{demo, ui_labels};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{
        KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    use std::sync::Arc;

    /// The screen as text, one string per row. Wide characters take two cells,
    /// and the second one is skipped.
    fn shot(app: &mut App, w: u16, h: u16, now: Ts, ms: u64) -> Vec<String> {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw(f, app, now, ms)).unwrap();
        let b = term.backend().buffer();
        (0..h)
            .map(|y| {
                let mut s = String::new();
                let mut x = 0;
                while x < w {
                    let c = b[(x, y)].symbol();
                    s.push_str(c);
                    x += (width(c) as u16).max(1);
                }
                s
            })
            .collect()
    }

    #[test]
    fn four_lanes_with_the_big_number() {
        let now = text::now();
        let s = shot(&mut app(now), 120, 30, now, 0);
        let all = s.join("\n");
        for want in [
            "今月のマージ数",
            "@you 全リポジトリ",
            "本日のマージ 2 件",
            "● 最新の状態",
            "┍━ 要対応 3 ",
            "┌─ レビュー待ち 2 ",
            "┌─ マージ可能 2 ",
            "┌─ 本日マージ済み 2 ",
            "#142 検索の絞り込み",
            "指摘 2件",
            "5時間",
            "CI失敗: unit-test",
            "2時間",
            "mikaさん",
            "1日",
            "承認済み・CI成功",
            "3時間",
            "後続対応 1件",
            "jk 選択  hl レーン",
            "q 終了",
        ] {
            assert!(all.contains(want), "{want}\n{all}");
        }
        assert!(s[1].starts_with("█ █ █▀█"), "{}", s[1]);
        assert!(s.iter().all(|r| width(r) == 120));
    }

    /// Every size, language and glyph set draws without a panic or overflow.
    #[test]
    fn any_size_is_safe() {
        let now = text::now();
        for lang in ui_labels::codes() {
            for ascii in [false, true] {
                for (w, h) in (1..=130)
                    .step_by(7)
                    .flat_map(|w| [1, 5, 9, 14, 24, 40].map(|h| (w, h)))
                {
                    let mut a = app(now);
                    a.labels = ui_labels::choose(Some(lang));
                    a.theme.ascii = ascii;
                    for key in [' ', '?', 'x', 'e', 'x', '\u{1b}', 'f', 'd'] {
                        a.key(KeyEvent::from(KeyCode::Char(key)), now);
                        let s = shot(&mut a, w, h, now, 0);
                        assert!(
                            s.iter().all(|r| width(r) == usize::from(w)),
                            "{w}x{h} {key}"
                        );
                    }
                    a.mode = Mode::Detail {
                        id: a.board.prs[0].id.clone(),
                        top: 999,
                        at: None,
                    };
                    shot(&mut a, w, h, now, 0);
                    a.mode = Mode::Hold {
                        id: String::new(),
                        text: "理由".repeat(30),
                    };
                    shot(&mut a, w, h, now, 0);
                    for found in [
                        None,
                        Some(Err(Problem::NoGit)),
                        Some(Ok(demo::conflicts(now))),
                    ] {
                        a.mode = Mode::Conflicts {
                            top: usize::MAX / 2,
                        };
                        a.conflicts = found;
                        shot(&mut a, w, h, now, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn ascii_mode_draws_only_ascii_shapes() {
        let now = text::now();
        let mut a = app(now);
        a.labels = ui_labels::choose(Some("en"));
        a.theme.ascii = true;
        let s = shot(&mut a, 120, 30, now, 0).join("");
        let odd: Vec<char> = s
            .chars()
            .filter(|c| {
                !c.is_ascii()
                    && !('\u{3000}'..='\u{9fff}').contains(c)
                    && !('\u{ff00}'..).contains(c)
            })
            .collect();
        assert!(odd.is_empty(), "{odd:?}");
    }

    #[test]
    fn the_layout_follows_the_window() {
        let lanes = |w, h| plan(Rect::new(0, 0, w, h), 0, false).lanes.len();
        for (w, h, want) in [
            (130, 40, 4),
            (100, 60, 4),
            (82, 26, 4),
            (80, 24, 4),
            (79, 9, 4),
            (82, 40, 4),
            (60, 34, 4),
            (78, 24, 1),
            (60, 24, 1),
            (43, 60, 1),
            (24, 9, 1),
        ] {
            assert_eq!(lanes(w, h), want, "{w}x{h}");
        }
        // One cell before and after each turn.
        for (w, h, want) in [
            (43, 40, 1),
            (44, 40, 4),
            (60, 29, 1),
            (60, 30, 4),
            (78, 24, 1),
            (79, 24, 4),
        ] {
            assert_eq!(lanes(w, h), want, "{w}x{h}");
        }
        let rows = |w, h| {
            let mut y: Vec<u16> = plan(Rect::new(0, 0, w, h), 0, false)
                .lanes
                .iter()
                .map(|(_, r)| r.y)
                .collect();
            y.dedup();
            y.len()
        };
        assert_eq!(
            [rows(80, 24), rows(82, 40), rows(60, 34), rows(120, 60)],
            [1, 2, 2, 1]
        );
        assert_eq!(
            [rows(99, 35), rows(99, 36), rows(100, 36), rows(79, 36)],
            [1, 2, 1, 2]
        );
        let big = |w, h| plan(Rect::new(0, 0, w, h), 0, false).big;
        assert_eq!(
            [big(43, 22), big(44, 22), big(44, 21)],
            [false, true, false]
        );
    }

    /// Representative windows, in every language: every lane can be told
    /// apart, and the reason on a card is never cut.
    #[test]
    fn names_and_reasons_stay_whole() {
        let now = text::now();
        for lang in ui_labels::codes() {
            for (w, h) in [
                (130, 40),
                (100, 30),
                (82, 26),
                (80, 24),
                (79, 30),
                (82, 40),
                (60, 34),
                (44, 30),
                (40, 20),
                (24, 9),
            ] {
                let mut a = app(now);
                a.labels = ui_labels::choose(Some(lang));
                for c in 0..4 {
                    a.col = c;
                    let s = shot(&mut a, w, h, now, 0).join("\n");
                    let shown = |i: usize| {
                        let l = a.labels;
                        [l.columns[i], l.columns_short[i], l.columns_tab[i]]
                            .iter()
                            .any(|n| s.contains(n))
                    };
                    assert!(shown(c), "{lang} {w}x{h} {c}\n{s}");
                    if w >= 40 {
                        assert!((0..4).all(shown), "{lang} {w}x{h}\n{s}");
                    }
                    assert!(w < 79 || !s.contains("… ·"), "{lang} {w}x{h}\n{s}");
                }
            }
        }
    }

    #[test]
    fn conflicts_are_shown_as_soon_as_git_is_done() {
        let now = text::now();
        for lang in ui_labels::codes() {
            let mut a = app(now);
            a.labels = ui_labels::choose(Some(lang));
            let l = a.labels;
            let b = KeyEvent::from(KeyCode::Char('b'));
            assert_eq!(a.key(b, now), Some(Action::FindConflicts));
            let s = shot(&mut a, 100, 30, now, 0).join("\n");
            assert!(
                s.contains(l.conflicts_title) && s.contains(l.conflicts_checking),
                "{s}"
            );
            for (key, what) in l.conflicts_footer {
                assert!(s.contains(&format!("{key} {what}")), "{lang} {key}\n{s}");
            }
            a.set_conflicts(Ok(demo::conflicts(now)));
            let s = shot(&mut a, 100, 30, now, 0).join("\n");
            for want in [
                "search-filter #142 × faster-list",
                "  src/list/old.ts     modify/delete",
                l.left_merged,
                "color-settings",
            ] {
                assert!(s.contains(want), "{lang} {want}\n{s}");
            }
            assert!(!s.contains(l.conflicts_checking), "{s}");
            a.set_conflicts(Err(Problem::NotARepository));
            let s = shot(&mut a, 100, 30, now, 0).join("\n");
            assert!(s.contains(l.conflicts_no_repository), "{lang}\n{s}");
        }
    }

    /// Everything can be reached in a small window, and nothing beyond the end.
    #[test]
    fn conflicts_scroll_to_the_last_line_and_no_further() {
        let now = text::now();
        let mut a = app(now);
        a.labels = ui_labels::choose(Some("en"));
        let mut r = demo::conflicts(now);
        let one = r.conflicts[0].files[0].clone();
        r.conflicts[0].files = (0..40)
            .map(|n| crate::conflicts::File {
                path: format!("file-{n:02}"),
                ..one.clone()
            })
            .collect();
        a.set_conflicts(Ok(r));
        a.mode = Mode::Conflicts { top: 0 };
        let press = |a: &mut App, code| {
            assert_eq!(a.key(KeyEvent::from(code), now), None);
            let s = shot(a, 60, 14, now, 0).join("\n");
            let Mode::Conflicts { top } = a.mode else {
                panic!("closed")
            };
            (top, s)
        };
        let (_, s) = press(&mut a, KeyCode::Home);
        assert!(
            s.contains("file-00") && !s.contains("color-settings"),
            "{s}"
        );
        let (end, s) = press(&mut a, KeyCode::Char('G'));
        assert!(
            s.contains("color-settings") && !s.contains("file-00"),
            "{s}"
        );
        assert_eq!(press(&mut a, KeyCode::Char('j')).0, end);
        let wheel = |kind| MouseEvent {
            kind,
            column: 5,
            row: 5,
            modifiers: KeyModifiers::NONE,
        };
        assert_eq!(a.mouse(wheel(MouseEventKind::ScrollUp), 1_000), None);
        assert_eq!(a.mode, Mode::Conflicts { top: end - 1 });
        assert_eq!(a.mouse(wheel(MouseEventKind::ScrollDown), 2_000), None);
        assert_eq!(a.mode, Mode::Conflicts { top: end });
        assert_eq!(press(&mut a, KeyCode::PageDown).0, end);
        assert_eq!(press(&mut a, KeyCode::Char('k')).0, end - 1);
        let mut seen = String::new();
        press(&mut a, KeyCode::Char('g'));
        for _ in 0..20 {
            seen += &press(&mut a, KeyCode::Char(' ')).1;
        }
        press(&mut a, KeyCode::Char('g'));
        seen += &shot(&mut a, 60, 14, now, 0).join("\n");
        for n in 0..40 {
            assert!(seen.contains(&format!("file-{n:02}")), "{n}");
        }
        assert_eq!(press(&mut a, KeyCode::Char('g')).0, 0);
        assert_eq!(press(&mut a, KeyCode::PageUp).0, 0);
        assert_eq!(press(&mut a, KeyCode::Up).0, 0);
    }

    #[test]
    fn every_key_of_the_board_fits_80_columns() {
        let now = text::now();
        for lang in ui_labels::codes() {
            let mut a = app(now);
            a.labels = ui_labels::choose(Some(lang));
            let s = shot(&mut a, 80, 24, now, 0).join("\n");
            for (key, what) in a.labels.footer.iter().chain([&a.labels.footer_quit]) {
                assert!(s.contains(&format!("{key} {what}")), "{lang} {key}\n{s}");
            }
        }
    }

    /// The narrowest lane of a full board leaves 14 cells for a line. The
    /// reason and the wait both fit there, whatever they are.
    #[test]
    fn every_reason_fits_the_narrowest_lane() {
        use crate::classify::Reason::*;
        let now = text::now();
        let base = app(now).board.prs[0].clone();
        for lang in ui_labels::codes() {
            let l = ui_labels::choose(Some(lang));
            for reason in [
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
                InMergeQueue,
                Approved,
                NoReviewNeeded,
            ] {
                for wait in [0, 59 * 60, 23 * 3_600, 260 * 86_400] {
                    let mut pr = base.clone();
                    pr.reason = Some(reason);
                    pr.since = now - wait;
                    let line = crate::digest::why(&pr, now, l);
                    let (s, shown) = line.fitted(14);
                    let full = line.joined();
                    assert!(shown.is_some(), "{lang} {reason:?} {s} {full}");
                    let used = width(&s) + 1 + width(shown.unwrap());
                    assert!(used <= 14, "{lang} {reason:?} {s} {full}");
                }
            }
            // The ones that the cards above cannot show.
            let s = &l.short;
            let ages = [
                l.now.to_owned(),
                (l.minutes)(59),
                (l.hours)(23),
                (l.days)(260),
            ];
            let room = 14 - 1 - ages.iter().map(|a| width(a)).max().unwrap();
            for name in [
                (s.parent_first)(142),
                (s.comments)(12),
                s.details_missing.to_owned(),
                s.ci_running.to_owned(),
                s.no_review_no_ci.to_owned(),
            ] {
                assert!(width(&name) <= room.min(9), "{lang} {name}");
            }
            // Beside the time or the day of a merge.
            for name in [s.merged.to_owned(), (s.followups)(9), s.has_pr.to_owned()] {
                assert!(width(&name) + 1 + 5 <= 14, "{lang} {name}");
            }
        }
    }

    /// Nothing sticks out: text starts and ends on the same cell in every row
    /// of every lane, with a blank before the frame, whether a lane scrolls or
    /// not and wherever it is scrolled to.
    #[test]
    fn edges_are_straight() {
        let now = text::now();
        for lang in ui_labels::codes() {
            for (w, h) in [
                (130, 40),
                (84, 26),
                (80, 24),
                (79, 24),
                (60, 34),
                (40, 16),
                (24, 9),
            ] {
                for down in [0, 5, 42] {
                    let mut a = long_lane(now);
                    a.labels = ui_labels::choose(Some(lang));
                    for _ in 0..down {
                        a.key(KeyEvent::from(KeyCode::Char('j')), now);
                    }
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| draw(f, &mut a, now, 0)).unwrap();
                    let b = term.backend().buffer();
                    let at = |x: u16, y: u16| b[(x, y)].symbol();
                    let lanes = plan(Rect::new(0, 0, w, h), a.col, false).lanes;
                    for &(c, r) in &lanes {
                        let (left, right) = (r.x, r.right() - 1);
                        for y in r.y + 1..r.bottom() - 1 {
                            let at = |x| at(x, y);
                            let what = format!("{lang} {w}x{h} lane {c} row {y}");
                            assert_eq!(at(left), "│", "{what}");
                            assert!(["│", "┃"].contains(&at(right)), "{what}");
                            assert_eq!(at(right - 1), " ", "{what}");
                            // The cell before may be the second half of a wide
                            // character, but never the start of one.
                            assert!(width(at(right - 2)) <= 1, "{what}");
                            assert_eq!(at(left + 2), " ", "{what}");
                        }
                        for (place, hit) in &a.hits {
                            let Hit::Card(_) = hit else { continue };
                            if place.x != left + 1
                                || place.y < r.y
                                || place.bottom() > r.bottom()
                                || place.height < 3
                            {
                                continue;
                            }
                            for y in place.y..place.bottom() {
                                assert_ne!(at(left + 3, y), " ", "{lang} {w}x{h} {c} {y}");
                            }
                            // Ages end with a digit, a letter or a wide sign.
                            let y = place.y + 2;
                            let end = at(right - 2, y) != " " || width(at(right - 3, y)) == 2;
                            assert!(end, "{lang} {w}x{h} lane {c} row {y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn too_small_says_so() {
        let now = text::now();
        let smallest = shot(&mut app(now), MIN_WIDTH, MIN_HEIGHT, now, 0).join("");
        assert!(smallest.contains("#142"), "{smallest}");
        for (w, h) in [(MIN_WIDTH - 1, 20), (80, MIN_HEIGHT - 1)] {
            let s = shot(&mut app(now), w, h, now, 0).join("");
            assert!(!s.contains("#142"), "{s}");
            assert!(
                s.contains(&ui_labels::choose(Some("ja")).too_small[..3]),
                "{s}"
            );
        }
    }

    /// A lasting notice must not hide which lanes there are.
    #[test]
    fn a_notice_leaves_the_names_of_the_lanes() {
        let now = text::now();
        for (w, h) in [(60, 24), (40, 12), (24, 9)] {
            let mut a = app(now);
            a.pulse.warning = Some("SSOの組織".into());
            let s = shot(&mut a, w, h, now, 0).join("\n");
            assert!(s.contains("SSOの組織"), "{s}");
            assert_eq!(s.matches("要対応 3").count(), 2, "{s}");
        }
    }

    /// Terminals and `width` have to agree on emoji, flags and accents, or
    /// everything to the right of them moves.
    #[test]
    fn odd_characters_keep_the_edges_straight() {
        let now = text::now();
        for title in [
            "👍🏽 skin tone 👍🏽👍🏽👍🏽",
            "🇯🇵🇫🇷 flags 🇯🇵🇫🇷🇯🇵🇫🇷",
            "👨‍👩‍👧‍👦 family 👨‍👩‍👧‍👦👨‍👩‍👧‍👦",
            "e\u{301}e\u{301} accents e\u{301}e\u{301}e\u{301}e\u{301}",
            "❤️ ☎️ 1️⃣ signs ❤️☎️1️⃣",
            "한국어 제목 입니다 한국어",
            "ｶﾞｷﾞ half ｶﾞｷﾞ",
            "नमस्ते दुनिया नमस्ते",
        ] {
            for w in 79..=84 {
                let mut a = app(now);
                let mut b = (*a.board).clone();
                for p in &mut b.prs {
                    p.title = text::clean(title);
                }
                a.set_board(Arc::new(b), now);
                a.slide = false;
                let mut term = Terminal::new(TestBackend::new(w, 24)).unwrap();
                term.draw(|f| draw(f, &mut a, now, 0)).unwrap();
                let b = term.backend().buffer();
                for (_, r) in plan(Rect::new(0, 0, w, 24), 0, false).lanes {
                    for y in r.y + 1..r.bottom() - 1 {
                        let row: Vec<&str> = (r.x..r.right()).map(|x| b[(x, y)].symbol()).collect();
                        assert_eq!(row.last(), Some(&"│"), "{title} {w} {row:?}");
                        assert_eq!(row[row.len() - 2], " ", "{title} {w} {row:?}");
                        // What a terminal adds up when it draws the row.
                        let mut cells = 0;
                        let mut x = 0;
                        while x < row.len() {
                            let one = width(row[x]).max(1);
                            cells += one;
                            x += one;
                        }
                        assert_eq!(cells, row.len(), "{title} {w} {row:?}");
                    }
                }
            }
        }
    }

    /// The details of web-app #142 with this conversation.
    fn reading(t: crate::talk::Talk, now: Ts) -> App {
        let mut a = app(now);
        a.key(KeyEvent::from(KeyCode::Enter), now);
        a.sync_talk(|pr| {
            Some(crate::talk::Talk {
                id: pr.id.clone(),
                ..t
            })
        });
        a
    }

    fn past(n: usize, text: &str, now: Ts) -> crate::talk::Talk {
        let (b, _) = demo::board(now, ui_labels::choose(Some("ja")));
        let mut t = demo::talk(&b.prs[0], now, ui_labels::choose(Some("ja"))).unwrap();
        let mut one = t.items.last().unwrap().clone();
        one.said.truncate(1);
        one.said[0].text.text = text.into();
        t.items = (0..n)
            .map(|i| {
                let mut one = one.clone();
                one.said[0].url = format!("https://github.com/example/web-app/pull/142#r{i}");
                one
            })
            .collect();
        t
    }

    #[test]
    fn the_details_keep_the_past() {
        let now = text::now();
        let l = ui_labels::choose(Some("ja"));
        let (b, _) = demo::board(now, l);
        let mut a = reading(demo::talk(&b.prs[0], now, l).unwrap(), now);
        let s = shot(&mut a, 100, 60, now, 0).join("\n");
        let at = |what: &str| s.find(what).unwrap_or_else(|| panic!("{what}\n{s}"));
        // What to do, then the rest, each thread from its beginning.
        assert!(at("filter.ts:58") < at("これまで 4"), "{s}");
        assert!(at("これまで 4") < at("タグで絞る") && at("タグで絞る") < at("タグ3つ"));
        assert!(at("返信済み") < at("解決済み"));
        assert!(!s.contains("6/6"), "all is visible\n{s}");
        // The lanes do not count it.
        assert!(s.contains("未返信の指摘 2件"), "{s}");
        // Closing lets go of it.
        a.key(KeyEvent::from(KeyCode::Esc), now);
        a.sync_talk(|_| None);
        assert!(a.talk.is_none());
    }

    /// None, one, and many, from the first to the last and back.
    #[test]
    fn keys_go_from_comment_to_comment() {
        let now = text::now();
        let press = |a: &mut App, k| {
            a.key(KeyEvent::from(k), now);
            let s = shot(a, 60, 20, now, 0).join("\n");
            let Mode::Detail { top, .. } = a.mode else {
                panic!("closed")
            };
            (top, s)
        };
        for n in [0, 1] {
            let mut a = reading(past(n, "短い", now), now);
            let (_, s) = press(&mut a, KeyCode::Char('n'));
            assert!(
                !s.contains(&format!("/{n} ")) && s.contains("次へ") == (n > 0),
                "{s}"
            );
            assert_eq!(s.contains("これまで"), n > 0);
        }
        let mut a = reading(past(30, "一つ目の行\n\n\tcode", now), now);
        let (_, s) = press(&mut a, KeyCode::Home);
        assert!(s.contains(" 1/30 ") && s.contains("次へ"), "{s}");
        let mut last = 0;
        for i in 1..=20 {
            let (top, s) = press(&mut a, KeyCode::Char('n'));
            assert!(top > last && s.contains(&format!(" {i}/30 ")), "{i}\n{s}");
            assert!(s.lines().nth(3).unwrap().contains("mika"), "{s}");
            last = top;
        }
        let (top, s) = press(&mut a, KeyCode::Char('N'));
        assert!(top < last && s.contains(" 19/30 "), "{s}");
        // The end holds, and one key goes back.
        let (end, s) = press(&mut a, KeyCode::Char('G'));
        assert!(s.contains(" 30/30 ") && s.contains("pull/142"), "{s}");
        for k in ['n', 'j', ' ', 'G'] {
            assert_eq!(press(&mut a, KeyCode::Char(k)).0, end);
        }
        assert_eq!(press(&mut a, KeyCode::Char('k')).0, end - 1);
        // A page leaves one line to go on from.
        let (top, _) = press(&mut a, KeyCode::PageUp);
        assert_eq!(end - 1 - top, a.page - 1);
        assert_eq!(press(&mut a, KeyCode::PageDown).0, end - 1);
        assert_eq!(press(&mut a, KeyCode::Char('g')).0, 0);
        for k in ['N', 'k', 'b'] {
            assert_eq!(press(&mut a, KeyCode::Char(k)).0, 0);
        }
    }

    /// The page of the pull request, until a comment or a check is chosen.
    #[test]
    fn what_was_gone_to_opens() {
        let now = text::now();
        let open = |a: &mut App| {
            shot(a, 100, 60, now, 0);
            match a.key(KeyEvent::from(KeyCode::Char('o')), now) {
                Some(Action::Open(url)) => url,
                other => panic!("{other:?}"),
            }
        };
        let press = |a: &mut App, k| {
            shot(a, 100, 60, now, 0);
            a.key(KeyEvent::from(k), now);
        };
        let page = "https://github.com/example/web-app/pull/142";
        // All of them are in view, so nothing scrolls.
        let mut a = reading(past(3, "x", now), now);
        assert_eq!(open(&mut a), page);
        for i in [0, 1, 2, 2] {
            press(&mut a, KeyCode::Char('n'));
            assert_eq!(open(&mut a), format!("{page}#r{i}"));
        }
        press(&mut a, KeyCode::Char('N'));
        assert_eq!(open(&mut a), format!("{page}#r1"));
        press(&mut a, KeyCode::Char('j'));
        assert_eq!(open(&mut a), page);

        // Only addresses of GitHub, and else the page with all checks.
        let run = "https://github.com/example/web-app/actions/runs/1/job/2";
        for (url, want) in [
            (Some(run), run.to_owned()),
            (Some("https://ci.example/1"), format!("{page}/checks")),
            (None, format!("{page}/checks")),
        ] {
            let mut a = app(now);
            let id = a.current().unwrap().id.clone();
            let mut b = (*a.board).clone();
            let pr = b.prs.iter_mut().find(|p| p.id == id).unwrap();
            pr.failed_checks = vec![crate::model::Check {
                name: "unit-test".into(),
                url: url.map(Into::into),
            }];
            a.set_board(Arc::new(b), now);
            press(&mut a, KeyCode::Enter);
            press(&mut a, KeyCode::Char('n'));
            assert_eq!(open(&mut a), want);
        }
    }

    #[test]
    fn the_details_go_on_to_the_other_cards_of_the_lane() {
        let now = text::now();
        let mut a = app(now);
        let all: Vec<u32> = a.cols[0].iter().map(|&i| a.board.prs[i].number).collect();
        assert_eq!(all.len(), 3);
        a.key(KeyEvent::from(KeyCode::Enter), now);
        let mut seen = Vec::new();
        for k in ['h', 'l', 'l', 'l', 'h'] {
            a.key(KeyEvent::from(KeyCode::Char(k)), now);
            let Mode::Detail { id, .. } = &a.mode else {
                panic!("closed")
            };
            seen.push(a.find(id).unwrap().number);
        }
        assert_eq!(seen, [all[0], all[1], all[2], all[2], all[1]]);
        // The board goes on from the last one.
        a.key(KeyEvent::from(KeyCode::Esc), now);
        assert_eq!(a.current().unwrap().number, all[1]);
    }

    #[test]
    fn code_stands_above_its_comment() {
        let hunk = "@@ -1,4 +1,5 @@\n fn main() {\n     let a = 1;\n+    let b = a;\n\n-\told();\n";
        assert_eq!(code(hunk), ["  let a = 1;", "+ let b = a;", "- old();"]);
        assert_eq!(code("+値"), ["+ 値"]);
        assert_eq!(code("値"), ["  値"]);
        assert!(code("").is_empty() && code("@@ -1 +1 @@").is_empty());

        let now = text::now();
        let l = ui_labels::choose(Some("en"));
        let (b, _) = demo::board(now, l);
        let mut a = reading(demo::talk(&b.prs[0], now, l).unwrap(), now);
        let s = shot(&mut a, 100, 60, now, 0).join("\n");
        let at = |what: &str| s.find(what).unwrap_or_else(|| panic!("{what}\n{s}"));
        assert!(at("filter.ts:24") < at("+ const found"), "{s}");
        assert!(at("+ const found") < at(l.sample.empty_query), "{s}");
    }

    /// Beside the big number where there is room, and else in words.
    #[test]
    fn open_ones_are_counted_too() {
        let now = text::now();
        let mut a = app(now);
        let s = shot(&mut a, 120, 30, now, 0);
        assert!(s[0].contains("今月のマージ数") && s[0].contains("オープン"));
        assert!(!s.join("").contains("オープン7件"));
        let s = shot(&mut a, 46, 30, now, 0).join("\n");
        assert!(s.contains("オープン7件"), "{s}");
        let s = shot(&mut a, 120, 15, now, 0);
        assert!(s[0].contains("オープン7件"), "{}", s[0]);
        assert_eq!(a.open_count(), Some(7));
        // Repositories that are left out do not count.
        a.cfg.exclude = vec!["example/web-app".into()];
        a.arrange(now);
        assert!(a.open_count() < Some(7));
        // Drafts are among them, and named only when there are any.
        let s = shot(&mut a, 120, 30, now, 0);
        assert!(
            a.draft_count() == 1 && s[3].contains("下書き1件"),
            "{}",
            s[3]
        );
        a.cfg.exclude.push("example/docs".into());
        a.arrange(now);
        let s = shot(&mut a, 120, 30, now, 0);
        assert!(!s[..5].join("").contains("下書き"));
    }

    /// Nothing is left out without a word, at any size.
    #[test]
    fn what_is_missing_is_said() {
        let now = text::now();
        let mut t = past(1, "x", now);
        t.left_out = 12;
        t.items[0].left_out = 3;
        t.items[0].said[0].text.cut = 45;
        for (w, h) in [(100, 60), (30, 60)] {
            let s = shot(&mut reading(t.clone(), now), w, h, now, 0).join("\n");
            for n in ["12件", "3件", "45文字"] {
                assert!(s.contains(n), "{n}\n{s}");
            }
        }
        let s = shot(&mut reading(past(1, "x", now), now), 100, 60, now, 0).join("\n");
        assert!(!s.contains("GitHubにあります"), "{s}");
    }

    #[test]
    fn a_conversation_fits_any_window() {
        let now = text::now();
        let text = "👍🏽 `is_enabled_for_everyone` 🇯🇵\n\tlet 値 = \"日本語の長い文字列です\";\n\n```\nx\n```";
        let mut a = reading(past(40, text, now), now);
        for (w, h) in [(24, 9), (25, 10), (40, 16), (79, 24), (150, 50)] {
            for k in ['g', 'n', ' ', 'G', 'N'] {
                a.key(KeyEvent::from(KeyCode::Char(k)), now);
                let s = shot(&mut a, w, h, now, 0);
                let frame = s.iter().filter(|r| r.starts_with('│'));
                for row in frame {
                    assert!(
                        row.ends_with(['│', '┃']) && width(row) == usize::from(w),
                        "{w} {row}"
                    );
                }
            }
        }
    }

    /// Cards of one lane, each waiting as many days as its number. The longest
    /// wait is on top.
    fn waiting(now: Ts, numbers: impl IntoIterator<Item = u32>) -> Arc<Board> {
        let (mut b, _) = demo::board(now, crate::ui_labels::choose(Some("en")));
        let base = b.prs[0].clone();
        let card = |n: u32| Pr {
            id: format!("w{n}"),
            number: n,
            title: "Sample".into(),
            since: now - i64::from(n) * 86_400,
            ..base.clone()
        };
        b.prs = numbers.into_iter().map(card).collect();
        Arc::new(b)
    }

    /// The numbers on the screen from top to bottom, all of them whole: with
    /// the repository above, and with no other card in between.
    fn whole(s: &[String]) -> Result<Vec<u32>, String> {
        let mut seen = Vec::new();
        for (y, row) in s.iter().enumerate() {
            let Some((_, rest)) = row.split_once('#') else {
                continue;
            };
            let covered = !s[y - 1].contains("web") || s[y + 1].contains("web");
            if covered {
                return Err(s.join("\n"));
            }
            seen.push(rest.split(' ').next().unwrap().parse().unwrap());
        }
        Ok(seen)
    }

    /// Every frame after a new board, until all is at rest.
    fn frames(a: &mut App, b: Arc<Board>, now: Ts) -> Vec<Vec<u32>> {
        a.set_board(b, now);
        (0..=LENGTH_MS)
            .step_by(8)
            .map(|ms| {
                whole(&shot(a, 120, 30, now, 10_000 + ms)).unwrap_or_else(|s| panic!("{ms}\n{s}"))
            })
            .collect()
    }

    /// As many as come with one answer, one more, and several answers. What
    /// comes later has often waited longer, so it goes on top.
    #[test]
    fn a_board_that_loads_stands_still() {
        let now = text::now();
        for total in [1, 10, 11, 36] {
            let mut a = app(now);
            a.board = Arc::default();
            a.pulse = Pulse::default();
            a.arrange(now);
            shot(&mut a, 120, 30, now, 0);
            let mut there = 0;
            while there < total {
                there = (there + 10).min(total);
                let f = frames(&mut a, waiting(now, 1..=there), now);
                assert!(f.iter().all(|s| *s == f[0]), "{total}: {f:?}");
                assert_eq!(f[0][0], there, "the longest wait is not in view");
            }
        }
    }

    #[test]
    fn a_new_card_waits_until_its_place_is_free() {
        let now = text::now();
        // On top, in the middle, at the end, and several at once.
        for (before, after) in [
            (vec![1, 2, 3], vec![1, 2, 3, 4]),
            (vec![1, 3, 5], vec![1, 3, 4, 5]),
            (vec![2, 3], vec![1, 2, 3]),
            (vec![1, 4, 6], vec![1, 2, 3, 4, 5, 6, 7]),
        ] {
            let mut a = app(now);
            a.set_board(waiting(now, before.clone()), now);
            a.slide = false;
            shot(&mut a, 120, 30, now, 0);
            let f = frames(&mut a, waiting(now, after.clone()), now);
            let mut want = after;
            want.reverse();
            assert_eq!(*f.last().unwrap(), want);
            assert!(before.iter().all(|n| f.iter().all(|s| s.contains(n))));
        }
    }

    /// Every second card belongs to an organization. News may come in at any
    /// moment after the switch.
    #[test]
    fn the_switch_to_organizations_never_covers_a_card() {
        let now = text::now();
        let mixed = |numbers: std::ops::RangeInclusive<u32>| {
            let mut b = (*waiting(now, numbers)).clone();
            b.organizations = Some(vec!["acme".into()]);
            for p in &mut b.prs {
                p.repo = if p.number % 2 == 0 {
                    "acme/web"
                } else {
                    "you/web"
                }
                .into();
            }
            Arc::new(b)
        };
        for news in (0..LENGTH_MS).step_by(100) {
            let mut a = app(now);
            a.set_board(mixed(1..=9), now);
            shot(&mut a, 120, 40, now, 0);
            let mut start = 10_000;
            for want in [vec![8, 6, 4, 2], (3..=9).rev().collect()] {
                a.key(KeyEvent::from(KeyCode::Char('a')), now);
                for ms in (0..=LENGTH_MS).step_by(20) {
                    if ms == news {
                        a.set_board(mixed(1..=9), now);
                    }
                    let seen = whole(&shot(&mut a, 120, 40, now, start + ms))
                        .unwrap_or_else(|s| panic!("news at {news}, {ms}\n{s}"));
                    assert!(seen.starts_with(&want), "news at {news}, {ms}: {seen:?}");
                }
                start += 10_000;
            }
        }
    }

    /// Some leave a long lane, so others that were hidden below come into view.
    #[test]
    fn cards_from_below_wait_too() {
        let now = text::now();
        let mut a = app(now);
        a.set_board(waiting(now, 1..=20), now);
        a.slide = false;
        shot(&mut a, 120, 30, now, 0);
        let f = frames(&mut a, waiting(now, 1..=17), now);
        assert_eq!(f.last().unwrap()[0], 17);
    }

    /// Dragging the edge of the window, in the middle of a slide too.
    #[test]
    fn resizing_keeps_the_choice() {
        let now = text::now();
        let mut a = long_lane(now);
        let sizes = [(120, 30), (60, 34), (40, 12), (20, 5), (24, 9), (82, 40)];
        shot(&mut a, 120, 30, now, 0);
        for _ in 0..9 {
            a.key(KeyEvent::from(KeyCode::Char('j')), now);
        }
        let id = a.chosen[0].clone().unwrap();
        let number = format!("#{} ", a.find(&id).unwrap().number);
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        for (n, (w, h)) in sizes.iter().cycle().take(18).enumerate() {
            let s = shot(&mut a, *w, *h, now, 100 * n as u64).join("\n");
            assert_eq!(a.chosen[0].as_ref(), Some(&id));
            if *w >= 24 && n > 12 {
                assert!(s.contains(&number), "{w}x{h}\n{s}");
            }
        }
    }

    /// With one lane on the screen a card that leaves cannot be followed, so
    /// the name of the lane it went to lights up.
    #[test]
    fn one_lane_shows_where_a_card_went() {
        let now = text::now();
        let mut a = app(now);
        a.theme = Theme {
            depth: Depth::True,
            ..a.theme
        };
        let looks = |a: &mut App, now| {
            let mut term = Terminal::new(TestBackend::new(60, 20)).unwrap();
            term.draw(|f| draw(f, a, now, 0)).unwrap();
            let tab = a.hits.iter().find(|(_, h)| *h == Hit::Lane(1)).unwrap().0;
            term.backend().buffer()[(tab.x, tab.y)].style()
        };
        let before = looks(&mut a, now);
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        assert_ne!(looks(&mut a, now), before);
        assert_eq!(looks(&mut a, now + LIT_SECS + 1), before);
    }

    #[test]
    fn a_moved_card_slides_over_and_lands() {
        let now = text::now();
        let mut a = app(now);
        shot(&mut a, 120, 30, now, 0);
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        let find = |s: &[String]| {
            s.iter()
                .enumerate()
                .find_map(|(y, r)| r.find("#142").map(|b| (width(&r[..b]), y)))
        };
        let start = find(&shot(&mut a, 120, 30, now, 1_000)).unwrap();
        let mid = find(&shot(&mut a, 120, 30, now, 1_250)).unwrap();
        let end = find(&shot(&mut a, 120, 30, now, 1_000 + LENGTH_MS)).unwrap();
        assert_eq!(start.0, 3);
        assert!(
            start.0 < mid.0 && mid.0 < end.0,
            "{start:?} {mid:?} {end:?}"
        );
        assert!(!a.motion.is_moving(1_000 + LENGTH_MS));
        // Turned off, it is simply there.
        let mut a = app(now);
        a.cfg.animation = false;
        shot(&mut a, 120, 30, now, 0);
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        assert_eq!(find(&shot(&mut a, 120, 30, now, 1_000)).unwrap(), end);
    }

    /// Passing over Japanese text must not leave a wide character that
    /// covers the edge of the card.
    #[test]
    fn a_sliding_card_cuts_wide_characters_cleanly() {
        let now = text::now();
        let mut a = app(now);
        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        term.draw(|f| draw(f, &mut a, now, 0)).unwrap();
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        for ms in (0..LENGTH_MS).step_by(8) {
            let done = term.draw(|f| draw(f, &mut a, now, ms)).unwrap();
            let b = done.buffer;
            for y in 0..30 {
                for x in 0..119 {
                    if width(b[(x, y)].symbol()) > 1 {
                        assert_eq!(b[(x + 1, y)].symbol(), " ", "{x},{y} at {ms}");
                    }
                }
            }
        }
    }

    /// 43 cards in the first lane.
    fn long_lane(now: Ts) -> App {
        let mut a = app(now);
        let mut b = (*a.board).clone();
        let base = b.prs[0].clone();
        for n in 0..40 {
            let mut p = base.clone();
            p.id = format!("x{n}");
            p.number = 1_000 + n;
            p.since = now - i64::from(100 - n);
            b.prs.push(p);
        }
        a.set_board(Arc::new(b), now);
        a.slide = false;
        a
    }

    #[test]
    fn long_lanes_scroll_with_the_choice() {
        let now = text::now();
        let mut a = long_lane(now);
        let s = shot(&mut a, 120, 30, now, 0).join("\n");
        let hidden = 43 - a.room[0];
        assert!(
            s.contains(&format!("↓{hidden}件")) && !s.contains('↑'),
            "{s}"
        );
        a.key(KeyEvent::from(KeyCode::Char('G')), now);
        let s = shot(&mut a, 120, 30, now, 0).join("\n");
        assert!(
            s.contains(&format!("↑{hidden}件")) && !s.contains('↓'),
            "{s}"
        );
        assert!(!s.contains("#142"), "{s}");
    }

    /// The first and the last card hold, and arrows show only what is hidden.
    #[test]
    fn a_lane_ends_at_both_ends() {
        let now = text::now();
        let mut a = long_lane(now);
        let press = |c, s: &mut App| {
            s.key(KeyEvent::from(KeyCode::Char(c)), now);
            shot(s, 120, 30, now, 0).join("\n")
        };
        shot(&mut a, 120, 30, now, 0);
        let first = a.chosen[0].clone();
        let s = press('k', &mut a);
        assert_eq!((a.scroll[0], &a.chosen[0]), (0, &first));
        assert!(!s.contains('↑'), "{s}");
        press('G', &mut a);
        let (end, last) = (a.scroll[0], a.chosen[0].clone());
        let s = press('j', &mut a);
        assert_eq!((a.scroll[0], &a.chosen[0]), (end, &last));
        assert!(!s.contains('↓'), "{s}");

        // As many cards as fit, and one more.
        let room = a.room[0];
        for extra in 0..2 {
            let mut b = (*a.board).clone();
            b.prs
                .retain(|p| a.cols[0].iter().any(|&i| a.board.prs[i].id == p.id));
            b.prs.truncate(room + extra);
            let mut few = app(now);
            few.set_board(Arc::new(b), now);
            few.slide = false;
            let s = shot(&mut few, 120, 30, now, 0).join("\n");
            assert_eq!(few.cols[0].len(), room + extra);
            assert_eq!(s.contains("↓1件"), extra == 1, "{s}");
            assert_eq!(s.contains('┃'), extra == 1, "{s}");
        }
    }

    fn at(kind: MouseEventKind, (x, y): (u16, u16)) -> MouseEvent {
        MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        }
    }

    const CLICK: MouseEventKind = MouseEventKind::Down(MouseButton::Left);

    /// One card per notch, and the choice only moves when it must.
    #[test]
    fn the_wheel_moves_the_view() {
        let now = text::now();
        let mut a = long_lane(now);
        shot(&mut a, 120, 30, now, 0);
        for _ in 0..2 {
            a.key(KeyEvent::from(KeyCode::Char('j')), now);
        }
        let id = a.chosen[0].clone();
        for n in 1..=2 {
            a.mouse(at(MouseEventKind::ScrollDown, (5, 10)), n * 100);
            // Part of the same notch.
            a.mouse(at(MouseEventKind::ScrollDown, (5, 10)), n * 100 + 5);
            shot(&mut a, 120, 30, now, n * 100);
            assert_eq!(a.scroll[0], n as usize);
            assert_eq!(a.chosen[0], id);
        }
        a.mouse(at(MouseEventKind::ScrollDown, (5, 10)), 300);
        shot(&mut a, 120, 30, now, 300);
        assert_eq!(a.scroll[0], 3);
        assert_ne!(a.chosen[0], id);
        for n in 0..60 {
            a.mouse(at(MouseEventKind::ScrollDown, (5, 10)), 400 + n * 100);
            shot(&mut a, 120, 30, now, 400 + n * 100);
        }
        assert_eq!(a.scroll[0], 43 - a.room[0]);
        // Elsewhere, the lane under the pointer is the one that moves.
        a.mouse(at(MouseEventKind::ScrollUp, (40, 10)), 9_000);
        assert_eq!(a.col, 1);
    }

    #[test]
    fn a_click_on_the_title_opens_the_pull_request() {
        let now = text::now();
        for (w, h) in [(120, 30), (80, 24), (60, 34), (40, 20)] {
            let mut a = app(now);
            a.key(KeyEvent::from(KeyCode::Char('j')), now);
            let s = shot(&mut a, w, h, now, 0);
            let pr = a
                .board
                .prs
                .iter()
                .find(|p| p.number == 142)
                .unwrap()
                .clone();
            let (y, x) = s
                .iter()
                .enumerate()
                .find_map(|(y, r)| r.find("#142").map(|b| (y, width(&r[..b]))))
                .unwrap();
            let (x, y) = (x as u16, y as u16);
            // The line above only chooses the card.
            assert!(a.mouse(at(CLICK, (x, y - 1)), 0).is_none());
            assert_eq!(a.chosen[0].as_ref(), Some(&pr.id));
            let Some(Action::Open(url)) = a.mouse(at(CLICK, (x + 6, y)), 0) else {
                panic!("{w}x{h}");
            };
            assert_eq!(url, pr.url);
            // Outside of everything, nothing.
            assert!(a.mouse(at(CLICK, (0, 0)), 0).is_none());
        }
    }

    #[test]
    fn a_click_on_a_name_changes_the_lane() {
        let now = text::now();
        let mut a = app(now);
        let s = shot(&mut a, 60, 20, now, 0);
        let y = s.iter().position(|r| r.contains("マージ可能")).unwrap();
        let x = width(&s[y][..s[y].find("マージ可能").unwrap()]);
        a.mouse(at(CLICK, (x as u16, y as u16)), 0);
        assert_eq!(a.col, 2);
    }

    /// The detail of the card with this number.
    fn open(a: &mut App, number: u32) {
        let pr = a.board.prs.iter().find(|p| p.number == number).unwrap();
        a.mode = Mode::Detail {
            id: pr.id.clone(),
            top: 0,
            at: None,
        };
    }

    #[test]
    fn detail_says_the_lane_and_what_comes_first() {
        let now = text::now();
        let mut a = app(now);
        open(&mut a, 142);
        let s = shot(&mut a, 80, 26, now, 0);
        assert!(s.iter().any(|r| r.contains("#142") && r.contains("要対応")));
        let row = |want: &str| s.iter().position(|r| r.contains(want)).unwrap();
        let order = [
            "│ 状態",
            "│ レビュー",
            "│ ブランチ",
            "filter.ts:24",
            "https://",
        ]
        .map(row);
        assert!(order.is_sorted(), "{order:?}\n{}", s.join("\n"));
        // The number stays where the owner does not fit.
        let prs = &mut Arc::make_mut(&mut a.board).prs;
        let pr = prs.iter_mut().find(|p| p.number == 142).unwrap();
        pr.repo = "a-rather-long-owner/web-app".into();
        let s = shot(&mut a, 24, 12, now, 0).join("\n");
        assert!(s.contains(" web-app #142 "), "{s}");
    }

    #[test]
    fn follow_ups_are_settled_where_they_are_read() {
        let now = text::now();
        let mut a = app(now);
        open(&mut a, 12);
        let s = shot(&mut a, 80, 26, now, 0).join("\n");
        assert!(s.contains("d 後続対応を完了にする"), "{s}");
        let key = |a: &mut App| a.key(KeyEvent::from(KeyCode::Char('d')), now);
        let Some(Action::EditLocal(edit)) = key(&mut a) else {
            panic!()
        };
        edit.apply(&mut a.local);
        a.message = None;
        let s = shot(&mut a, 80, 26, now, 0).join("\n");
        assert!(s.contains("後続対応 1件 · 完了"), "{s}");
        assert!(s.contains("d 後続対応を未完了に戻す"), "{s}");
        open(&mut a, 142);
        let s = shot(&mut a, 80, 26, now, 0).join("\n");
        assert!(!s.contains("後続対応を"), "{s}");
    }

    /// The merged one of the demo with `n` follow-ups instead of one.
    fn with_followups(now: Ts, n: usize) -> App {
        let mut a = app(now);
        let prs = &mut Arc::make_mut(&mut a.board).prs;
        let pr = prs.iter_mut().find(|p| p.number == 12).unwrap();
        pr.detail.as_mut().unwrap().followups = (0..n)
            .map(|i| crate::model::Followup {
                excerpt: format!("later {i}"),
                about: Some(format!("about {i}")),
                path: Some("src/a.rs".into()),
                line: Some(7),
                at: now - 1_000 + i as Ts,
                ..later::tests::followup(&format!("{i}"))
            })
            .collect();
        a.arrange(now);
        a
    }

    /// Notes are taken at once. Returns what else was asked for.
    fn press(a: &mut App, key: KeyCode, now: Ts) -> Option<Action> {
        let action = a.key(KeyEvent::from(key), now);
        match action {
            Some(Action::EditLocal(edit)) => {
                edit.apply(&mut a.local);
                a.arrange(now);
                None
            }
            other => other,
        }
    }

    #[test]
    fn the_list_of_followups_follows_the_choice() {
        let now = text::now();
        for n in [0, 1, 2, 30] {
            let mut a = with_followups(now, n);
            press(&mut a, KeyCode::Char('f'), now);
            for (w, h) in [(24, 9), (44, 14), (90, 30)] {
                for (key, at) in [
                    ('g', 0),
                    ('k', 0),
                    ('j', 1),
                    ('j', 2),
                    ('G', n),
                    ('j', n),
                    ('k', n.saturating_sub(2)),
                ] {
                    press(&mut a, KeyCode::Char(key), now);
                    let at = at.min(n.saturating_sub(1));
                    assert!(
                        matches!(a.mode, Mode::Followups { at: i, .. } if i == at),
                        "{n} {key}"
                    );
                    let s = shot(&mut a, w, h, now, 0).join("\n");
                    let want = if n == 0 {
                        a.labels.followups_empty.to_owned()
                    } else {
                        format!("aki: later {at} ")
                    };
                    assert!(s.contains(&want), "{n} {w}x{h} {key}\n{s}");
                }
            }
            // Nothing to act on, and nothing breaks.
            let url = a.followups().last().map(|e| e.what.url.clone());
            press(&mut a, KeyCode::Char('G'), now);
            let opened = press(&mut a, KeyCode::Char('o'), now);
            assert_eq!(opened, url.map(Action::Open));
            press(&mut a, KeyCode::Enter, now);
            assert_eq!(matches!(a.mode, Mode::Detail { .. }), n > 0);
            press(&mut a, KeyCode::Esc, now);
            assert_eq!(a.mode, Mode::Board);
        }
    }

    #[test]
    fn one_followup_is_settled_by_itself() {
        let now = text::now();
        let mut a = with_followups(now, 3);
        let ids =
            |a: &App| -> Vec<String> { a.followups().iter().map(|e| e.what.id.clone()).collect() };
        let at = |a: &App| match &a.mode {
            Mode::Followups { at, .. } => a.followups()[*at].what.id.clone(),
            _ => panic!("{:?}", a.mode),
        };
        press(&mut a, KeyCode::Char('f'), now);
        // It stays where it is, so that the same key takes it back.
        for left in [2, 3, 2] {
            press(&mut a, KeyCode::Char('d'), now);
            assert_eq!(
                (ids(&a), at(&a)),
                (vec!["0".into(), "1".into(), "2".into()], "0".into())
            );
            assert_eq!(later::left(a.followups()[0].pr, &a.local).0, left);
        }
        let s = shot(&mut a, 90, 30, now, 0).join("\n");
        assert!(
            s.contains("[✓] cli-tool #12 · 完了") && s.contains("[ ] cli-tool #12 · 未対応"),
            "{s}"
        );
        let pr = a.find(&a.followups()[0].pr.id.clone()).unwrap().clone();
        assert_eq!(card_line(&pr, &a.local, now, a.labels).what, "後続対応 2件");
        // In the details `n` goes to each, and `d` settles the one gone to.
        press(&mut a, KeyCode::Enter, now);
        shot(&mut a, 90, 30, now, 0);
        press(&mut a, KeyCode::Char('n'), now);
        press(&mut a, KeyCode::Char('n'), now);
        press(&mut a, KeyCode::Char('d'), now);
        assert_eq!(later::left(&pr, &a.local), (1, 1));
        let done = later::of(&pr, &a.local).into_iter().map(|e| e.standing);
        use Standing::{Done, Open};
        assert_eq!(done.collect::<Vec<_>>(), [Done, Done, Open]);
        // Without one, all of them.
        shot(&mut a, 90, 30, now, 0);
        press(&mut a, KeyCode::Char('g'), now);
        press(&mut a, KeyCode::Char('d'), now + 5);
        assert_eq!(later::left(&pr, &a.local), (0, 0));
        // Back to how it was, with the two that were done before.
        press(&mut a, KeyCode::Char('d'), now + 6);
        assert_eq!(later::left(&pr, &a.local), (1, 1));
    }

    /// The same in the details, where a new one may come first.
    #[test]
    fn the_details_stay_on_the_same_followup() {
        let now = text::now();
        let mut a = with_followups(now, 2);
        open(&mut a, 12);
        shot(&mut a, 90, 30, now, 0);
        for _ in 0..2 {
            press(&mut a, KeyCode::Char('n'), now);
        }
        shot(&mut a, 90, 30, now, 0);
        let mut b = (*a.board).clone();
        let pr = b.prs.iter_mut().find(|p| p.number == 12).unwrap();
        let all = &mut pr.detail.as_mut().unwrap().followups;
        all.insert(0, later::tests::followup("new"));
        a.set_board(Arc::new(b), now);
        shot(&mut a, 90, 30, now, 0);
        // And the last one when there are fewer.
        for gone in ["", "0", "new"] {
            let mut b = (*a.board).clone();
            let pr = b.prs.iter_mut().find(|p| p.number == 12).unwrap();
            let all = &mut pr.detail.as_mut().unwrap().followups;
            all.retain(|f| f.id != gone);
            a.set_board(Arc::new(b), now);
            shot(&mut a, 90, 30, now, 0);
            press(&mut a, KeyCode::Char('d'), now);
            let done: Vec<_> = a.local.followups.keys().cloned().collect();
            assert_eq!(done, ["1"], "{gone}");
            press(&mut a, KeyCode::Char('d'), now);
        }
    }

    /// The board changes under an open list, and `d` still means the one that
    /// was chosen.
    #[test]
    fn the_choice_stays_on_the_same_followup() {
        let now = text::now();
        let mut a = with_followups(now, 3);
        press(&mut a, KeyCode::Char('f'), now);
        press(&mut a, KeyCode::Char('j'), now);
        let chosen = |a: &App| match &a.mode {
            Mode::Followups { at, .. } => a.followups().get(*at).map(|e| e.what.id.clone()),
            _ => panic!("{:?}", a.mode),
        };
        let change = |a: &mut App, edit: &dyn Fn(&mut Vec<crate::model::Followup>)| {
            let mut b = (*a.board).clone();
            let pr = b.prs.iter_mut().find(|p| p.number == 12).unwrap();
            edit(&mut pr.detail.as_mut().unwrap().followups);
            a.set_board(Arc::new(b), now);
        };
        // An older one comes, and does not push the others down.
        change(&mut a, &|f| {
            f.push(crate::model::Followup {
                at: 1,
                ..later::tests::followup("new")
            });
        });
        let ids: Vec<_> = a.followups().iter().map(|e| e.what.id.clone()).collect();
        assert_eq!(ids, ["0", "1", "2", "new"]);
        assert_eq!(chosen(&a).as_deref(), Some("1"));
        change(&mut a, &|f| f.retain(|f| f.id != "0"));
        assert_eq!(chosen(&a).as_deref(), Some("1"));
        // It is gone, so the choice moves, but never beyond the end.
        press(&mut a, KeyCode::Char('G'), now);
        change(&mut a, &|f| f.retain(|f| f.id == "1"));
        assert_eq!(chosen(&a).as_deref(), Some("1"));
        change(&mut a, &|f| f.clear());
        assert_eq!(chosen(&a), None);
        assert_eq!(press(&mut a, KeyCode::Char('d'), now), None);
    }

    #[test]
    fn a_followup_with_a_pull_request_says_which() {
        let now = text::now();
        let mut a = with_followups(now, 2);
        let link = |repo: &str, state| crate::model::PrLink {
            repo: repo.into(),
            number: 15,
            state,
        };
        let prs = &mut Arc::make_mut(&mut a.board).prs;
        let d = prs.iter_mut().find(|p| p.number == 12).unwrap();
        let d = d.detail.as_mut().unwrap();
        d.maybe = vec![link("you/cli-tool", None), link("example/docs", None)];
        d.followups[0].pr = Some(link("You/cli-tool", Some(crate::classify::PrState::Open)));
        press(&mut a, KeyCode::Char('f'), now);
        let s = shot(&mut a, 90, 30, now, 0).join("\n");
        assert!(s.contains("[~] cli-tool #12 · #15 で対応中"), "{s}");
        assert!(
            s.contains("#15, docs#15 で対応しているかもしれません"),
            "{s}"
        );
        press(&mut a, KeyCode::Char('j'), now);
        press(&mut a, KeyCode::Char('d'), now);
        // Only the one with a pull request is left.
        let pr = a.board.prs.iter().find(|p| p.number == 12).unwrap().clone();
        assert_eq!(later::left(&pr, &a.local), (1, 0));
        let line = card_line(&pr, &a.local, now, a.labels);
        assert_eq!(
            (line.what.as_str(), line.short.as_str()),
            ("後続対応 1件（PRあり）", "PRあり")
        );
    }

    #[test]
    fn scrolling_stops_at_the_end_of_a_detail() {
        let now = text::now();
        let mut a = app(now);
        open(&mut a, 142);
        for _ in 0..50 {
            a.key(KeyEvent::from(KeyCode::Char('j')), now);
        }
        let end = shot(&mut a, 80, 14, now, 0);
        // Lines are not counted as if they were comments.
        assert!(!end.join("\n").contains('↑'));
        a.key(KeyEvent::from(KeyCode::Char('k')), now);
        assert_ne!(shot(&mut a, 80, 14, now, 0), end);
    }

    /// In the sheet the address and each comment lead to their own place.
    #[test]
    fn a_click_in_the_sheet_opens_that_comment() {
        let now = text::now();
        let mut a = app(now);
        a.key(KeyEvent::from(KeyCode::Enter), now);
        let s = shot(&mut a, 100, 30, now, 0);
        let row = |want: &str| s.iter().position(|r| r.contains(want)).unwrap() as u16;
        let note = row("src/search/filter.ts:24");
        let Some(Action::Open(url)) = a.mouse(at(CLICK, (20, note)), 0) else {
            panic!();
        };
        assert!(url.contains("/pull/142#"), "{url}");
        assert!(matches!(a.mode, Mode::Detail { .. }));
        // The board behind the sheet does not react, nor does the rest of it.
        for y in (0..30).filter(|&y| s[usize::from(y)].contains("example")) {
            for x in [0, 99] {
                assert!(a.mouse(at(CLICK, (x, y)), 0).is_none());
            }
        }
        a.mode = Mode::Help;
        shot(&mut a, 100, 30, now, 0);
        for (x, y) in (0..100).flat_map(|x| (0..30).map(move |y| (x, y))) {
            assert!(a.mouse(at(CLICK, (x, y)), 0).is_none());
        }
    }

    #[test]
    fn detail_shows_what_was_said_and_where() {
        let now = text::now();
        let mut a = app(now);
        a.key(KeyEvent::from(KeyCode::Enter), now);
        let s = shot(&mut a, 100, 30, now, 0).join("\n");
        for want in [
            "example/web-app #142",
            "search-filter → main",
            "src/search/filter.ts:24",
            "空文字のときも",
        ] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        // It stays on this pull request even when the card moves on.
        a.set_board(
            Arc::new(demo::scene(
                1,
                now,
                (*a.board).clone(),
                crate::ui_labels::choose(Some("ja")),
            )),
            now,
        );
        let s = shot(&mut a, 100, 30, now, 0).join("\n");
        assert!(s.contains("example/web-app #142"), "{s}");
    }

    #[test]
    fn trouble_is_visible_and_the_board_stays() {
        let now = text::now();
        let mut a = app(now);
        a.pulse.error = Some(a.labels.offline.to_owned());
        a.pulse.next_try_at = now + 12;
        let s = shot(&mut a, 120, 30, now, 0).join("\n");
        assert!(s.contains("GitHubに接続できません · 12秒後に再試行"), "{s}");
        assert!(s.contains("#142"));
    }
}
