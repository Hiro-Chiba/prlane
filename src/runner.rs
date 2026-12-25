//! Decides who fetches. One process holds the lock and talks to GitHub, and
//! any others read the files it writes. When it goes away, the next takes over.

use crate::client::{FetchError, Github, Transport};
use crate::config::Config;
use crate::engine::{Engine, Step};
use crate::files::{Lead, Paths};
use crate::model::{Board, FILE_VERSION, Pulse};
use crate::text::{self, Ts};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    /// Settings changed on disk.
    Reload,
}

#[derive(Clone, Debug)]
pub enum Update {
    Board(Arc<Board>),
    Pulse(Pulse),
}

/// Reaction time to other processes. Each tick only looks at file times.
const TICK: Duration = Duration::from_millis(500);
const AUTH_RETRY_SECS: i64 = 15;

pub struct Runner<F> {
    pub paths: Paths,
    pub cfg: Config,
    pub host: String,
    pub commands: Receiver<Cmd>,
    /// Returns `false` when nobody listens any more.
    pub publish: F,
}

enum Heard {
    Nothing,
    Refresh,
    Reload,
    Gone,
}

impl<F: FnMut(Update) -> bool> Runner<F> {
    /// Runs until the other end is gone.
    pub fn run(mut self) -> io::Result<()> {
        if let Some(b) = self.paths.load_board().filter(|b| b.host == self.host) {
            (self.publish)(Update::Board(Arc::new(b)));
        }
        loop {
            let go_on = match self.paths.try_lead()? {
                Some(lead) => self.lead(&lead)?,
                None => self.follow()?,
            };
            if !go_on {
                return Ok(());
            }
        }
    }

    fn listen(&self, wait: Duration) -> Heard {
        match self.commands.recv_timeout(wait) {
            Ok(Cmd::Refresh) => Heard::Refresh,
            Ok(Cmd::Reload) => Heard::Reload,
            Err(RecvTimeoutError::Timeout) => Heard::Nothing,
            Err(RecvTimeoutError::Disconnected) => Heard::Gone,
        }
    }

    fn reload(&mut self) {
        if let Ok(c) = Config::load(&self.paths.config_file()) {
            self.cfg = c;
        }
    }

    fn lead(&mut self, _lead: &Lead) -> io::Result<bool> {
        let previous = self.paths.load_board().zip(self.paths.load_pulse());
        let mut poked = self.paths.poked_at();
        let net = loop {
            match Github::connect(&self.host) {
                Ok(n) => break n,
                Err(e) => {
                    let p = self.refused(&e, previous.as_ref().map(|p| &p.1));
                    self.paths.save_pulse(&p)?;
                    if !(self.publish)(Update::Pulse(p)) {
                        return Ok(false);
                    }
                    match self.listen(Duration::from_secs(AUTH_RETRY_SECS as u64)) {
                        Heard::Gone => return Ok(false),
                        Heard::Reload => self.reload(),
                        _ => {}
                    }
                }
            }
        };
        let mut engine = Engine::new(net, &self.host, &self.cfg, previous);
        let mut last_pulse = Pulse::default();
        loop {
            let step = engine.step(text::now());
            self.save(&mut engine, &mut last_pulse)?;
            let wait = match step {
                Step::Worked => Duration::ZERO,
                Step::Idle(at) => until(at).min(TICK),
            };
            match self.listen(wait) {
                Heard::Gone => return Ok(false),
                Heard::Refresh => engine.refresh(),
                Heard::Reload => {
                    self.reload();
                    engine.reconfigure(&self.cfg);
                }
                Heard::Nothing => {}
            }
            let now = self.paths.poked_at();
            if now != poked {
                poked = now;
                let before = self.cfg.clone();
                self.reload();
                if self.cfg != before {
                    engine.reconfigure(&self.cfg);
                }
                engine.refresh();
            }
        }
    }

