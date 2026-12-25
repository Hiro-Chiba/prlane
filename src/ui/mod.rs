//! The screen. Waits for keys, news or the next thing that changes by itself,
//! and draws only then. Frames are produced only while a card is moving.

mod app;
mod draw;
mod motion;
mod theme;

use crate::config::Config;
use crate::files::{Local, Paths};
use crate::runner::{Cmd, Runner, Update};
use crate::{demo, text};
use app::{Action, App};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::execute;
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
    Quit,
}

/// Where the loop sends what the keys asked for.
trait Outside {
    fn refresh(&mut self);
    fn save_config(&mut self, cfg: &Config) -> Result<(), String>;
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()>;
}

struct Live {
    paths: Paths,
    commands: Sender<Cmd>,
}

impl Outside for Live {
    fn refresh(&mut self) {
        let _ = self.commands.send(Cmd::Refresh);
    }
    fn save_config(&mut self, cfg: &Config) -> Result<(), String> {
        cfg.save(&self.paths.config_file())
            .map_err(|e| e.message(cfg.labels()))?;
        let _ = self.commands.send(Cmd::Reload);
        Ok(())
    }
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()> {
        *local = self.paths.edit_local(text::now(), |l| edit.apply(l))?;
        Ok(())
    }
}

/// Nothing leaves the demo.
struct Demo;

impl Outside for Demo {
    fn refresh(&mut self) {}
    fn save_config(&mut self, _: &Config) -> Result<(), String> {
        Ok(())
    }
    fn edit_local(&mut self, edit: app::LocalEdit, local: &mut Local) -> io::Result<()> {
        edit.apply(local);
        Ok(())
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
    let live = Live { paths, commands };
    screen(
        App::new(cfg.clone(), Theme::detect(cfg.ascii), local),
        live,
        tx,
        rx,
    )
}

/// The same screen on made-up data that changes every few seconds.
pub fn demo(cfg: Config) -> Result<(), String> {
    if !io::stdout().is_terminal() {
        return Err(cfg.labels().no_terminal.to_owned());
    }
    // Personal settings would leak into recordings.
    let cfg = Config {
        exclude: Vec::new(),
        ..cfg
    };
    let (tx, rx) = mpsc::channel();
    let news = tx.clone();
    std::thread::spawn(move || {
        let (mut board, mut pulse) = demo::board(text::now());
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
            board = demo::scene(n, now, board);
            pulse.fetched_at = now;
        }
    });
    let theme = Theme::detect(cfg.ascii);
    screen(App::new(cfg, theme, Local::default()), Demo, tx, rx)
}

fn screen(
    mut app: App,
    mut outside: impl Outside,
    tx: Sender<Signal>,
    rx: Receiver<Signal>,
) -> Result<(), String> {
    let fail = |e: io::Error| e.to_string();
    let mut term = ratatui::try_init().map_err(fail)?;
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
    ratatui::restore();
    result.map_err(fail)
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
        let moving = app.motion.is_moving(t);
        if stale {
            execute!(io::stdout(), BeginSynchronizedUpdate)?;
            term.draw(|f| draw::draw(f, app, now, t))?;
            execute!(io::stdout(), EndSynchronizedUpdate)?;
        }
        let wait = if moving || app.motion.is_moving(t) {
            Duration::from_millis(motion::FRAME_MS.saturating_sub(ms(&clock) - t))
        } else {
            until(app.next_change(now))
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
                Signal::Failed(e) => app.pulse.error = Some((app.labels.cannot_save)(&e)),
                Signal::News(Update::Board(b)) => app.set_board(b, text::now()),
                Signal::News(Update::Pulse(p)) => app.pulse = p,
                Signal::Terminal(Event::Resize(..)) => app.motion.settle(),
                Signal::Terminal(Event::Key(k)) if k.kind != KeyEventKind::Release => {
                    if let Some(a) = app.key(k, text::now())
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
    Duration::from_millis((at * 1_000 - now).clamp(10, 60_000) as u64)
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
        Action::Suspend => suspend(term)?,
        Action::Refresh => outside.refresh(),
        Action::Open(url) => {
            if let Err(url) = open(&url) {
                app.say((app.labels.cannot_open)(&url), now);
            }
        }
        Action::SaveConfig => {
            if let Err(e) = outside.save_config(&app.cfg) {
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
fn suspend(term: &mut DefaultTerminal) -> io::Result<()> {
    ratatui::restore();
    signal_hook::low_level::emulate_default_handler(signal_hook::consts::SIGTSTP)?;
    *term = ratatui::try_init()?;
    term.clear()
}

#[cfg(not(unix))]
fn suspend(_: &mut DefaultTerminal) -> io::Result<()> {
    Ok(())
}

/// Hands a web address, and nothing else, to the system.
fn open(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") || url.contains(|c: char| c.is_whitespace() || c == '"') {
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
