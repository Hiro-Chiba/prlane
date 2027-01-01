//! Everything kept on disk. No token is ever written here.
//!
//! - `board.json` the board, rewritten only when it changes
//! - `pulse.json` when it was last checked, rewritten on every check
//! - `talks/` the conversation of each pull request on the board
//! - `local.json` notes made in this tool (holds, finished follow-ups)
//! - `fetch.lock` held by the one process that talks to GitHub
//! - `poke` touched to ask that process for a refresh

use crate::config::valid_repo;
use crate::model::{Board, FILE_VERSION, Pr, Pulse};
use crate::talk::Talk;
use crate::text::{DAY, Ts};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Paths {
    config: PathBuf,
    data: PathBuf,
}

/// Held for as long as this process is the one that fetches. The system
/// releases it even if the process is killed.
#[derive(Debug)]
pub struct Lead(#[allow(dead_code)] File);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Local {
    pub version: u32,
    /// Pull requests parked by hand, by id.
    pub holds: BTreeMap<String, Hold>,
    /// All follow-ups of a pull request marked as dealt with, by its id. Only
    /// written up to 0.1.5.
    pub done: BTreeMap<String, Done>,
    /// The same for a single one, by the id of the follow-up.
    #[serde(default)]
    pub followups: BTreeMap<String, Mark>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hold {
    pub reason: String,
    pub at: Ts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Done {
    /// How many there were. A later comment brings the card back.
    pub count: usize,
    pub at: Ts,
}

/// Whether a follow-up is done, against what GitHub tells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// The pull request it is on.
    pub pr: String,
    pub done: bool,
    /// What made it look done or begun, and did not do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub but: Option<String>,
    pub at: Ts,
}

/// Forget notes on pull requests that left the board this long ago.
const KEEP_LOCAL_SECS: i64 = 60 * DAY;

impl Paths {
    pub fn locate() -> io::Result<Paths> {
        if let Some(home) = std::env::var_os("PRLANE_HOME").filter(|h| !h.is_empty()) {
            return Ok(Paths::under(Path::new(&home)));
        }
        let missing = || io::Error::new(io::ErrorKind::NotFound, "no home directory");
        Ok(Paths {
            config: dirs::config_dir().ok_or_else(missing)?.join("prlane"),
            data: dirs::state_dir()
                .or_else(dirs::data_local_dir)
                .ok_or_else(missing)?
                .join("prlane"),
        })
    }

    pub fn under(home: &Path) -> Paths {
        Paths {
            config: home.join("config"),
            data: home.join("data"),
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.json")
    }

    pub fn data_dir(&self) -> &Path {
        &self.data
    }

    fn file(&self, name: &str) -> PathBuf {
        self.data.join(name)
    }

    pub fn prepare(&self) -> io::Result<()> {
        create_private_dir(&self.data)
    }

    /// Becomes the fetching process, unless another one already is.
    pub fn try_lead(&self) -> io::Result<Option<Lead>> {
        self.prepare()?;
        let f = private(OpenOptions::new().create(true).truncate(false).write(true))
            .open(self.file("fetch.lock"))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(Lead(f))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    pub fn someone_leads(&self) -> bool {
        File::open(self.file("fetch.lock"))
            .is_ok_and(|f| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)))
    }

    /// The board is written before the pulse, so a reader who takes the pulse
    /// first never sees a board older than the pulse claims.
    pub fn save_board(&self, b: &Board) -> io::Result<()> {
        write_atomically(&self.file("board.json"), &serde_json::to_vec(b)?)
    }

    /// `None` for a name that GitHub does not allow, so that none leads
    /// elsewhere. Lower case, because some systems do not tell cases apart.
    fn talk_file(&self, pr: &Pr) -> Option<PathBuf> {
        let name = format!("{}@{}.json", pr.repo.replace('/', "@"), pr.number);
        valid_repo(&pr.repo).then(|| self.file("talks").join(name.to_lowercase()))
    }

    /// Leaves the file alone when nothing changed, as on most second looks.
    pub fn save_talk(&self, pr: &Pr, t: &Talk) -> io::Result<()> {
        let Some(f) = self.talk_file(pr) else {
            return Ok(());
        };
        let new = serde_json::to_vec(t)?;
        if fs::read(&f).is_ok_and(|old| old == new) {
            return Ok(());
        }
        write_atomically(&f, &new)
    }

    pub fn load_talk(&self, pr: &Pr) -> Option<Talk> {
        read(&self.talk_file(pr)?).filter(|t: &Talk| t.is_of(pr))
    }

    /// Removes the conversations of what has left the board.
    pub fn prune_talks(&self, b: &Board) -> io::Result<()> {
        let keep: HashSet<PathBuf> = b.prs.iter().filter_map(|p| self.talk_file(p)).collect();
        for f in fs::read_dir(self.file("talks")).into_iter().flatten() {
            let f = f?.path();
            if !keep.contains(&f) {
                fs::remove_file(f)?;
            }
        }
        Ok(())
    }

    pub fn save_pulse(&self, p: &Pulse) -> io::Result<()> {
        write_atomically(&self.file("pulse.json"), &serde_json::to_vec(p)?)
    }

    pub fn load_pulse(&self) -> Option<Pulse> {
        read(&self.file("pulse.json")).filter(|p: &Pulse| p.version == FILE_VERSION)
    }

    pub fn load_board(&self) -> Option<Board> {
        read(&self.file("board.json")).filter(|b: &Board| b.version == FILE_VERSION)
    }

    pub fn board_changed_at(&self) -> Option<SystemTime> {
        modified(&self.file("board.json"))
    }

    pub fn pulse_changed_at(&self) -> Option<SystemTime> {
        modified(&self.file("pulse.json"))
    }

    pub fn poke(&self) -> io::Result<()> {
        self.prepare()?;
        write_atomically(&self.file("poke"), b"")
    }

    pub fn poked_at(&self) -> Option<SystemTime> {
        modified(&self.file("poke"))
    }

    pub fn load_local(&self) -> Local {
        read(&self.file("local.json")).unwrap_or_default()
    }

    pub fn config_changed_at(&self) -> Option<SystemTime> {
        modified(&self.config_file())
    }

    pub fn local_changed_at(&self) -> Option<SystemTime> {
        modified(&self.file("local.json"))
    }

    /// Reads, edits and writes back under a lock, so two windows can both
    /// make notes without losing any.
    pub fn edit_local(&self, now: Ts, edit: impl FnOnce(&mut Local)) -> io::Result<Local> {
        self.prepare()?;
        let lock = private(OpenOptions::new().create(true).truncate(false).write(true))
            .open(self.file("local.lock"))?;
        lock.lock()?;
        let mut l = self.load_local();
        edit(&mut l);
        l.version = FILE_VERSION;
        let known: Vec<String> = self
            .load_board()
            .map(|b| {
                let aside = b.aside.into_iter().map(|a| a.pr);
                b.prs.into_iter().chain(aside).map(|p| p.id).collect()
            })
            .unwrap_or_default();
        let keep = |id: &String, at: Ts| known.contains(id) || now - at < KEEP_LOCAL_SECS;
        l.holds.retain(|id, h| keep(id, h.at));
        l.done.retain(|id, d| keep(id, d.at));
        l.followups.retain(|_, m| keep(&m.pr, m.at));
        write_atomically(&self.file("local.json"), &serde_json::to_vec(&l)?)?;
        Ok(l)
    }
}

/// A missing or damaged file counts as absent. The next check rewrites it.
fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

pub fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

/// Files hold pull request titles, so only their owner may read them.
fn private(o: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(o, 0o600);
    o
}

/// Writes beside the target and renames into place, so a reader never sees
/// half a file.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    let done = (|| {
        let mut f =
            private(OpenOptions::new().create(true).truncate(true).write(true)).open(&tmp)?;
        f.write_all(bytes)?;
        fs::rename(&tmp, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn temp(name: &str) -> Paths {
        let dir = std::env::temp_dir().join(format!("prlane-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Paths::under(&dir)
    }

    #[test]
    fn only_one_process_leads() {
        let p = temp("lead");
        assert!(!p.someone_leads());
        let first = p.try_lead().unwrap();
        assert!(first.is_some());
        assert!(p.try_lead().unwrap().is_none());
        assert!(p.someone_leads());
        drop(first);
        assert!(!p.someone_leads());
        assert!(p.try_lead().unwrap().is_some());
    }

    #[test]
    fn damaged_or_foreign_files_count_as_absent() {
        let p = temp("damaged");
        p.prepare().unwrap();
        fs::write(p.file("board.json"), "{\"version\":1,").unwrap();
        assert!(p.load_board().is_none());
        fs::write(p.file("pulse.json"), "{\"version\":999}").unwrap();
        assert!(p.load_pulse().is_none());
        assert!(p.load_local().holds.is_empty());
    }

    /// Wherever a file breaks off, it counts as absent, and never as empty.
    #[test]
    fn a_file_cut_anywhere_counts_as_absent() {
        let p = temp("cut");
        let l = crate::ui_labels::choose(Some("ja"));
        let (board, pulse) = crate::demo::board(crate::text::now(), l);
        p.save_board(&board).unwrap();
        p.save_pulse(&pulse).unwrap();
        let whole = |f: &str| fs::read(p.file(f)).unwrap();
        let (b, u) = (whole("board.json"), whole("pulse.json"));
        for n in 0..u.len() {
            fs::write(p.file("pulse.json"), &u[..n]).unwrap();
            assert!(p.load_pulse().is_none(), "{n}");
        }
        for n in (0..b.len()).step_by(97).chain([b.len() - 1]) {
            fs::write(p.file("board.json"), &b[..n]).unwrap();
            assert!(p.load_board().is_none(), "{n}");
        }
        fs::write(p.file("board.json"), &b).unwrap();
        assert_eq!(p.load_board(), Some(board));
    }

    #[test]
    fn a_conversation_leaves_with_its_pull_request() {
        let p = temp("talks");
        let l = crate::ui_labels::choose(Some("ja"));
        let (mut b, _) = crate::demo::board(crate::text::now(), l);
        for pr in &b.prs {
            let t = Talk {
                version: FILE_VERSION,
                id: pr.id.clone(),
                ..Talk::default()
            };
            p.save_talk(pr, &t).unwrap();
        }
        let count = || fs::read_dir(p.file("talks")).unwrap().count();
        assert_eq!(count(), b.prs.len());
        let gone = b.prs.remove(0);
        p.prune_talks(&b).unwrap();
        assert_eq!(count(), b.prs.len());
        assert!(p.load_talk(&gone).is_none());
        assert!(b.prs.iter().all(|pr| p.load_talk(pr).is_some()));
        // The number was given to another one, as after moving a repository.
        let mut other = b.prs[0].clone();
        other.id = "other".into();
        assert!(p.load_talk(&other).is_none());
        // A name that leads elsewhere writes nothing.
        other.repo = "../../x".into();
        p.save_talk(&other, &Talk::default()).unwrap();
        assert_eq!(count(), b.prs.len());
        b.prs.clear();
        p.prune_talks(&b).unwrap();
        assert_eq!(count(), 0);
    }

    /// Several windows write at the same moment.
    #[test]
    fn notes_made_at_once_are_all_kept() {
        let p = temp("at-once");
        std::thread::scope(|s| {
            for n in 0..8 {
                let p = &p;
                s.spawn(move || {
                    for m in 0..5 {
                        let hold = Hold {
                            reason: String::new(),
                            at: 100,
                        };
                        p.edit_local(100, |l| {
                            l.holds.insert(format!("{n}-{m}"), hold);
                        })
                        .unwrap();
                    }
                });
            }
        });
        assert_eq!(p.load_local().holds.len(), 40);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read() {
        use std::os::unix::fs::PermissionsExt;
        let p = temp("private");
        p.save_board(&Board::default()).unwrap();
        let mode = |f: &Path| fs::metadata(f).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&p.file("board.json")), 0o600);
        assert_eq!(mode(p.data_dir()), 0o700);
        assert_eq!(fs::read_dir(p.data_dir()).unwrap().count(), 1);
    }

    /// Those on a pull request of the board stay for as long as it does.
    #[test]
    fn notes_on_followups_leave_with_their_pull_request() {
        let p = temp("marks");
        let l = crate::ui_labels::choose(Some("en"));
        let (mut b, _) = crate::demo::board(crate::text::now(), l);
        let aside = b.prs.pop().unwrap();
        b.aside = vec![crate::model::Aside {
            host: String::new(),
            viewer: String::new(),
            pr: aside.clone(),
        }];
        p.save_board(&b).unwrap();
        let mark = |pr: &str| Mark {
            pr: pr.into(),
            but: None,
            done: true,
            at: 100,
        };
        p.edit_local(100, |l| {
            l.followups.insert("here".into(), mark(&b.prs[0].id));
            l.followups.insert("aside".into(), mark(&aside.id));
            l.followups.insert("gone".into(), mark("gone"));
        })
        .unwrap();
        let left = |now| p.edit_local(now, |_| {}).unwrap().followups.len();
        assert_eq!(left(99 + KEEP_LOCAL_SECS), 3);
        assert_eq!(left(100 + KEEP_LOCAL_SECS), 2);
        assert!(p.load_local().followups.contains_key("here"));
    }

    /// The notes of 0.1.5 have no word about single follow-ups.
    #[test]
    fn older_notes_are_read() {
        let p = temp("older-notes");
        p.prepare().unwrap();
        let old = r#"{"version":2,"holds":{},"done":{"a":{"count":2,"at":5}}}"#;
        fs::write(p.file("local.json"), old).unwrap();
        assert_eq!(p.load_local().done["a"].count, 2);
    }

    #[test]
    fn notes_are_merged_and_pruned() {
        let p = temp("local");
        let hold = |at| Hold {
            reason: "release".into(),
            at,
        };
        p.edit_local(100, |l| {
            l.holds.insert("a".into(), hold(100));
        })
        .unwrap();
        let l = p
            .edit_local(200, |l| {
                l.holds.insert("b".into(), hold(200));
            })
            .unwrap();
        assert_eq!(l.holds.len(), 2);
        let l = p.edit_local(99 + KEEP_LOCAL_SECS, |_| {}).unwrap();
        assert_eq!(l.holds.len(), 2);
        let l = p.edit_local(100 + KEEP_LOCAL_SECS, |_| {}).unwrap();
        assert_eq!(l.holds.keys().collect::<Vec<_>>(), ["b"]);
    }
}
