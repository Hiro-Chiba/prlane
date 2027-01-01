//! Decides who fetches. One process holds the lock and talks to GitHub, and
//! any others read the files it writes. When it goes away, the next takes over.

use crate::client::{FetchError, Github, Transport};
use crate::config::Config;
use crate::engine::{Engine, Step};
use crate::files::{Lead, Local, Paths};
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
    /// Settings changed on disk.
    Config(Box<Config>),
    /// Notes made in another window.
    Local(Local),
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

/// What this process has seen of the files that people change.
#[derive(Default)]
struct Seen {
    config: Option<SystemTime>,
    local: Option<SystemTime>,
    notes: Local,
}

/// What is on disk.
#[derive(Default)]
struct Saved {
    pulse: Pulse,
    /// The last attempt failed, so the board is older than ours.
    board_failed: bool,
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
        let mut seen = Seen::default();
        loop {
            let go_on = match self.paths.try_lead()? {
                Some(lead) => self.lead(&lead, &mut seen)?,
                None => self.follow(&mut seen)?,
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

    /// Passes on settings and notes that changed on disk, whoever changed
    /// them. Returns whether the settings did.
    fn look(&mut self, seen: &mut Seen) -> bool {
        let at = self.paths.local_changed_at();
        if at != seen.local {
            seen.local = at;
            seen.notes = self.paths.load_local();
            (self.publish)(Update::Local(seen.notes.clone()));
        }
        let at = self.paths.config_changed_at();
        if at == seen.config {
            return false;
        }
        seen.config = at;
        // Half-edited settings are left alone until they can be read.
        match Config::load(&self.paths.config_file()) {
            Ok(c) if c != self.cfg => {
                self.cfg = c;
                (self.publish)(Update::Config(Box::new(self.cfg.clone())));
                true
            }
            _ => false,
        }
    }

    fn lead(&mut self, _lead: &Lead, seen: &mut Seen) -> io::Result<bool> {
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
                        _ => self.look(seen),
                    };
                }
            }
        };
        let mut engine = Engine::new(net, &self.host, &self.cfg, previous);
        engine.set_local(self.paths.load_local());
        let mut noted = seen.local;
        let mut saved = Saved::default();
        loop {
            let step = engine.step(text::now());
            self.save(&mut engine, &mut saved)?;
            let wait = match step {
                Step::Worked => Duration::ZERO,
                Step::Idle(at) => until(at).min(TICK),
            };
            match self.listen(wait) {
                Heard::Gone => return Ok(false),
                Heard::Refresh => engine.refresh(),
                Heard::Reload | Heard::Nothing => {}
            }
            if self.look(seen) {
                engine.reconfigure(&self.cfg);
            }
            if noted != seen.local {
                noted = seen.local;
                engine.set_local(seen.notes.clone());
            }
            let now = self.paths.poked_at();
            if now != poked {
                poked = now;
                engine.refresh();
            }
        }
    }

    fn save<T: Transport>(&mut self, engine: &mut Engine<T>, last: &mut Saved) -> io::Result<()> {
        // The full disk or read-only home of a moment should not stop the
        // screen, so failing to save only shows as a warning.
        let dirty = engine.take_dirty();
        let mut trouble = save_talks(&self.paths, engine).err();
        if trouble.is_none() && (dirty || last.board_failed) {
            trouble = save_board(&self.paths, engine.board()).err();
        }
        last.board_failed = trouble.is_some();
        if dirty {
            // After the files, because the screen reads conversations there.
            (self.publish)(Update::Board(Arc::new(engine.board().clone())));
        }
        let mut pulse = engine.pulse.clone();
        // Never a fresh pulse beside an old board.
        if trouble.is_none() && pulse != last.pulse {
            trouble = self.paths.save_pulse(&pulse).err();
        }
        if let Some(e) = trouble {
            pulse.warning = Some(format!("{}: {e}", self.paths.data_dir().display()));
        }
        if pulse != last.pulse {
            last.pulse.clone_from(&pulse);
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

    fn follow(&mut self, seen: &mut Seen) -> io::Result<bool> {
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
                // The one that fetches looks at the settings as well.
                Heard::Reload | Heard::Nothing => {}
            }
            self.look(seen);
            if !self.paths.someone_leads() {
                return Ok(true);
            }
        }
    }
}

