//! What the screen knows and how keys change it. No drawing, no terminal.

use crate::classify::Column;
use crate::config::{Config, Density, Scope};
use crate::conflicts::{Problem, Report};
use crate::files::{Hold, Local};
use crate::later::{self, Edit, Entry, Standing};
use crate::model::{Board, Pr, Pulse};
use crate::query::DETAIL_MAX;
use crate::talk::Talk;
use crate::text::Ts;
use crate::ui::motion::Motion;
use crate::ui::number::Number;
use crate::ui::theme::NUMBER_GREEN;
use crate::ui::theme::Theme;
use crate::ui_labels::Labels;
use crate::view::{self, Columns};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use std::sync::Arc;

/// How long a card that changed columns stays lit.
pub const LIT_SECS: i64 = 8;
const MESSAGE_SECS: i64 = 8;
/// The corner says that news is late no sooner than this.
const MIN_LATE_SECS: i64 = 15;
/// Trackpads send a flood of wheel events. One card per this time is brisk
/// and still easy to follow.
const WHEEL_MS: u64 = 45;
const MAX_HOLD_CHARS: usize = 60;

#[derive(Debug, PartialEq)]
pub enum Mode {
    Board,
    /// One pull request, however it moves meanwhile, and the lines scrolled
    /// past.
    Detail {
        id: String,
        top: usize,
        /// The comment or failed check that was gone to, which `o` opens.
        at: Option<usize>,
    },
    Help,
    /// All follow-ups, and which one is chosen.
    Followups {
        at: usize,
        /// Their ids as they were listed at first. They keep their places while
        /// the list is open, so that `d` twice is about the same one.
        order: Vec<String>,
    },
    /// Conflicts between branches, scrolled down to this line.
    Conflicts {
        top: usize,
    },
    Repos {
        list: Vec<String>,
        at: usize,
    },
    /// Typing a reason for this pull request.
    Hold {
        id: String,
        text: String,
    },
}

/// What a place on the screen stands for. Later ones lie on top.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Lane(usize),
    Card(String),
    /// Opens this pull request, or a comment on it.
    Open(String, Option<String>),
    /// Switches between all repositories and those of organizations.
    Repositories,
}

/// A place in the details that `n` goes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Anchor {
    pub line: usize,
    /// What `o` opens there.
    pub url: Option<String>,
    /// The id of the follow-up that begins there.
    pub followup: Option<String>,
}

/// Work that reaches outside the screen, done by the event loop.
#[derive(Debug, PartialEq)]
pub enum Action {
    Quit,
    Suspend,
    Open(String),
    Refresh,
    /// Change this in the saved settings and tell the fetching process.
    SaveConfig(ConfigEdit),
    EditLocal(LocalEdit),
    /// Look for conflicts between branches, which takes a moment.
    FindConflicts,
}

/// One change to the settings. The file may hold changes made elsewhere, so
/// it is never replaced as a whole.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigEdit {
    Exclude(String),
    Include(String),
    Density(Density),
    OrganizationsOnly(bool),
}

