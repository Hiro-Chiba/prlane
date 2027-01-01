//! The screen. Waits for keys, news or the next thing that changes by itself,
//! and draws only then. Frames are produced only while a card is moving.

mod app;
mod draw;
mod motion;
mod number;
mod theme;

use crate::config::Config;
use crate::conflicts::{self, Ask, Problem, Pull, Report};
use crate::files::{Local, Paths};
use crate::model::Pr;
use crate::runner::{Cmd, Runner, Update};
use crate::talk::Talk;
use crate::ui_labels::Labels;
use crate::{demo, text};
use app::{Action, App};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::execute;
#[cfg(not(windows))]
use ratatui::crossterm::style::Print;
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate, SetTitle};
use std::io::{self, IsTerminal};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use theme::Theme;

enum Signal {
    Terminal(Event),
    News(Update),
    Failed(String),
    Conflicts(Result<Report, Problem>),
    Quit,
}

/// Where the loop sends what the keys asked for.
trait Outside {
    fn refresh(&mut self);
    fn talk(&self, pr: &Pr) -> Option<Talk>;
    fn save_config(&mut self, edit: &app::ConfigEdit, cfg: &Config) -> Result<(), String>;
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()>;
    /// Answers with a signal, because git may take a while.
    fn find_conflicts(&self, mine: Vec<Pull>);
}

struct Live {
    paths: Paths,
    commands: Sender<Cmd>,
    news: Sender<Signal>,
}

impl Outside for Live {
    fn refresh(&mut self) {
        let _ = self.commands.send(Cmd::Refresh);
    }
    fn talk(&self, pr: &Pr) -> Option<Talk> {
        self.paths.load_talk(pr)
    }
    fn save_config(&mut self, edit: &app::ConfigEdit, cfg: &Config) -> Result<(), String> {
        let file = self.paths.config_file();
        let saved = Config::load(&file).and_then(|mut c| {
            edit.apply(&mut c);
            c.save(&file)
        });
        saved.map_err(|e| e.message(cfg.labels()))?;
        let _ = self.commands.send(Cmd::Reload);
        Ok(())
    }
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()> {
        *local = self.paths.edit_local(text::now(), |l| edit.apply(l))?;
        Ok(())
    }
    fn find_conflicts(&self, mine: Vec<Pull>) {
        let (news, scratch) = (self.news.clone(), self.paths.data_dir().to_owned());
        std::thread::spawn(move || {
            let found = std::env::current_dir()
                .map_err(Problem::from)
                .and_then(|dir| {
                    conflicts::check(&Ask {
                        dir,
                        scratch,
                        mine,
                        now: text::now(),
                        ..Ask::default()
                    })
                });
            let _ = news.send(Signal::Conflicts(found));
        });
    }
}

