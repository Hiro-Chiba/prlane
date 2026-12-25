//! Turns the state into cells. Cards are drawn last, so one on its way passes
//! over the frames and the cards at rest.

use crate::classify::Column;
use crate::digest::{SEP, people};
use crate::model::{Note, Pr};
use crate::status::card_line;
use crate::text::{self, Ts, fit, short_span, width, wrap};
use crate::ui::app::{App, LIT_SECS, Mode};
use crate::ui::motion::Spot;
use crate::ui::theme::{Depth, Tone};
use crate::view;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

const CARD_ROWS: u16 = 3;
const MIN_WIDTH: u16 = 24;
const MIN_HEIGHT: u16 = 9;
/// Four columns side by side, or two by two, or one at a time.
const FOUR_ACROSS: u16 = 76;
const TWO_ACROSS: u16 = 44;
const TWO_DOWN: u16 = 26;
const BIG_NUMBER_HEIGHT: u16 = 18;

/// Digits in a 3 by 5 grid, as in the design.
const DIGITS: [&str; 10] = [
    "111101101101111",
    "010110010010111",
    "111001111100111",
    "111001111001111",
    "101101111001001",
    "111100111001111",
    "111100111101111",
    "111001001001001",
    "111101111101111",
    "111101111001111",
];

struct Lines {
    h: &'static str,
    v: &'static str,
    corners: [&'static str; 4],
    bar: &'static str,
    dot: &'static str,
    on: &'static str,
    off: &'static str,
}

const FINE: Lines = Lines {
    h: "─",
    v: "│",
    corners: ["┌", "┐", "└", "┘"],
    bar: "▌",
    dot: "●",
    on: "✓",
    off: " ",
};
const ASCII: Lines = Lines {
    h: "-",
    v: "|",
    corners: ["+", "+", "+", "+"],
    bar: "|",
    dot: "*",
    on: "x",
    off: " ",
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
        let s = if self.ascii && s.contains(['·', '…']) {
            swapped = s.replace('·', "-").replace('…', "..");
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

    fn frame(&mut self, r: Rect, title: &str, style: Style, bold: bool) {
        let g = if self.ascii { &ASCII } else { &FINE };
        if r.width < 2 || r.height < 2 {
            return;
        }
        let (right, bottom) = (r.right() - 1, r.bottom() - 1);
        for x in r.x + 1..right {
            self.put(x, r.y, g.h, 1, style);
            self.put(x, bottom, g.h, 1, style);
        }
        for y in r.y + 1..bottom {
            self.put(r.x, y, g.v, 1, style);
            self.put(right, y, g.v, 1, style);
        }
        for ((x, y), c) in [(r.x, r.y), (right, r.y), (r.x, bottom), (right, bottom)]
            .into_iter()
            .zip(g.corners)
        {
            self.put(x, y, c, 1, style);
        }
        if r.width > 6 && !title.is_empty() {
            let s = if bold {
                style.add_modifier(Modifier::BOLD)
            } else {
                style
            };
            let t = fit(title, usize::from(r.width - 5), self.ascii);
            self.put(r.x + 1, r.y, &format!(" {t} "), r.width - 2, s);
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

/// Where the frame of each visible column goes.
struct Plan {
    lanes: Vec<(usize, Rect)>,
    big: bool,
    notice: u16,
}

fn plan(area: Rect, col: usize) -> Plan {
    let four = area.width >= FOUR_ACROSS;
    let two = !four && area.width >= TWO_ACROSS && area.height >= TWO_DOWN;
    let big = area.height >= BIG_NUMBER_HEIGHT && area.width >= TWO_ACROSS;
    let top = if big { 4 } else { 1 };
    // One row for a notice above the lanes, one for the keys below.
    let body = Rect {
        x: area.x,
        y: area.y + top + 1,
        width: area.width,
        height: area.height.saturating_sub(top + 2),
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
    }
}

pub fn draw(f: &mut Frame, app: &mut App, now: Ts, ms: u64) {
    let area = f.area();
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
    let plan = plan(area, app.col);
    header(&mut p, app, area, &plan, now);
    match &app.mode {
        Mode::Board | Mode::Hold { .. } => lanes(&mut p, app, &plan, now, ms),
        _ => {
            let body = Rect {
                y: plan.notice + 1,
                height: area.height.saturating_sub(plan.notice - area.y + 2),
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

fn header(p: &mut Pen, app: &App, area: Rect, plan: &Plan, now: Ts) {
    let (l, t, b) = (app.labels, app.theme, &app.board);
    let muted = t.fg(Tone::Muted);
    let g = if p.ascii { &ASCII } else { &FINE };
    let month = b.month_merged.to_string();
    let today = b
        .prs
        .iter()
        .filter(|p| view::merged_today(p, now) && app.cfg.scope().includes(&p.repo))
        .count();
    let today = (l.today_merged)(today);

    let (tone, state) = if let Some(e) = &app.pulse.error {
        let wait = app.pulse.next_try_at - now;
        let retry = (l.retry_in)(&short_span(wait.max(1), l));
        // Only a short reason fits here. The full one goes in the notice row.
        let s = if width(e) <= 24 {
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
    let repos = match app.cfg.exclude.len() {
        0 => l.all_repos.to_owned(),
        n => (l.excluded_count)(n),
    };

    if plan.big {
        p.put(area.x, area.y, l.month_merged, area.width, muted);
        if p.ascii {
            p.put(area.x, area.y + 1, &month, area.width, t.fg(Tone::Green));
        } else {
            big_number(p, area.x, area.y + 1, &month, t.fg(Tone::Green));
        }
        let r = area.right();
        p.right(
            r,
            area.y,
            &[(&who, Style::new()), (" ", muted), (&repos, muted)],
        );
        p.right(r, area.y + 1, &[(&today, muted)]);
        p.right(r, area.y + 2, &[(&state, t.fg(tone))]);
    } else {
        let mut x = area.x + p.put(area.x, area.y, l.month_merged, area.width, muted) + 1;
        x += p.put(
            x,
            area.y,
            &month,
            area.width,
            t.fg(Tone::Green).add_modifier(Modifier::BOLD),
        ) + 2;
        let room = (area.right()).saturating_sub(x);
        if width(&state) < room.into() {
            p.right(area.right(), area.y, &[(&state, t.fg(tone))]);
            let left = usize::from(room) - width(&state);
            if width(&today) + 2 <= left {
                p.put(x, area.y, &today, left as u16, muted);
            }
        } else {
            p.right(area.right(), area.y, &[(g.dot, t.fg(tone))]);
        }
    }

    let long = app.pulse.error.as_ref().filter(|e| width(e) > 24);
    if let Some(s) = long.or(app.pulse.warning.as_ref()) {
        let tone = if long.is_some() {
            Tone::Red
        } else {
            Tone::Yellow
        };
        p.put(area.x, plan.notice, s, area.width, t.fg(tone));
    } else if plan.lanes.len() == 1 {
        // Only one column fits, so list the others by size.
        let mut x = area.x;
        for c in Column::ALL {
            let i = c.index();
            let mut style = t.fg(t.lane(c));
            if i == app.col {
                style = style.add_modifier(Modifier::BOLD | Modifier::REVERSED);
            }
            x += p.put(
                x,
                plan.notice,
                &format!(" {} ", app.cols[i].len()),
                area.right().saturating_sub(x),
                style,
            ) + 1;
        }
    }
}

/// Two grid rows fit in one terminal row, which keeps the dots square.
fn big_number(p: &mut Pen, x: u16, y: u16, digits: &str, style: Style) {
    let mut x = x;
    for d in digits.bytes().filter(u8::is_ascii_digit) {
        let on = |row: usize, col: usize| {
            DIGITS[usize::from(d - b'0')].as_bytes().get(row * 3 + col) == Some(&b'1')
        };
        for row in 0..3 {
            for col in 0..3 {
                let c = match (on(row * 2, col), on(row * 2 + 1, col)) {
                    (true, true) => "█",
                    (true, false) => "▀",
                    (false, true) => "▄",
                    (false, false) => continue,
                };
                p.put(x + col as u16, y + row as u16, c, 1, style);
            }
        }
        x += 4;
    }
}

fn lanes(p: &mut Pen, app: &mut App, plan: &Plan, now: Ts, ms: u64) {
    let gap = u16::from(!app.cfg.compact);
    let step = CARD_ROWS + gap;
    let mut places: Vec<(usize, Rect)> = Vec::new();
    for &(c, r) in &plan.lanes {
        let column = Column::ALL[c];
        let style = app.theme.fg(app.theme.lane(column));
        let total = app.cols[c].len();
        let count = if column == Column::Merged {
            // Yesterday's leftovers are on the lane but are not "today".
            app.cols[c]
                .iter()
                .filter(|&&i| view::merged_today(&app.board.prs[i], now))
                .count()
        } else {
            total
        };
        let title = format!("{} {count}", app.labels.columns[c]);
        p.frame(r, &title, style, c == app.col);
        let inner = Rect {
            x: r.x + 1,
            y: r.y + 1,
            width: r.width.saturating_sub(2),
            height: r.height.saturating_sub(2),
        };
        if total == 0 {
            p.put(
                inner.x + 1,
                inner.y,
                app.labels.empty_column,
                inner.width.saturating_sub(1),
                app.theme.fg(Tone::Muted),
            );
            continue;
        }
        let room = usize::from((inner.height + gap) / step).max(1);
        let row = app.row(c);
        let top = &mut app.scroll[c];
        *top = (*top).min(total.saturating_sub(room)).min(row);
        if row >= *top + room {
            *top = row + 1 - room;
        }
        let top = *top;
        for (n, &i) in app.cols[c].iter().skip(top).take(room).enumerate() {
            let rect = Rect {
                y: inner.y + n as u16 * step,
                height: CARD_ROWS.min(inner.height),
                ..inner
            };
            places.push((i, rect));
        }
        let hidden = total.saturating_sub(top + room);
        if hidden > 0 && r.width > 12 {
            let s = format!(" {} ", (app.labels.more_below)(hidden));
            p.right(r.right() - 2, r.bottom() - 1, &[(&s, style)]);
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
    app.motion.aim(&targets, ms, slide);

    let mut on_the_way = Vec::new();
    for (i, r) in &places {
        let pr = &app.board.prs[*i];
        let (spot, moving) = app
            .motion
            .spot(&pr.id, ms)
            .unwrap_or((Spot { x: 0, y: 0 }, false));
        let r = Rect {
            x: spot.x.max(0) as u16,
            y: spot.y.max(0) as u16,
            ..*r
        };
        if moving {
            on_the_way.push((pr, r));
        } else {
            card(p, app, pr, r, false, now);
        }
    }
    // The card that changed columns goes on top of those making room.
    on_the_way.sort_by_key(|(pr, _)| pr.moved_at);
    for (pr, r) in on_the_way {
        card(p, app, pr, r, true, now);
    }
}

fn card(p: &mut Pen, app: &App, pr: &Pr, r: Rect, moving: bool, now: Ts) {
    let r = r.intersection(p.buf.area);
    let Some(column) = pr.column else { return };
    let t = app.theme;
    let tone = t.fg(t.lane(column));
    let g = if p.ascii { &ASCII } else { &FINE };
    let lit = pr.moved_at + LIT_SECS > now;
    let chosen = matches!(app.mode, Mode::Board | Mode::Hold { .. })
        && app.col == column.index()
        && app.chosen[app.col].as_ref() == Some(&pr.id);
    if moving || lit {
        p.clear(r);
    }
    let base = if lit { t.lit() } else { Style::new() };
    let text = r.width.saturating_sub(2);
    if lit && t.depth != Depth::None {
        for y in r.top()..r.bottom() {
            p.put(
                r.x + 1,
                y,
                &" ".repeat((r.width - 1).into()),
                r.width - 1,
                base,
            );
        }
    }
    for y in r.top()..r.bottom() {
        p.put(r.x, y, g.bar, 1, tone);
    }
    let on = |s: Style| base.patch(s);
    let rows = [
        (pr.repo_name().to_owned(), on(t.fg(Tone::Muted))),
        (
            format!("#{} {}", pr.number, pr.title),
            if chosen { t.chosen() } else { base },
        ),
    ];
    for (n, (s, style)) in rows.iter().enumerate() {
        if (n as u16) < r.height {
            p.put(r.x + 2, r.y + n as u16, s, text, *style);
        }
    }
    if r.height >= CARD_ROWS {
        // The wait is what the order is based on, so it is never cut off.
        let line = card_line(pr, &app.local, now, app.labels);
        let y = r.y + 2;
        match &line.wait {
            Some(w) if width(w) + 6 <= text.into() => {
                let tail = format!("{SEP}{w}");
                let room = text - width(&tail) as u16;
                let used = p.put(r.x + 2, y, &line.what, room, on(tone));
                p.put(r.x + 2 + used, y, &tail, text - used, on(tone));
            }
            _ => {
                p.put(r.x + 2, y, &line.what, text, on(tone));
            }
        }
    }
}

fn footer(p: &mut Pen, app: &App, area: Rect, now: Ts) {
    let y = area.bottom() - 1;
    let l = app.labels;
    let key = app.theme.fg(Tone::Green);
    let muted = app.theme.fg(Tone::Muted);
    let keys = match &app.mode {
        Mode::Hold { text, .. } => {
            let mut x = area.x + p.put(area.x, y, l.hold_prompt, area.width, key) + 2;
            x += p.put(x, y, text, area.right().saturating_sub(x), Style::new()) + 3;
            let room = area.right().saturating_sub(x);
            p.keys(x, y, room, l.hold_footer, key);
            return;
        }
        Mode::Detail { .. } => l.detail_footer,
        Mode::Repos { .. } => l.repos_footer,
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

/// Help, one pull request, or the list of repositories, in place of the lanes.
fn sheet(p: &mut Pen, app: &App, r: Rect, now: Ts) {
    let (l, t) = (app.labels, app.theme);
    let plain = Style::new();
    let muted = t.fg(Tone::Muted);
    let inner = r.width.saturating_sub(4);
    let mut lines: Vec<Styled> = Vec::new();
    let mut top = 0;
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
        Mode::Repos { list, at } => {
            let g = if p.ascii { &ASCII } else { &FINE };
            for (i, repo) in list.iter().enumerate() {
                let out = !app.cfg.scope().includes(repo);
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
        Mode::Detail { id, top: scroll } => {
            let Some(pr) = app.find(id) else { return };
            lines = detail(app, pr, inner.into(), now);
            let page = usize::from(r.height.saturating_sub(2));
            top = (*scroll).min(lines.len().saturating_sub(page));
            let tone = pr.column.map_or(Tone::Muted, |c| t.lane(c));
            (format!("{} #{}", pr.repo, pr.number), tone)
        }
        _ => return,
    };
    p.frame(r, &title, t.fg(tone), true);
    let rows = r.height.saturating_sub(2).into();
    for (n, line) in lines.iter().skip(top).take(rows).enumerate() {
        let mut x = r.x + 2;
        let right = r.right().saturating_sub(2);
        for (s, style) in line {
            x += p.put(x, r.y + 1 + n as u16, s, right.saturating_sub(x), *style);
        }
    }
}

fn detail(app: &App, pr: &Pr, w: usize, now: Ts) -> Vec<Styled> {
    let (l, t) = (app.labels, app.theme);
    let plain = Style::new();
    let muted = t.fg(Tone::Muted);
    let mut out: Vec<Styled> = Vec::new();
    for s in wrap(&pr.title, w) {
        out.push(vec![(s, plain.add_modifier(Modifier::BOLD))]);
    }
    out.push(vec![(pr.url.clone(), muted)]);
    out.push(vec![]);
    let field = |out: &mut Vec<Styled>, name: &str, value: String, style: Style| {
        let indent = 14.min(w / 2);
        for (n, s) in wrap(&value, w.saturating_sub(indent))
            .into_iter()
            .enumerate()
        {
            let head = if n == 0 { name } else { "" };
            let head = fit(head, indent - 1, t.ascii);
            let pad = " ".repeat(indent - width(&head));
            out.push(vec![(head + &pad, muted), (s, style)]);
        }
    };
    let tone = pr.column.map_or(Tone::Muted, |c| t.lane(c));
    let line = card_line(pr, &app.local, now, l).joined(SEP);
    field(&mut out, l.detail_state, line, t.fg(tone));
    let arrow = if t.ascii { "->" } else { "→" };
    let branch = format!("{} {arrow} {}", pr.branch, pr.base);
    field(&mut out, l.detail_branch, branch, plain);
    let Some(d) = &pr.detail else { return out };
    let mut name = l.detail_reviewers;
    for (who, state) in [
        (&d.blockers, l.review_changes),
        (&d.approvals, l.review_approved),
        (&d.pending, l.review_pending),
    ] {
        for w in who {
            let one = people(std::slice::from_ref(w), l);
            let age =
                w.at.map(|at| format!("{SEP}{}", text::span(now - at, l)))
                    .unwrap_or_default();
            field(&mut out, name, format!("{one}  {state}{age}"), plain);
            name = "";
        }
    }
    let mut name = l.detail_checks;
    for c in &pr.failed_checks {
        field(&mut out, name, c.name.clone(), t.fg(Tone::Red));
        name = "";
    }
    let section = |out: &mut Vec<Styled>, title: &str| {
        out.push(vec![]);
        out.push(vec![(title.to_owned(), t.fg(Tone::Yellow))]);
    };
    let notes: Vec<&Note> = d.threads.iter().chain(&d.comments).collect();
    if !notes.is_empty() {
        section(&mut out, l.detail_threads);
    }
    for n in notes {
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
        out.push(vec![(
            format!("{head}{SEP}{}", text::span(now - n.at, l)),
            muted,
        )]);
        for s in wrap(&n.excerpt, w.saturating_sub(2)) {
            out.push(vec![(format!("  {s}"), plain)]);
        }
    }
    if !d.followups.is_empty() {
        section(&mut out, l.detail_followups);
        for f in &d.followups {
            out.push(vec![(f.author.clone(), muted)]);
            for s in wrap(&f.excerpt, w.saturating_sub(2)) {
                out.push(vec![(format!("  {s}"), plain)]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::app::tests::app;
    use crate::ui::motion::LENGTH_MS;
    use crate::{demo, ui_labels};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent};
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
            "今月のマージ",
            "@you 全リポジトリ",
            "今日 2 本",
            "● たった今 更新",
            "┌ 私の作業待ち 3 ",
            "┌ レビュー待ち 2 ",
            "┌ マージできる 2 ",
            "┌ マージ済み 今日 2 ",
            "#142 検索の絞り込み",
            "指摘 2件 · 5時間",
            "CI失敗 unit-test · 2時間",
            "mikaさん · 1日",
            "承認・CI成功 · 3時間",
            "別PRの宿題 1件",
            "hjkl 移動  enter 詳細",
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
                    for key in [' ', '?', 'x', 'e', 'x'] {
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
                    };
                    shot(&mut a, w, h, now, 0);
                    a.mode = Mode::Hold {
                        id: String::new(),
                        text: "理由".repeat(30),
                    };
                    shot(&mut a, w, h, now, 0);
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
    fn narrow_terminals_get_fewer_lanes() {
        let now = text::now();
        let lanes = |w, h| plan(Rect::new(0, 0, w, h), 0).lanes.len();
        assert_eq!(
            (lanes(80, 24), lanes(60, 40), lanes(60, 20), lanes(30, 40)),
            (4, 4, 1, 1)
        );
        let s = shot(&mut app(now), 40, 20, now, 0).join("\n");
        assert!(
            s.contains("私の作業待ち 3") && !s.contains("レビュー待ち 2"),
            "{s}"
        );
    }

    #[test]
    fn a_moved_card_slides_over_and_lands() {
        let now = text::now();
        let mut a = app(now);
        shot(&mut a, 120, 30, now, 0);
        a.set_board(Arc::new(demo::scene(1, now, (*a.board).clone())), now);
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
        a.set_board(Arc::new(demo::scene(1, now, (*a.board).clone())), now);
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
        a.set_board(Arc::new(demo::scene(1, now, (*a.board).clone())), now);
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

    #[test]
    fn long_lanes_scroll_with_the_choice() {
        let now = text::now();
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
        assert!(
            shot(&mut a, 120, 30, now, 0)
                .join("\n")
                .contains("あと38件")
        );
        a.key(KeyEvent::from(KeyCode::Char('G')), now);
        let s = shot(&mut a, 120, 30, now, 0).join("\n");
        assert!(s.contains("#33 ") && !s.contains("#142"), "{s}");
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
        a.set_board(Arc::new(demo::scene(1, now, (*a.board).clone())), now);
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
        assert!(s.contains("通信できません · 12秒後に再試行"), "{s}");
        assert!(s.contains("#142"));
    }
}