fn until(at: Ts) -> Duration {
    let now = jiff::Timestamp::now().as_millisecond();
    Duration::from_millis(at.saturating_mul(1_000).saturating_sub(now).max(10) as u64)
}

/// Goes before the board, so that the board never tells of a conversation that
/// is not there yet. What could not be written stays for the next time.
fn save_talks<T: Transport>(paths: &Paths, engine: &mut Engine<T>) -> io::Result<()> {
    while let Some(t) = engine.talks.last() {
        if let Some(pr) = engine.board().prs.iter().find(|p| p.id == t.id) {
            paths.save_talk(pr, t)?;
        }
        engine.talks.pop();
    }
    Ok(())
}

fn save_board(paths: &Paths, b: &Board) -> io::Result<()> {
    paths.save_board(b)?;
    paths.prune_talks(b)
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
    engine.set_local(paths.load_local());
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
    save_talks(paths, &mut engine).map_err(io)?;
    save_board(paths, engine.board()).map_err(io)?;
    paths.save_pulse(&engine.pulse).map_err(io)?;
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::temp;
    use std::fs;
    use std::sync::mpsc;

    /// Others would read an old board that claims to be fresh.
    #[test]
    fn a_board_that_could_not_be_saved_is_saved_later() {
        let paths = temp("unsaved");
        paths.prepare().unwrap();
        let file = paths.data_dir().join("board.json");
        fs::create_dir(&file).unwrap();
        let (_keep, commands) = mpsc::channel();
        let mut r = Runner {
            paths: paths.clone(),
            cfg: Config::default(),
            host: "github.com".into(),
            commands,
            publish: |_| true,
        };
        let mut e = crate::engine::tests::loaded();
        let mut saved = Saved::default();
        r.save(&mut e, &mut saved).unwrap();
        assert!(
            paths.load_pulse().is_none(),
            "a fresh pulse with an old board"
        );
        fs::remove_dir(&file).unwrap();
        r.save(&mut e, &mut saved).unwrap();
        assert_eq!(paths.load_board().as_ref(), Some(e.board()));
        assert!(e.board().prs.iter().all(|p| paths.load_talk(p).is_some()));
        assert!(paths.load_pulse().is_some_and(|p| p.warning.is_none()));
    }

    /// A conversation that could not be written is not forgotten, and the
    /// board does not claim to be new without it.
    #[test]
    fn a_conversation_that_could_not_be_saved_is_saved_later() {
        let paths = temp("unsaved-talk");
        paths.prepare().unwrap();
        let place = paths.data_dir().join("talks");
        fs::write(&place, "in the way").unwrap();
        let (_keep, commands) = mpsc::channel();
        let mut r = Runner {
            paths: paths.clone(),
            cfg: Config::default(),
            host: "github.com".into(),
            commands,
            publish: |_| true,
        };
        let mut e = crate::engine::tests::loaded();
        let mut saved = Saved::default();
        assert_eq!(e.talks.len(), 2);
        r.save(&mut e, &mut saved).unwrap();
        assert_eq!(e.talks.len(), 2);
        assert!(paths.load_board().is_none() && paths.load_pulse().is_none());
        fs::remove_file(&place).unwrap();
        r.save(&mut e, &mut saved).unwrap();
        assert!(e.talks.is_empty());
        assert_eq!(paths.load_board().as_ref(), Some(e.board()));
        assert!(e.board().prs.iter().all(|p| paths.load_talk(p).is_some()));
    }
}