    fn save<T: Transport>(&mut self, engine: &mut Engine<T>, last: &mut Pulse) -> io::Result<()> {
        // The full disk or read-only home of a moment should not stop the
        // screen, so failing to save only shows as a warning.
        let mut trouble = None;
        if engine.take_dirty() {
            trouble = self.paths.save_board(engine.board()).err();
            (self.publish)(Update::Board(Arc::new(engine.board().clone())));
        }
        let mut pulse = engine.pulse.clone();
        if trouble.is_none() && pulse != *last {
            trouble = self.paths.save_pulse(&pulse).err();
        }
        if let Some(e) = trouble {
            pulse.warning = Some(format!("{}: {e}", self.paths.data_dir().display()));
        }
        if pulse != *last {
            last.clone_from(&pulse);
            (self.publish)(Update::Pulse(pulse));
        }
        Ok(())
    }

    fn refused(&self, e: &FetchError, before: Option<&Pulse>) -> Pulse {
        Pulse {
            version: FILE_VERSION,
            fetched_at: before.map_or(0, |p| p.fetched_at),
            interval: self.cfg.watch_seconds,
            error: Some(e.message(self.cfg.labels())),
            next_try_at: text::now() + AUTH_RETRY_SECS,
            ..Pulse::default()
        }
    }

    fn follow(&mut self) -> io::Result<bool> {
        let mut seen_board: Option<SystemTime> = None;
        let mut seen_pulse: Option<SystemTime> = None;
        loop {
            let at = self.paths.pulse_changed_at();
            if at.is_some() && at != seen_pulse {
                seen_pulse = at;
                let pulse = self.paths.load_pulse();
                let at = self.paths.board_changed_at();
                if at != seen_board {
                    seen_board = at;
                    if let Some(b) = self.paths.load_board()
                        && !(self.publish)(Update::Board(Arc::new(b)))
                    {
                        return Ok(false);
                    }
                }
                if let Some(p) = pulse
                    && !(self.publish)(Update::Pulse(p))
                {
                    return Ok(false);
                }
            }
            match self.listen(TICK) {
                Heard::Gone => return Ok(false),
                Heard::Refresh => self.paths.poke()?,
                Heard::Reload => {
                    self.reload();
                    self.paths.poke()?;
                }
                Heard::Nothing => {}
            }
            if !self.paths.someone_leads() {
                return Ok(true);
            }
        }
    }
}

fn until(at: Ts) -> Duration {
    let now = jiff::Timestamp::now().as_millisecond();
    Duration::from_millis((at * 1_000 - now).max(10) as u64)
}

/// One round without a screen, for `status --refresh`. If another process is
/// fetching, asks it and waits.
pub fn refresh_once(paths: &Paths, cfg: &Config, host: &str) -> Result<(), String> {
    const PATIENCE_SECS: i64 = 60;
    let started = text::now();
    let io = |e: io::Error| e.to_string();
    let Some(_lead) = paths.try_lead().map_err(io)? else {
        paths.poke().map_err(io)?;
        while text::now() < started + PATIENCE_SECS {
            std::thread::sleep(Duration::from_millis(200));
            if let Some(p) = paths.load_pulse() {
                if p.fetched_at >= started {
                    return Ok(());
                }
                if let Some(e) = p.error {
                    return Err(e);
                }
            }
        }
        return Err(cfg.labels().timed_out.into());
    };
    let labels = cfg.labels();
    let net = Github::connect(host).map_err(|e| e.message(labels))?;
    let previous = paths.load_board().zip(paths.load_pulse());
    let mut engine = Engine::new(net, host, cfg, previous);
    let done = loop {
        engine.step(text::now());
        if let Some(e) = &engine.pulse.error {
            break Err(e.clone());
        }
        if engine.pulse.fetched_at >= started {
            break Ok(());
        }
        if text::now() > started + PATIENCE_SECS {
            break Err(cfg.labels().timed_out.into());
        }
    };
    paths.save_board(engine.board()).map_err(io)?;
    paths.save_pulse(&engine.pulse).map_err(io)?;
    done
}