/// Nothing leaves the demo.
struct Demo(&'static Labels, Sender<Signal>);

impl Outside for Demo {
    fn refresh(&mut self) {}
    fn talk(&self, pr: &Pr) -> Option<Talk> {
        demo::talk(pr, text::now(), self.0)
    }
    fn save_config(&mut self, _: &app::ConfigEdit, _: &Config) -> Result<(), String> {
        Ok(())
    }
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()> {
        edit.apply(local);
        Ok(())
    }
    fn find_conflicts(&self, _: Vec<Pull>) {
        let found = demo::conflicts(text::now());
        let _ = self.1.send(Signal::Conflicts(Ok(found)));
    }
}

pub fn run(paths: Paths, cfg: Config, host: String) -> Result<(), String> {
    let l = cfg.labels();
    if !io::stdout().is_terminal() {
        return Err(l.no_terminal.to_owned());
    }
    paths
        .prepare()
        .map_err(|e| (l.cannot_save)(&e.to_string()))?;
    let opened_at = text::now();
    let (tx, rx) = mpsc::channel();
    let (commands, heard) = mpsc::channel();
    let runner = Runner {
        paths: paths.clone(),
        cfg: cfg.clone(),
        host,
        commands: heard,
        publish: {
            let tx = tx.clone();
            move |u| tx.send(Signal::News(u)).is_ok()
        },
    };
    let failed = tx.clone();
    std::thread::spawn(move || {
        if let Err(e) = runner.run() {
            let _ = failed.send(Signal::Failed(e.to_string()));
        }
    });
    let local = paths.load_local();
    let live = Live {
        paths,
        commands,
        news: tx.clone(),
    };
    let mut app = App::new(cfg.clone(), Theme::detect(cfg.ascii), local);
    app.opened_at = opened_at;
    screen(app, live, tx, rx)
}

/// The same screen on made-up data that changes every few seconds.
pub fn demo(cfg: Config, merged: Option<u32>) -> Result<(), String> {
    if !io::stdout().is_terminal() {
        return Err(cfg.labels().no_terminal.to_owned());
    }
    // Personal settings would leak into recordings.
    let cfg = Config {
        exclude: Vec::new(),
        organizations_only: false,
        ..cfg
    };
    let l = cfg.labels();
    let (tx, rx) = mpsc::channel();
    let news = tx.clone();
    std::thread::spawn(move || {
        let (mut board, mut pulse) = demo::board(text::now(), l);
        demo::count(&mut board, demo::month(0, merged));
        for n in 1.. {
            let send = |u| news.send(Signal::News(u)).is_ok();
            if !(send(Update::Board(Arc::new(board.clone()))) && send(Update::Pulse(pulse.clone())))
            {
                return;
            }
            std::thread::sleep(Duration::from_secs(if n % demo::SCENES == 0 {
                6
            } else {
                3
            }));
            let now = text::now();
            board = demo::scene(n, now, board, l);
            demo::count(&mut board, demo::month(n, merged));
            pulse.fetched_at = now;
        }
    });
    let theme = Theme::detect(cfg.ascii);
    let outside = Demo(l, tx.clone());
    screen(App::new(cfg, theme, Local::default()), outside, tx, rx)
}

fn screen(
    mut app: App,
    mut outside: impl Outside,
    tx: Sender<Signal>,
    rx: Receiver<Signal>,
) -> Result<(), String> {
    let fail = |e: io::Error| e.to_string();
    let mut term = enter(app.cfg.mouse).map_err(fail)?;
    let _ = execute!(io::stdout(), SetTitle("prlane"));
    let keys = tx.clone();
    std::thread::spawn(move || {
        while let Ok(e) = event::read() {
            if keys.send(Signal::Terminal(e)).is_err() {
                return;
            }
        }
        let _ = keys.send(Signal::Quit);
    });
    #[cfg(unix)]
    quit_on_signal(tx);
    #[cfg(not(unix))]
    drop(tx);
    let result = events(&mut term, &mut app, &mut outside, &rx);
    leave();
    result.map_err(fail)
}

/// Clicks and the wheel, without the flood of events for every movement.
#[cfg(not(windows))]
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1006h";
#[cfg(not(windows))]
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1000l";

fn enter(mouse: bool) -> io::Result<DefaultTerminal> {
    let term = ratatui::try_init()?;
    // A crash must not leave the terminal catching clicks.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        leave();
        before(info);
    }));
    execute!(io::stdout(), event::EnableFocusChange)?;
    if mouse {
        catch_clicks(true)?;
    }
    Ok(term)
}

fn leave() {
    let _ = execute!(io::stdout(), event::DisableFocusChange);
    let _ = catch_clicks(false);
    ratatui::restore();
}

#[cfg(windows)]
fn catch_clicks(on: bool) -> io::Result<()> {
    if on {
        execute!(io::stdout(), event::EnableMouseCapture)
    } else {
        execute!(io::stdout(), event::DisableMouseCapture)
    }
}

#[cfg(not(windows))]
fn catch_clicks(on: bool) -> io::Result<()> {
    execute!(io::stdout(), Print(if on { MOUSE_ON } else { MOUSE_OFF }))
}

/// Leaves the terminal usable when the window closes or `kill` is sent.
#[cfg(unix)]
fn quit_on_signal(tx: Sender<Signal>) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    if let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM]) {
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                let _ = tx.send(Signal::Quit);
            }
        });
    }
}