impl ConfigEdit {
    pub fn apply(&self, c: &mut Config) {
        match self {
            ConfigEdit::Exclude(repo) => c.exclude(repo),
            ConfigEdit::Include(repo) => c.include(repo),
            ConfigEdit::Density(d) => c.density = *d,
            ConfigEdit::OrganizationsOnly(on) => c.organizations_only = *on,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LocalEdit {
    Hold(String, Option<Hold>),
    Followups(Edit),
}

impl LocalEdit {
    pub fn apply(self, l: &mut Local) {
        match self {
            LocalEdit::Hold(id, Some(h)) => {
                l.holds.insert(id, h);
            }
            LocalEdit::Hold(id, None) => {
                l.holds.remove(&id);
            }
            LocalEdit::Followups(e) => e.apply(l),
        }
    }
}

#[derive(Debug)]
pub struct App {
    pub board: Arc<Board>,
    pub pulse: Pulse,
    /// What was read before this window opened may be far behind.
    pub opened_at: Ts,
    /// More comes in than one answer holds, so the board arrives in parts.
    filling: bool,
    pub local: Local,
    pub cfg: Config,
    pub labels: &'static Labels,
    pub theme: Theme,
    pub cols: Columns,
    pub col: usize,
    /// The chosen card of each column, and where it was, in case it leaves.
    pub chosen: [Option<String>; 4],
    row: [usize; 4],
    /// Lanes in which somebody chose a card or used one.
    touched: [bool; 4],
    pub scroll: [usize; 4],
    /// Whole cards that fit into each lane, and where everything is. Both as
    /// last drawn.
    pub room: [usize; 4],
    pub hits: Vec<(Rect, Hit)>,
    wheeled_at: u64,
    pub mode: Mode,
    pub message: Option<(String, Ts)>,
    pub motion: Motion,
    pub number: Number,
    /// How many are open, beside the merged ones.
    pub open: Number,
    /// Whether this window is the one in use. Terminals that do not tell
    /// leave it at yes.
    pub focused: bool,
    /// The next layout may slide cards, because the data changed.
    pub slide: bool,
    last_excluded: Option<String>,
    /// The conversation of the open details, by id. `None` inside when there is
    /// none to read.
    pub talk: Option<(String, Option<Talk>)>,
    /// Where each comment begins in the details, and how many lines fit.
    pub anchors: Vec<Anchor>,
    pub page: usize,
    /// What was found between branches. Nothing until git is done.
    pub conflicts: Option<Result<Report, Problem>>,
    finding: bool,
}

impl App {
    pub fn new(cfg: Config, theme: Theme, local: Local) -> App {
        App {
            board: Arc::default(),
            pulse: Pulse::default(),
            opened_at: 0,
            filling: false,
            local,
            labels: cfg.labels(),
            cfg,
            theme,
            cols: Columns::default(),
            col: 0,
            chosen: Default::default(),
            row: [0; 4],
            touched: [false; 4],
            scroll: [0; 4],
            room: [1; 4],
            hits: Vec::new(),
            wheeled_at: 0,
            mode: Mode::Board,
            message: None,
            motion: Motion::default(),
            number: Number::default(),
            open: Number::plain(NUMBER_GREEN),
            focused: true,
            slide: false,
            last_excluded: None,
            talk: None,
            anchors: Vec::new(),
            conflicts: None,
            finding: false,
            page: 1,
        }
    }

    pub fn set_board(&mut self, b: Arc<Board>, now: Ts) {
        let up_to_date = self.is_up_to_date(&b, now);
        if !up_to_date {
            // What waited longest may come last, and belongs in view.
            self.show_tops();
        }
        let before = self.scope().owners;
        let chosen = self.chosen_followup();
        self.board = b;
        self.stay_at_followup(chosen);
        self.switched(&before);
        // The conversation may have gone on.
        self.talk = None;
        self.arrange(now);
        self.slide = self.cfg.animation && up_to_date;
        if let Mode::Detail { id, .. } = &self.mode
            && self.find(id).is_none()
        {
            self.mode = Mode::Board;
        }
    }

    pub fn scope(&self) -> Scope {
        self.cfg.scope(self.board.organizations.as_deref())
    }

    /// Lanes in which nobody chose a card begin at their top.
    fn show_tops(&mut self) {
        for c in (0..4).filter(|&c| !self.touched[c]) {
            (self.row[c], self.chosen[c]) = (0, None);
        }
    }

    /// Other organizations, or all repositories again, make another board.
    /// Nothing changed on GitHub, so it is there at once, without a slide.
    fn switched(&mut self, before: &Option<Vec<String>>) {
        if self.scope().owners != *before {
            self.show_tops();
            self.motion.forget();
        }
    }

    /// Slides show what changed. While the board catches up, after the start
    /// or a long sleep, they would show the order of the answers.
    fn is_up_to_date(&mut self, b: &Board, now: Ts) -> bool {
        let parts = self.filling || b.loading > DETAIL_MAX;
        self.filling = parts && b.loading > 0;
        !parts && self.pulse.fetched_at >= self.opened_at && self.is_fresh(now)
    }

    /// Takes over settings that were changed elsewhere, or saved here.
    pub fn set_config(&mut self, cfg: Config, now: Ts) {
        if cfg == self.cfg {
            return;
        }
        self.labels = cfg.labels();
        self.theme.ascii = cfg.ascii;
        let before = self.scope().owners;
        self.cfg = cfg;
        self.switched(&before);
        self.arrange(now);
        self.slide = self.cfg.animation;
    }

    /// Takes over notes made in another window.
    pub fn set_local(&mut self, local: Local, now: Ts) {
        if local != self.local {
            let chosen = self.chosen_followup();
            self.local = local;
            self.stay_at_followup(chosen);
            self.arrange(now);
            self.slide = self.cfg.animation;
        }
    }

    /// Reads the conversation of the open details when it is new, and lets go
    /// of it when they are closed.
    pub fn sync_talk(&mut self, read: impl FnOnce(&Pr) -> Option<Talk>) {
        let Mode::Detail { id, .. } = &self.mode else {
            self.talk = None;
            return;
        };
        let Some(pr) = self.find(id) else { return };
        if self.talk.as_ref().is_none_or(|(id, _)| *id != pr.id) {
            self.talk = Some((pr.id.clone(), read(pr)));
        }
    }

    fn save(&mut self, edit: ConfigEdit, now: Ts) -> Option<Action> {
        let before = self.scope().owners;
        edit.apply(&mut self.cfg);
        self.switched(&before);
        self.arrange(now);
        self.slide = self.cfg.animation;
        Some(Action::SaveConfig(edit))
    }

    /// Sorts the cards again and keeps the choice on the same card, or on the
    /// one that took its place.
    pub fn arrange(&mut self, now: Ts) {
        let scope = self.scope();
        self.cols = view::columns(&self.board, &self.local, now);
        for c in 0..4 {
            self.cols[c].retain(|&i| scope.includes(&self.board.prs[i].repo));
            let ids: Vec<&str> = self.cols[c]
                .iter()
                .map(|&i| self.board.prs[i].id.as_str())
                .collect();
            let row = self.chosen[c]
                .as_ref()
                .and_then(|id| ids.iter().position(|i| i == id))
                .unwrap_or_else(|| self.row[c].min(ids.len().saturating_sub(1)));
            self.row[c] = row;
            self.chosen[c] = ids.get(row).map(|s| (*s).to_owned());
        }
    }

    /// Cards in the lanes of open pull requests. `None` while they come in
    /// parts, since a number that counts them up tells nothing.
    pub fn open_count(&self) -> Option<usize> {
        let open = (0..4).filter(|&c| c != Column::Merged.index());
        let known = !self.board.viewer.is_empty() && !self.filling;
        known.then(|| open.map(|c| self.cols[c].len()).sum())
    }

    /// How many of them are drafts.
    pub fn draft_count(&self) -> usize {
        let open = (0..4).filter(|&c| c != Column::Merged.index());
        let cards = open.flat_map(|c| &self.cols[c]);
        cards.filter(|&&i| self.board.prs[i].draft).count()
    }

    pub fn row(&self, col: usize) -> usize {
        self.row[col]
    }

    pub fn current(&self) -> Option<&Pr> {
        let i = *self.cols[self.col].get(self.row[self.col])?;
        self.board.prs.get(i)
    }

    pub fn find(&self, id: &str) -> Option<&Pr> {
        self.board.prs.iter().find(|p| p.id == id)
    }

    pub fn say(&mut self, text: String, now: Ts) {
        self.message = Some((text, now + MESSAGE_SECS));
    }

    /// When the screen has to change by itself, without news or keys.
    pub fn next_change(&self, now: Ts) -> Ts {
        let mut at = now - now.rem_euclid(60) + 60;
        if let Some((_, end)) = &self.message {
            at = at.min(*end);
        }
        for p in &self.board.prs {
            if p.moved_at + LIT_SECS > now {
                at = at.min(p.moved_at + LIT_SECS);
            }
        }
        // Ages and countdowns in the corner move faster when news is late.
        if self.pulse.error.is_some() || !self.is_fresh(now) {
            at = at.min(now + 1);
        }
        at.max(now + 1)
    }

    /// How long the frame drawn at `ms` may stay, while something moves.
    pub fn frame_ms(&self, ms: u64) -> Option<u64> {
        let next = [
            self.motion.next_step(ms),
            self.number.frame_ms(ms),
            self.open.frame_ms(ms),
        ];
        next.into_iter().flatten().min()
    }

    pub fn is_fresh(&self, now: Ts) -> bool {
        self.pulse.fetched_at > 0
            && now - self.pulse.fetched_at <= self.pulse.late_after(MIN_LATE_SECS)
    }

    pub fn tick(&mut self, now: Ts) {
        if self.message.as_ref().is_some_and(|(_, end)| *end <= now) {
            self.message = None;
        }
    }

    pub fn key(&mut self, k: KeyEvent, now: Ts) -> Option<Action> {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            return match k.code {
                KeyCode::Char('c') => Some(Action::Quit),
                KeyCode::Char('z') => Some(Action::Suspend),
                _ => None,
            };
        }
        match &mut self.mode {
            Mode::Hold { id, text } => match k.code {
                KeyCode::Esc => {
                    self.mode = Mode::Board;
                    None
                }
                KeyCode::Enter => {
                    let edit = LocalEdit::Hold(
                        std::mem::take(id),
                        Some(Hold {
                            reason: crate::text::clean(text),
                            at: now,
                        }),
                    );
                    self.mode = Mode::Board;
                    Some(Action::EditLocal(edit))
                }
                KeyCode::Backspace => {
                    text.pop();
                    None
                }
                KeyCode::Char(c) if text.chars().count() < MAX_HOLD_CHARS => {
                    text.push(c);
                    None
                }
                _ => None,
            },
            Mode::Help => {
                self.mode = Mode::Board;
                None
            }
            Mode::Followups { at, .. } => {
                let at = *at;
                self.followups_key(k.code, at, now)
            }
            Mode::Conflicts { top } => {
                match k.code {
                    // Never beyond the end, which the next frame knows.
                    KeyCode::Char('j') | KeyCode::Down => *top += 1,
                    KeyCode::Char('k') | KeyCode::Up => *top = top.saturating_sub(1),
                    KeyCode::Char(' ') | KeyCode::PageDown => *top += self.page.max(1),
                    KeyCode::PageUp => *top = top.saturating_sub(self.page.max(1)),
                    KeyCode::Char('g') | KeyCode::Home => *top = 0,
                    KeyCode::Char('G') | KeyCode::End => *top = usize::MAX / 2,
                    KeyCode::Char('r') => return self.find_conflicts(),
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'b') => {
                        self.mode = Mode::Board;
                    }
                    _ => {}
                }
                None
            }
            Mode::Repos { list, at } => match k.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    *at = (*at + 1).min(list.len().saturating_sub(1));
                    None
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    *at = at.saturating_sub(1);
                    None
                }
                KeyCode::Char(' ' | 'x') | KeyCode::Enter => {
                    let repo = list.get(*at)?.clone();
                    let edit = if self.cfg.excludes(&repo) {
                        ConfigEdit::Include(repo)
                    } else {
                        ConfigEdit::Exclude(repo)
                    };
                    self.save(edit, now)
                }
                KeyCode::Esc | KeyCode::Char('q' | 'e') => {
                    self.mode = Mode::Board;
                    None
                }
                _ => None,
            },
            Mode::Detail { id, top, at } => match k.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    (*top, *at) = (top.saturating_add(1), None);
                    None
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    (*top, *at) = (top.saturating_sub(1), None);
                    None
                }
                // One line stays, to find the place again.
                KeyCode::Char(' ') | KeyCode::PageDown => {
                    let page = self.page.saturating_sub(1).max(1);
                    (*top, *at) = (top.saturating_add(page), None);
                    None
                }
                KeyCode::Char('b') | KeyCode::PageUp => {
                    let page = self.page.saturating_sub(1).max(1);
                    (*top, *at) = (top.saturating_sub(page), None);
                    None
                }
                KeyCode::Char('g') | KeyCode::Home => {
                    (*top, *at) = (0, None);
                    None
                }
                KeyCode::Char('G') | KeyCode::End => {
                    (*top, *at) = (usize::MAX, None);
                    None
                }
                KeyCode::Char('n') => {
                    let next = match *at {
                        Some(i) => Some(i + 1),
                        None if *top == 0 => Some(0),
                        None => self.anchors.iter().position(|a| a.line > *top),
                    };
                    if let Some((i, a)) = next.and_then(|i| Some((i, self.anchors.get(i)?))) {
                        (*top, *at) = (a.line, Some(i));
                    }
                    None
                }
                KeyCode::Char('N') => {
                    let before = match *at {
                        Some(i) => i.checked_sub(1),
                        None => self.anchors.iter().rposition(|a| a.line < *top),
                    };
                    *top = before.map_or(0, |i| self.anchors[i].line);
                    *at = before;
                    None
                }
                KeyCode::Char('o') => {
                    let chosen = at.and_then(|i| self.anchors.get(i)?.url.clone());
                    let pr = self.board.prs.iter().find(|p| p.id == *id);
                    chosen.or(pr.map(|p| p.url.clone())).map(Action::Open)
                }
                KeyCode::Char('l') | KeyCode::Right => {
                    let id = id.clone();
                    self.turn_to(&id, 1);
                    None
                }
                KeyCode::Char('h') | KeyCode::Left => {
                    let id = id.clone();
                    self.turn_to(&id, -1);
                    None
                }
                KeyCode::Char('d') => {
                    let id = id.clone();
                    let one = at.and_then(|i| self.anchors.get(i)?.followup.clone());
                    self.toggle_followups(&id, one, now)
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                    self.mode = Mode::Board;
                    None
                }
                _ => None,
            },
            Mode::Board => self.board_key(k.code, now),
        }
    }

    fn board_key(&mut self, code: KeyCode, now: Ts) -> Option<Action> {
        let l = self.labels;
        if matches!(code, KeyCode::Enter | KeyCode::Char('o' | 'p' | 'd')) {
            self.touched[self.col] = true;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Action::Quit),
            KeyCode::Char('h') | KeyCode::Left => self.col = self.col.saturating_sub(1),
            KeyCode::Char('l') | KeyCode::Right => self.col = (self.col + 1).min(3),
            KeyCode::Tab => self.col = (self.col + 1) % 4,
            KeyCode::BackTab => self.col = (self.col + 3) % 4,
            KeyCode::Char(c @ '1'..='4') => self.col = c as usize - '1' as usize,
            KeyCode::Char('j') | KeyCode::Down => self.go(self.row[self.col] + 1),
            KeyCode::Char('k') | KeyCode::Up => self.go(self.row[self.col].saturating_sub(1)),
            KeyCode::Char('g') | KeyCode::Home => self.go(0),
            KeyCode::Char('G') | KeyCode::End => self.go(usize::MAX),
            KeyCode::Enter => {
                let id = self.current()?.id.clone();
                self.mode = Mode::Detail {
                    id,
                    top: 0,
                    at: None,
                };
            }
            KeyCode::Char('?') => self.mode = Mode::Help,
            KeyCode::Char('f') => {
                let all = self.followups();
                let order = all.iter().map(|e| e.what.id.clone()).collect();
                self.mode = Mode::Followups { at: 0, order };
            }
            KeyCode::Char('b') => {
                self.mode = Mode::Conflicts { top: 0 };
                return self.find_conflicts();
            }
            KeyCode::Char('o') => return self.current().map(|p| Action::Open(p.url.clone())),
            KeyCode::Char('r') => {
                self.say(l.refreshing.to_owned(), now);
                return Some(Action::Refresh);
            }
            KeyCode::Char('c') => {
                let next = self.cfg.density.next();
                self.say(l.density[next as usize].to_owned(), now);
                return self.save(ConfigEdit::Density(next), now);
            }
            KeyCode::Char('a') => return self.toggle_organizations(now),
            KeyCode::Char('x') => {
                let repo = self.current()?.repo.clone();
                self.say((l.excluded)(&repo), now);
                self.last_excluded = Some(repo.clone());
                return self.save(ConfigEdit::Exclude(repo), now);
            }
            KeyCode::Char('u') => {
                let repo = self.last_excluded.take()?;
                self.say((l.included)(&repo), now);
                return self.save(ConfigEdit::Include(repo), now);
            }
            KeyCode::Char('e') => {
                let mut list: Vec<String> = self
                    .board
                    .prs
                    .iter()
                    .map(|p| p.repo.clone())
                    .chain(self.cfg.exclude.iter().cloned())
                    .collect();
                list.sort_by_key(|r| r.to_lowercase());
                list.dedup_by_key(|r| r.to_lowercase());
                self.mode = Mode::Repos { list, at: 0 };
            }
            KeyCode::Char('p') => {
                let pr = self.current()?;
                let (id, label) = (pr.id.clone(), pr.label());
                if pr.state != crate::classify::PrState::Open {
                    return None;
                }
                if self.local.holds.contains_key(&id) {
                    self.say((l.hold_off)(&label), now);
                    return Some(Action::EditLocal(LocalEdit::Hold(id, None)));
                }
                self.mode = Mode::Hold {
                    id,
                    text: String::new(),
                };
            }
            KeyCode::Char('d') => {
                let id = self.current()?.id.clone();
                return self.toggle_followups(&id, None, now);
            }
            _ => {}
        }
        None
    }

    fn toggle_organizations(&mut self, now: Ts) -> Option<Action> {
        let l = self.labels;
        let on = !self.cfg.organizations_only;
        if on && self.board.organizations.as_ref().is_some_and(Vec::is_empty) {
            self.say(l.no_organizations.to_owned(), now);
            return None;
        }
        let message = if on {
            l.organizations_on
        } else {
            l.organizations_off
        };
        self.say(message.to_owned(), now);
        self.save(ConfigEdit::OrganizationsOnly(on), now)
    }

    /// All follow-ups on the board, in the order in which they are listed.
    /// While the list is open, new ones come last.
    pub fn followups(&self) -> Vec<Entry<'_>> {
        let scope = self.scope();
        let shown = self.board.prs.iter().filter(|p| scope.includes(&p.repo));
        let mut all = later::list(shown, &self.local);
        if let Mode::Followups { order, .. } = &self.mode {
            all.sort_by_key(|e| {
                let place = order.iter().position(|id| *id == e.what.id);
                place.unwrap_or(order.len())
            });
        }
        all
    }

    fn go_to_followup(&mut self, to: usize) {
        let last = self.followups().len().saturating_sub(1);
        if let Mode::Followups { at, .. } = &mut self.mode {
            *at = to.min(last);
        }
    }

    fn chosen_followup(&self) -> Option<String> {
        let Mode::Followups { at, .. } = &self.mode else {
            return None;
        };
        Some(self.followups().get(*at)?.what.id.clone())
    }

    /// Goes on with the same one after the list has changed.
    fn stay_at_followup(&mut self, chosen: Option<String>) {
        let Mode::Followups { at, .. } = &self.mode else {
            return;
        };
        let at = *at;
        let all = self.followups();
        let same = all.iter().position(|e| Some(&e.what.id) == chosen.as_ref());
        self.go_to_followup(same.unwrap_or(at));
    }

    fn followups_key(&mut self, code: KeyCode, at: usize, now: Ts) -> Option<Action> {
        match code {
            KeyCode::Char('j') | KeyCode::Down => self.go_to_followup(at + 1),
            KeyCode::Char('k') | KeyCode::Up => self.go_to_followup(at.saturating_sub(1)),
            KeyCode::Char('g') | KeyCode::Home => self.go_to_followup(0),
            KeyCode::Char('G') | KeyCode::End => self.go_to_followup(usize::MAX),
            KeyCode::Esc | KeyCode::Char('q' | 'f') => self.mode = Mode::Board,
            KeyCode::Char('o') => {
                let url = self.followups().get(at)?.what.url.clone();
                return Some(Action::Open(url));
            }
            KeyCode::Enter => {
                let id = self.followups().get(at)?.pr.id.clone();
                self.mode = Mode::Detail {
                    id,
                    top: 0,
                    at: None,
                };
            }
            KeyCode::Char('d') => {
                let all = self.followups();
                let e = all.get(at)?;
                let (pr, one) = (e.pr.id.clone(), e.what.id.clone());
                return self.toggle_followups(&pr, Some(one), now);
            }
            _ => {}
        }
        None
    }

    /// Marks them as done, or takes that back. Without `one`, all of them.
    fn toggle_followups(&mut self, id: &str, one: Option<String>, now: Ts) -> Option<Action> {
        let l = self.labels;
        let pr = self.find(id)?;
        let all = later::all(pr);
        let label = pr.label();
        if all.is_empty() {
            self.say(l.no_followups.to_owned(), now);
            return None;
        }
        let mut edit = Edit::of_all(pr, &self.local, now);
        if let Some(id) = &one {
            let chosen = all.iter().find(|f| f.id == *id)?;
            edit.done = later::standing(pr, chosen, &self.local) != Standing::Done;
            edit.ids = vec![id.clone()];
        }
        let done = edit.done;
        let message = match (one.is_some() && all.len() > 1, done) {
            (true, true) => l.one_followup_done,
            (true, false) => l.one_followup_undone,
            (false, true) => l.followup_done,
            (false, false) => l.followup_undone,
        };
        self.say(message(&label), now);
        Some(Action::EditLocal(LocalEdit::Followups(edit)))
    }

    /// Not a second time while git is still at it.
    fn find_conflicts(&mut self) -> Option<Action> {
        if std::mem::replace(&mut self.finding, true) {
            return None;
        }
        self.conflicts = None;
        Some(Action::FindConflicts)
    }

    pub fn set_conflicts(&mut self, found: Result<Report, Problem>) {
        self.conflicts = Some(found);
        self.finding = false;
    }

    pub fn mouse(&mut self, m: MouseEvent, ms: u64) -> Option<Action> {
        if matches!(self.mode, Mode::Hold { .. }) {
            return None;
        }
        let under = |a: &App, p: fn(&Hit) -> bool| {
            let at = Position::new(m.column, m.row);
            let hit = a.hits.iter().rev().find(|(r, h)| r.contains(at) && p(h));
            hit.map(|(_, h)| h.clone())
        };
        let down = match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                return match under(self, |_| true)? {
                    Hit::Lane(c) => {
                        self.col = c;
                        None
                    }
                    Hit::Card(id) => {
                        self.choose(&id);
                        None
                    }
                    Hit::Repositories => self.toggle_organizations(crate::text::now()),
                    Hit::Open(id, url) => {
                        if self.mode == Mode::Board {
                            self.choose(&id);
                        }
                        let url = url.or_else(|| self.find(&id).map(|p| p.url.clone()));
                        url.map(Action::Open)
                    }
                };
            }
            MouseEventKind::ScrollDown => true,
            MouseEventKind::ScrollUp => false,
            _ => return None,
        };
        if ms < self.wheeled_at + WHEEL_MS && self.wheeled_at > 0 {
            return None;
        }
        self.wheeled_at = ms;
        match &mut self.mode {
            Mode::Detail { top, at, .. } => {
                *at = None;
                *top = if down {
                    *top + 1
                } else {
                    top.saturating_sub(1)
                };
            }
            Mode::Followups { at, .. } => {
                let at = if down { *at + 1 } else { at.saturating_sub(1) };
                self.go_to_followup(at);
            }
            Mode::Conflicts { top } => {
                *top = if down {
                    *top + 1
                } else {
                    top.saturating_sub(1)
                };
            }
            Mode::Board => {
                let Some(Hit::Lane(c)) = under(self, |h| matches!(h, Hit::Lane(_))) else {
                    return None;
                };
                // The view moves, and takes the choice along only when it
                // would leave the screen.
                let last = self.cols[c].len().saturating_sub(self.room[c]);
                let top = if down {
                    (self.scroll[c] + 1).min(last)
                } else {
                    self.scroll[c].saturating_sub(1)
                };
                self.scroll[c] = top;
                self.col = c;
                self.go(self.row[c].clamp(top, top + self.room[c] - 1));
            }
            _ => {}
        }
        None
    }

    /// The details of the next or the last card in the lane of this one.
    fn turn_to(&mut self, id: &str, by: isize) {
        self.choose(id);
        let row = self.row[self.col].checked_add_signed(by);
        let Some(row) = row.filter(|r| *r < self.cols[self.col].len()) else {
            return;
        };
        self.go(row);
        if let Some(id) = self.current().map(|p| p.id.clone()) {
            self.mode = Mode::Detail {
                id,
                top: 0,
                at: None,
            };
        }
    }

    fn choose(&mut self, id: &str) {
        for c in 0..4 {
            let row = self.cols[c]
                .iter()
                .position(|&i| self.board.prs[i].id == id);
            if let Some(row) = row {
                self.col = c;
                self.go(row);
            }
        }
    }

    fn go(&mut self, row: usize) {
        let c = self.col;
        let row = row.min(self.cols[c].len().saturating_sub(1));
        self.row[c] = row;
        self.touched[c] = true;
        self.chosen[c] = self.cols[c].get(row).map(|&i| self.board.prs[i].id.clone());
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::demo;
    use crate::ui::theme::Depth;

    pub fn app(now: Ts) -> App {
        let cfg = Config {
            lang: Some("ja".into()),
            ..Config::default()
        };
        let theme = Theme {
            depth: Depth::True,
            ascii: false,
        };
        let mut a = App::new(cfg, theme, Local::default());
        let (b, p) = demo::board(now, crate::ui_labels::choose(Some("ja")));
        a.pulse = p;
        a.set_board(Arc::new(b), now);
        a.slide = false;
        a
    }

    fn press(a: &mut App, c: char, now: Ts) -> Option<Action> {
        a.key(KeyEvent::from(KeyCode::Char(c)), now)
    }

    /// Git is started once, however often the window is closed and opened.
    #[test]
    fn conflicts_are_looked_for_once_at_a_time() {
        let now = crate::text::now();
        let mut a = app(now);
        let at = a.current().unwrap().number;
        assert_eq!(press(&mut a, 'b', now), Some(Action::FindConflicts));
        assert_eq!(press(&mut a, 'r', now), None);
        assert_eq!(press(&mut a, 'b', now), None);
        assert_eq!((&a.mode, a.current().unwrap().number), (&Mode::Board, at));
        assert_eq!(press(&mut a, 'b', now), None);
        assert_eq!(a.mode, Mode::Conflicts { top: 0 });
        // The answer comes, whether or not anyone looks.
        a.set_conflicts(Ok(demo::conflicts(now)));
        assert_eq!(press(&mut a, 'r', now), Some(Action::FindConflicts));
        assert!(a.conflicts.is_none());
        a.set_conflicts(Err(Problem::NoGit));
        for c in ['q', 'b'] {
            assert_eq!(press(&mut a, c, now), None);
            assert_eq!(a.mode, Mode::Board);
            assert_eq!(press(&mut a, 'b', now), Some(Action::FindConflicts));
            a.set_conflicts(Err(Problem::NoGit));
        }
        a.key(KeyEvent::from(KeyCode::Esc), now);
        assert_eq!(a.mode, Mode::Board);
    }

    #[test]
    fn moves_between_cards_and_columns() {
        let mut a = app(1);
        let now = crate::text::now();
        a = app(now.max(a.pulse.fetched_at));
        assert_eq!(a.current().unwrap().number, 142);
        press(&mut a, 'j', now);
        assert_eq!(a.current().unwrap().number, 87);
        press(&mut a, 'l', now);
        assert_eq!(a.current().unwrap().number, 31);
        press(&mut a, '4', now);
        press(&mut a, 'G', now);
        assert_eq!(a.current().unwrap().number, 29);
        press(&mut a, 'l', now);
        assert_eq!(a.col, 3);
    }

    #[test]
    fn organizations_only_hides_the_rest_at_once() {
        let now = crate::text::now();
        let mut a = app(now);
        let shown = |a: &App| a.cols.iter().map(Vec::len).sum::<usize>();
        let before = shown(&a);
        let mut b = (*a.board).clone();
        // The demo has a personal repository, whose owner is not in the list.
        let personal = b.prs.iter().filter(|p| !p.repo.starts_with("example/"));
        let personal = personal.count();
        assert!(personal > 0);
        b.organizations = Some(vec!["Example".into()]);
        a.set_board(Arc::new(b.clone()), now);
        assert_eq!(
            press(&mut a, 'a', now),
            Some(Action::SaveConfig(ConfigEdit::OrganizationsOnly(true)))
        );
        assert_eq!(shown(&a), before - personal);
        press(&mut a, 'a', now);
        assert_eq!(shown(&a), before);
        // Nothing to switch to, so an empty board never comes up.
        b.organizations = Some(vec![]);
        a.set_board(Arc::new(b), now);
        assert_eq!(press(&mut a, 'a', now), None);
        assert!(!a.cfg.organizations_only && a.message.is_some());
    }

    #[test]
    fn exclusion_hides_at_once_and_can_be_undone() {
        let now = crate::text::now();
        let mut a = app(now);
        let shown = |a: &App| a.cols.iter().map(Vec::len).sum::<usize>();
        let before = shown(&a);
        assert_eq!(
            press(&mut a, 'x', now),
            Some(Action::SaveConfig(ConfigEdit::Exclude(
                "example/web-app".into()
            )))
        );
        assert_eq!(a.cfg.exclude, ["example/web-app"]);
        assert_eq!(shown(&a), before - 2);
        assert!(a.message.as_ref().unwrap().0.contains('u'));
        assert_eq!(
            press(&mut a, 'u', now),
            Some(Action::SaveConfig(ConfigEdit::Include(
                "example/web-app".into()
            )))
        );
        assert!(a.cfg.exclude.is_empty());
        assert_eq!(shown(&a), before);
        // The list brings back what was excluded long ago.
        a.cfg.exclude("example/gone");
        press(&mut a, 'e', now);
        let Mode::Repos { list, .. } = &a.mode else {
            panic!()
        };
        assert!(list.contains(&"example/gone".to_owned()) && list.len() == 5);
    }

    #[test]
    fn hold_takes_a_reason_and_toggles() {
        let now = crate::text::now();
        let mut a = app(now);
        press(&mut a, '3', now);
        press(&mut a, 'p', now);
        for c in "リリース待ち".chars() {
            press(&mut a, c, now);
        }
        let Some(Action::EditLocal(e)) = a.key(KeyEvent::from(KeyCode::Enter), now) else {
            panic!()
        };
        let id = a.current().unwrap().id.clone();
        e.apply(&mut a.local);
        assert_eq!(a.local.holds[&id].reason, "リリース待ち");
        let Some(Action::EditLocal(e)) = press(&mut a, 'p', now) else {
            panic!()
        };
        e.apply(&mut a.local);
        assert!(a.local.holds.is_empty());
    }

    #[test]
    fn a_reason_has_sixty_characters_at_most() {
        let now = crate::text::now();
        let mut a = app(now);
        press(&mut a, 'p', now);
        for _ in 0..MAX_HOLD_CHARS + 1 {
            press(&mut a, '長', now);
        }
        a.key(KeyEvent::from(KeyCode::Backspace), now);
        press(&mut a, '終', now);
        press(&mut a, '超', now);
        let Some(Action::EditLocal(LocalEdit::Hold(_, Some(h)))) =
            a.key(KeyEvent::from(KeyCode::Enter), now)
        else {
            panic!("no hold");
        };
        assert_eq!(h.reason, "長".repeat(MAX_HOLD_CHARS - 1) + "終");
    }

    /// `n` cards in the first lane, and more to come.
    fn part(now: Ts, n: u32, loading: usize) -> Arc<Board> {
        let mut b = demo::board(now, crate::ui_labels::choose(None)).0;
        let base = b.prs[0].clone();
        b.prs = (1..=n)
            .map(|n| Pr {
                id: format!("w{n}"),
                number: n,
                since: now - i64::from(n),
                ..base.clone()
            })
            .collect();
        b.loading = loading;
        Arc::new(b)
    }

    #[test]
    fn nothing_slides_while_the_board_catches_up() {
        let now = 1_800_000_000;
        let mut a = app(now);
        // One answer brings ten. One more takes a second answer.
        for (loading, slides) in [(0, true), (10, true), (0, true), (11, false), (1, false)] {
            a.set_board(part(now, 5, loading), now);
            assert_eq!(a.slide, slides, "{loading}");
        }
        a.set_board(part(now, 6, 0), now);
        assert!(!a.slide, "the last part");
        a.set_board(part(now, 7, 0), now);
        assert!(a.slide);
        // Read before this window was opened, as after closing and opening.
        a.opened_at = now + 1;
        a.set_board(part(now, 8, 0), now);
        assert!(!a.slide, "from before");
        a.opened_at = now;
        a.set_board(part(now, 9, 0), now);
        assert!(a.slide, "in the same second");
        a.opened_at = 0;
        // As late as the corner still calls fresh, and one second more.
        for (late, slides) in [(MIN_LATE_SECS, true), (MIN_LATE_SECS + 1, false)] {
            a.pulse.fetched_at = now - late;
            a.set_board(part(now, 8, 0), now);
            assert_eq!(a.slide, slides, "{late}");
        }
        a.pulse.fetched_at = 0;
        a.set_board(part(now, 9, 0), now);
        assert!(!a.slide, "never read");
    }

    #[test]
    fn the_top_stays_in_view_until_somebody_chooses() {
        let now = 1_800_000_000;
        let first = |a: &App| a.current().unwrap().number;
        let start = || {
            let mut a = app(now);
            a.pulse = Pulse::default();
            a.set_board(part(now, 10, 20), now);
            assert_eq!(first(&a), 10);
            a.set_board(part(now, 20, 10), now);
            assert_eq!(first(&a), 20);
            a
        };
        let mut a = start();
        a.set_board(part(now, 30, 0), now);
        assert_eq!(first(&a), 30);
        // After that the choice stays on its card, as ever.
        a.pulse.fetched_at = now;
        a.set_board(part(now, 31, 0), now);
        assert_eq!(first(&a), 30);
        for (key, stays_on) in [
            ('j', 19),
            ('k', 20),
            ('p', 20),
            ('o', 20),
            ('l', 30),
            ('?', 30),
        ] {
            let mut a = start();
            press(&mut a, key, now);
            a.col = 0;
            a.set_board(part(now, 30, 0), now);
            assert_eq!(first(&a), stays_on, "{key}");
        }
    }

    #[test]
    fn choice_stays_on_its_card_when_others_move() {
        let now = crate::text::now();
        let mut a = app(now);
        press(&mut a, 'j', now);
        let id = a.current().unwrap().id.clone();
        let next = demo::scene(
            1,
            now,
            (*a.board).clone(),
            crate::ui_labels::choose(Some("ja")),
        );
        a.set_board(Arc::new(next), now);
        assert_eq!(a.current().unwrap().id, id);
        assert!(a.slide);
    }

    #[test]
    fn sleeps_a_minute_when_nothing_moves() {
        let now = 1_800_000_000;
        let mut a = app(now);
        assert_eq!(a.next_change(now), now + 60);
        a.say("x".into(), now);
        assert_eq!(a.next_change(now), now + MESSAGE_SECS);
        a.pulse.error = Some("x".into());
        assert_eq!(a.next_change(now), now + 1);
    }
}