fn events(
    term: &mut DefaultTerminal,
    app: &mut App,
    outside: &mut impl Outside,
    rx: &Receiver<Signal>,
) -> io::Result<()> {
    let clock = Instant::now();
    let ms = |c: &Instant| c.elapsed().as_millis() as u64;
    let mut stale = true;
    loop {
        let now = text::now();
        app.tick(now);
        let t = ms(&clock);
        // One frame past the end, so that every card is drawn at rest.
        let before = app.frame_ms(t);
        if stale {
            app.sync_talk(|pr| outside.talk(pr));
            execute!(io::stdout(), BeginSynchronizedUpdate)?;
            term.draw(|f| draw::draw(f, app, now, t))?;
            execute!(io::stdout(), EndSynchronizedUpdate)?;
        }
        let wait = match app.frame_ms(t).or(before) {
            Some(frame) => Duration::from_millis(t + frame).saturating_sub(clock.elapsed()),
            None => until(app.next_change(now)),
        };
        stale = true;
        let mut signal = match rx.recv_timeout(wait) {
            Ok(s) => Some(s),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // Take everything that is waiting, then draw once.
        while let Some(s) = signal {
            match s {
                Signal::Quit => return Ok(()),
                Signal::Conflicts(found) => app.set_conflicts(found),
                Signal::Failed(e) => app.pulse.error = Some((app.labels.cannot_save)(&e)),
                Signal::News(Update::Board(b)) => app.set_board(b, text::now()),
                Signal::News(Update::Pulse(p)) => app.pulse = p,
                Signal::News(Update::Local(l)) => app.set_local(l, text::now()),
                Signal::News(Update::Config(c)) => {
                    let mouse = app.cfg.mouse;
                    app.set_config(*c, text::now());
                    if app.cfg.mouse != mouse {
                        catch_clicks(app.cfg.mouse)?;
                    }
                }
                Signal::Terminal(Event::FocusLost) => app.focused = false,
                Signal::Terminal(Event::FocusGained) => app.focused = true,
                Signal::Terminal(Event::Resize(..)) => app.motion.settle(),
                Signal::Terminal(Event::Key(k)) if k.kind != KeyEventKind::Release => {
                    if let Some(a) = app.key(k, text::now())
                        && !act(term, app, outside, a)?
                    {
                        return Ok(());
                    }
                }
                Signal::Terminal(Event::Mouse(m)) => {
                    if let Some(a) = app.mouse(m, ms(&clock))
                        && !act(term, app, outside, a)?
                    {
                        return Ok(());
                    }
                }
                Signal::Terminal(_) => {}
            }
            signal = rx.try_recv().ok();
        }
    }
}

fn until(at: text::Ts) -> Duration {
    let now = jiff::Timestamp::now().as_millisecond();
    Duration::from_millis(
        at.saturating_mul(1_000)
            .saturating_sub(now)
            .clamp(10, 60_000) as u64,
    )
}

/// Returns `false` to leave.
fn act(
    term: &mut DefaultTerminal,
    app: &mut App,
    outside: &mut impl Outside,
    action: Action,
) -> io::Result<bool> {
    let now = text::now();
    match action {
        Action::Quit => return Ok(false),
        Action::Suspend => suspend(term, app.cfg.mouse)?,
        Action::Refresh => outside.refresh(),
        Action::FindConflicts => outside.find_conflicts(conflicts::mine(&app.board)),
        Action::Open(url) => {
            if let Err(url) = open(&url, &app.board.host) {
                app.say((app.labels.cannot_open)(&url), now);
            }
        }
        Action::SaveConfig(edit) => {
            if let Err(e) = outside.save_config(&edit, &app.cfg) {
                app.say(e, now);
            }
        }
        Action::EditLocal(edit) => {
            if let Err(e) = outside.edit_local(edit, &mut app.local) {
                app.say((app.labels.cannot_save)(&e.to_string()), now);
            }
            app.arrange(now);
            app.slide = app.cfg.animation;
        }
    }
    Ok(true)
}

#[cfg(unix)]
fn suspend(term: &mut DefaultTerminal, mouse: bool) -> io::Result<()> {
    leave();
    signal_hook::low_level::emulate_default_handler(signal_hook::consts::SIGTSTP)?;
    // A new terminal starts with an empty screen and draws everything.
    // `Terminal::clear` would ask for the place of the cursor, and the answer
    // goes to the thread that waits for keys.
    *term = enter(mouse)?;
    Ok(())
}

#[cfg(not(unix))]
fn suspend(_: &mut DefaultTerminal, _: bool) -> io::Result<()> {
    Ok(())
}

/// Only a pull request, a place on its page, or a run of its checks, on the
/// host in use.
fn can_open(url: &str, host: &str) -> bool {
    let plain = |s: &str, more: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    let Some(path) = url
        .strip_prefix("https://")
        .and_then(|u| u.strip_prefix(host))
        .and_then(|u| u.strip_prefix('/'))
    else {
        return false;
    };
    let (path, place) = path.split_once('#').unwrap_or((path, "x"));
    let parts: Vec<&str> = path.split('/').collect();
    plain(place, "-_")
        && match parts[..] {
            [owner, repo, ref rest @ ..] if plain(owner, "-_") && plain(repo, "-_.") => {
                let number = |n: &str| n.parse::<u64>().is_ok();
                match *rest {
                    ["pull", n] | ["pull", n, "checks"] | ["runs", n] => number(n),
                    ["actions", "runs", n] => number(n),
                    ["actions", "runs", n, "job", job] => number(n) && number(job),
                    _ => false,
                }
            }
            _ => false,
        }
}

/// Hands the address of a pull request, and nothing else, to the system.
fn open(url: &str, host: &str) -> Result<(), String> {
    if !can_open(url, host) {
        return Err(url.to_owned());
    }
    let programs: &[&[&str]] = if cfg!(target_os = "macos") {
        &[&["open"]]
    } else if cfg!(windows) {
        &[&["rundll32", "url.dll,FileProtocolHandler"]]
    } else {
        &[&["xdg-open"], &["wslview"]]
    };
    for p in programs {
        let child = Command::new(p[0])
            .args(&p[1..])
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut c) = child {
            // Collected in the background so that it does not linger.
            std::thread::spawn(move || c.wait());
            return Ok(());
        }
    }
    Err(url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pull_requests_and_their_checks_open() {
        let ok = |u: &str| can_open(u, "github.com");
        assert!(ok("https://github.com/example/web-app/pull/142"));
        assert!(ok(
            "https://github.com/example/web.app/pull/1#discussion_r12"
        ));
        assert!(ok(
            "https://github.com/example/a/pull/1#pullrequestreview-9"
        ));
        for checks in [
            "pull/1/checks",
            "runs/52000000000",
            "actions/runs/52000000000",
            "actions/runs/52000000000/job/152000000000",
        ] {
            assert!(ok(&format!("https://github.com/a/b/{checks}")), "{checks}");
        }
        for bad in [
            "https://ci.example/a/b/runs/1",
            "https://github.com/a/b/actions/runs/1/job/x",
            "https://github.com/a/b/actions/runs/1/job/1/../../../../../settings",
            "https://github.com/a/b/actions/workflows/ci.yml",
            "https://github.com/a/b/runs/1?x=$(id)",
            "http://github.com/example/web-app/pull/142",
            "https://github.com.evil.example/a/b/pull/1",
            "https://evil.example/https://github.com/a/b/pull/1",
            "https://github.com/a/b/issues/1",
            "https://github.com/a/b/pull/1/files",
            "https://github.com/a/b/pull/x",
            "https://github.com/a/b/pull/1?x=$(id)",
            "https://github.com/a/b/pull/1#\" & calc",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!ok(bad), "{bad}");
        }
        assert!(can_open(
            "https://git.example.jp/a/b/pull/1",
            "git.example.jp"
        ));
    }
}
