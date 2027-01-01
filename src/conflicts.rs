//! Finds branches that will conflict with each other or with their base, before
//! they are pushed. Asks only the local git, and changes nothing there: every
//! merge is tried in memory, and what git has to write goes to a folder of its
//! own that is deleted afterwards.

use crate::model::Board;
use crate::text::{DAY, Ts, clean};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// Branches without a pull request count as left behind after this.
const OLD_SECS: i64 = 30 * DAY;
/// The newest ones. 50 make 1,225 pairs.
const MAX_BRANCHES: usize = 50;
/// Places on the way of the base where a branch may have been merged.
const MAX_PLACES: usize = 20;
const FOLDER: &str = "merges-";
const LOCK: &str = "lock";
/// The first with `merge-tree --stdin`.
const GIT_NEEDED: (u32, u32) = (2, 39);
/// From here on, git reads the rules for files from a commit.
const GIT_WITH_ATTRIBUTES: (u32, u32) = (2, 43);
/// Git's own merge. It gives up on binary files, which is a conflict too.
const USUAL_MERGE: &str = "git merge-file -q %A %O %B || exit 1";
/// Tried in this order when the remote does not say.
const USUAL_BASES: [&str; 4] = ["main", "master", "develop", "trunk"];
/// These decide where git looks, and may come from a hook or a script.
const NOT_PASSED_ON: [&str; 11] = [
    "GIT_CONFIG",
    // Settings of a `git -c` around this one, which would win over those here.
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_ATTR_SOURCE",
];

#[derive(Debug, PartialEq)]
pub enum Problem {
    NoGit,
    /// With the version that is there.
    OldGit(String),
    NotARepository,
    NoBase,
    Unknown(String),
    Failed(String),
}

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Problem {
        Problem::Failed(e.to_string())
    }
}

/// A pull request that may stand for a branch or for one that is not here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pull {
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub base: String,
    pub head: String,
    /// Empty for mine.
    pub author: String,
}

/// My open pull requests, as the board knows them.
pub fn mine(board: &Board) -> Vec<Pull> {
    let open = board.prs.iter();
    let open = open.filter(|p| p.state == crate::classify::PrState::Open);
    open.map(|p| Pull {
        repo: p.repo.clone(),
        number: p.number,
        title: p.title.clone(),
        url: p.url.clone(),
        branch: p.branch.clone(),
        base: p.base.clone(),
        head: p.head.clone(),
        author: String::new(),
    })
    .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Ask {
    /// Somewhere inside the repository.
    pub dir: PathBuf,
    /// Where the folder for temporary objects is made.
    pub scratch: PathBuf,
    pub base: Option<String>,
    /// Only what concerns these branches. `HEAD` is the current one.
    pub only: Vec<String>,
    pub mine: Vec<Pull>,
    pub others: Vec<Pull>,
    pub now: Ts,
}

impl Ask {
    /// Takes open pull requests, mine and those of others, as GitHub just told
    /// them. The board may be old, or not know all of mine.
    pub fn add(&mut self, pulls: Vec<Pull>) {
        for p in pulls {
            let same = |q: &Pull| q.number == p.number && q.repo.eq_ignore_ascii_case(&p.repo);
            if !p.author.is_empty() {
                self.others.push(p);
            } else if let Some(at) = self.mine.iter().position(same) {
                self.mine[at] = p;
            } else {
                self.mine.push(p);
            }
        }
    }
}

/// One of the two that are compared.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Side {
    pub branch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Only for pull requests of other people.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_untrusted: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct File {
    pub path: String,
    /// As git calls it: `content`, `modify/delete`, `add/add`, and so on.
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Clash {
    pub a: Side,
    /// Nothing when it is the base.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<Side>,
    pub base: String,
    pub files: Vec<File>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The base has all of it, or had before it changed further.
    Merged,
    /// Its branch on the remote was deleted.
    Gone,
    Old,
    TooMany,
    /// Its commit is not on this machine.
    NotFetched,
    /// Such as branches without a common commit.
    CannotCompare,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Left {
    #[serde(flatten)]
    pub side: Side,
    pub why: Why,
    /// It was asked for by name.
    #[serde(skip)]
    pub named: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub base: String,
    /// When this machine last heard from the remote.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "as_date")]
    pub fetched_at: Option<Ts>,
    /// All that were looked at.
    pub branches: Vec<Side>,
    /// How many pairs that makes. Printed among the counts.
    #[serde(skip)]
    pub pairs: usize,
    pub conflicts: Vec<Clash>,
    pub left_out: Vec<Left>,
}

impl Report {
    /// Whether one that was asked for could not be looked at, or nothing could.
    /// The same goes for those of other people.
    pub fn is_partial(&self) -> bool {
        let mut left = self.left_out.iter();
        let nothing = self.branches.is_empty();
        let nobody = self.branches.iter().all(|s| s.author.is_none());
        left.any(|l| {
            (l.named || nothing || nobody && l.side.author.is_some())
                && matches!(l.why, Why::NotFetched | Why::CannotCompare)
        })
    }
}

fn as_date<S: serde::Serializer>(at: &Option<Ts>, s: S) -> Result<S::Ok, S::Error> {
    at.map(crate::text::iso).serialize(s)
}

/// Deleted with everything in it when it goes out of scope. The lock tells the
/// next one whether anybody is still using it.
struct Scratch {
    path: PathBuf,
    lock: Option<fs::File>,
}

impl Scratch {
    fn new(parent: &Path) -> io::Result<Scratch> {
        clean_up(parent);
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let at = since.map_or(0, |d| d.as_nanos());
        // Two containers can have the same process number.
        let path = parent.join(format!("{FOLDER}{}-{at}-{n}", std::process::id()));
        crate::files::create_private_dir(&path)?;
        let mut s = Scratch { path, lock: None };
        // Under its name only once it is locked.
        let new = s.path.join("new");
        let lock = fs::File::create(&new)?;
        lock.lock()?;
        fs::rename(new, s.path.join(LOCK))?;
        s.lock = Some(lock);
        Ok(s)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Windows deletes no file that is open.
        self.lock = None;
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Deletes what a prlane left that was stopped in the middle of it.
fn clean_up(parent: &Path) {
    for e in fs::read_dir(parent).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().starts_with(FOLDER) {
            continue;
        }
        let at = e.metadata().and_then(|m| m.modified());
        let age = at.ok().and_then(|at| at.elapsed().ok());
        let unused = match fs::File::open(e.path().join(LOCK)) {
            Ok(f) => f.try_lock().is_ok(),
            Err(_) => age.is_some_and(|a| a.as_secs() > DAY as u64),
        };
        if unused {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// Git, set up so that it cannot change the repository.
struct Git {
    env: Vec<(OsString, OsString)>,
    /// A folder without files, which stands for the work tree.
    dir: PathBuf,
    version: (u32, u32),
    /// Last, so that it is deleted last.
    _scratch: Scratch,
}

struct Output {
    ok: bool,
    out: Vec<u8>,
    err: String,
}

fn command() -> Command {
    let mut c = Command::new("git");
    for name in NOT_PASSED_ON {
        c.env_remove(name);
    }
    c
}

fn run(mut c: Command, input: Option<Vec<u8>>) -> Result<Output, Problem> {
    // The words of git are read, and nobody is there to answer it.
    c.env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Problem::NoGit,
        _ => e.into(),
    })?;
    let stdin = child.stdin.take();
    let mut stderr = child.stderr.take();
    // All three at once, or git waits for us while we wait for it.
    std::thread::scope(|s| {
        s.spawn(move || {
            if let (Some(mut to), Some(bytes)) = (stdin, input) {
                // It stops reading at a line it cannot use.
                let _ = to.write_all(&bytes);
            }
        });
        let err = s.spawn(move || {
            let mut b = Vec::new();
            if let Some(e) = &mut stderr {
                let _ = e.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).into_owned()
        });
        let mut out = Vec::new();
        if let Some(o) = &mut child.stdout {
            o.read_to_end(&mut out)?;
        }
        let ok = child.wait()?.success();
        let err = err.join().unwrap_or_default();
        Ok(Output { ok, out, err })
    })
}

fn strings(bytes: &[u8]) -> Vec<String> {
    let parts = bytes.split(|b| *b == 0);
    parts
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect()
}

/// What git said, without the warnings that may come first.
fn first_line(s: &str) -> String {
    let mut lines = s.lines();
    let main = lines.find(|l| l.starts_with("fatal:") || l.starts_with("error:"));
    clean(main.or(s.lines().next()).unwrap_or_default())
}

/// Reads "git version 2.43.0", also with more behind it.
fn version(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split_whitespace().nth(2)?.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// The bytes of git, which are the path itself except on Windows.
fn path_of(bytes: &[u8]) -> OsString {
    #[cfg(unix)]
    return <OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes).to_owned();
    #[cfg(not(unix))]
    String::from_utf8_lossy(bytes).into_owned().into()
}

/// An entry of a list of folders. One with the separator in it needs quotes.
fn quoted(path: &OsStr) -> OsString {
    let sep = if cfg!(windows) { b';' } else { b':' };
    let bytes = path.as_encoded_bytes();
    if !bytes.contains(&sep) && bytes.first() != Some(&b'"') {
        return path.to_owned();
    }
    let mut out = vec![b'"'];
    for b in bytes {
        if matches!(b, b'\\' | b'"') {
            out.push(b'\\');
        }
        out.push(*b);
    }
    out.push(b'"');
    path_of(&out)
}

/// A merge that was tried.
#[derive(Clone, Debug, PartialEq)]
struct Merge {
    tree: String,
    files: BTreeSet<File>,
}

impl Git {
    /// Finds the repository around `dir`.
    fn open(dir: &Path, scratch: &Path) -> Result<Git, Problem> {
        let git = |args: &[&str]| {
            let mut c = command();
            c.current_dir(dir).args(args);
            run(c, None)
        };
        let said = String::from_utf8_lossy(&git(&["version"])?.out).into_owned();
        if version(&said).is_none_or(|v| v < GIT_NEEDED) {
            return Err(Problem::OldGit(first_line(&said)));
        }
        // One at a time, since a folder can have a line break in its name.
        let place = |what: &[&str]| {
            let r = git(&[&["rev-parse", "--path-format=absolute"], what].concat())?;
            match r.out.strip_suffix(b"\n") {
                Some(path) if r.ok => Ok(path_of(path)),
                _ if r.err.contains("not a git repository") => Err(Problem::NotARepository),
                _ => Err(Problem::Failed(first_line(&r.err))),
            }
        };
        let git_dir = place(&["--git-dir"])?;
        let objects = place(&["--git-path", "objects"])?;
        let scratch = Scratch::new(scratch)?;
        let own = scratch.path.join("objects");
        fs::create_dir(&own)?;
        let empty = scratch.path.join("empty");
        fs::create_dir(&empty)?;
        let fixed: [(&str, OsString); 6] = [
            ("GIT_DIR", git_dir),
            ("GIT_WORK_TREE", empty.clone().into()),
            ("GIT_OBJECT_DIRECTORY", own.into()),
            ("GIT_ALTERNATE_OBJECT_DIRECTORIES", quoted(&objects)),
            // A clone without all files would fetch them. There is no protocol
            // of this name, and no setting overrules it.
            ("GIT_ALLOW_PROTOCOL", "none".into()),
            ("GIT_NO_LAZY_FETCH", "1".into()),
        ];
        let mut g = Git {
            env: fixed.map(|(k, v)| (k.into(), v)).into(),
            dir: empty,
            version: version(&said).unwrap_or_default(),
            _scratch: scratch,
        };
        // A program that merges certain files may do anything, such as install
        // packages in the work tree. The usual merge takes its place.
        let drivers = g.git(&[
            "config",
            "-z",
            "--name-only",
            "--get-regexp",
            r"^merge\..*\.driver$",
        ])?;
        let names = drivers.out.split(|b| *b == 0).filter(|n| !n.is_empty());
        let mut settings: Vec<(OsString, &str)> =
            names.map(|n| (path_of(n), USUAL_MERGE)).collect();
        for (name, value) in [
            // Would run filters, which are programs as well.
            ("merge.renormalize", "false"),
            ("gc.auto", "0"),
            ("core.fsmonitor", "false"),
        ] {
            settings.push((name.into(), value));
        }
        g.env
            .push(("GIT_CONFIG_COUNT".into(), settings.len().to_string().into()));
        for (i, (name, value)) in settings.into_iter().enumerate() {
            g.env.push((format!("GIT_CONFIG_KEY_{i}").into(), name));
            g.env
                .push((format!("GIT_CONFIG_VALUE_{i}").into(), value.into()));
        }
        Ok(g)
    }

    /// Takes the rules of a commit for how certain files are merged.
    fn follow_attributes(&mut self, commit: &str) -> Result<(), Problem> {
        if self.version >= GIT_WITH_ATTRIBUTES {
            self.env.push(("GIT_ATTR_SOURCE".into(), commit.into()));
            return Ok(());
        }
        let r = self.git(&["ls-tree", "-r", "-z", "--name-only", commit])?;
        for name in r.out.split(|b| *b == 0) {
            if name != b".gitattributes" && !name.ends_with(b"/.gitattributes") {
                continue;
            }
            let path = PathBuf::from(path_of(name));
            let inside = path.components();
            if !{ inside }.all(|c| matches!(c, std::path::Component::Normal(_))) {
                continue;
            }
            let mut blob = OsString::from(format!("{commit}:"));
            blob.push(&path);
            let mut c = self.command(&["cat-file", "blob"]);
            c.arg(blob);
            let to = self.dir.join(path);
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(to, run(c, None)?.out)?;
        }
        Ok(())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = command();
        c.current_dir(&self.dir).args(args);
        c.envs(self.env.iter().map(|(k, v)| (k, v)));
        c
    }

    fn git(&self, args: &[&str]) -> Result<Output, Problem> {
        run(self.command(args), None)
    }

    fn feed(&self, args: &[&str], lines: &[String]) -> Result<Output, Problem> {
        let input = lines.iter().flat_map(|l| [l.as_str(), "\n"]);
        run(
            self.command(args),
            Some(input.collect::<String>().into_bytes()),
        )
    }

    /// The commit behind a name, if there is one here.
    fn commit(&self, name: &str) -> Result<Option<String>, Problem> {
        let name = format!("{name}^{{commit}}");
        let r = self.git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ])?;
        let id = String::from_utf8_lossy(&r.out).trim().to_owned();
        Ok(Some(id).filter(|id| r.ok && !id.is_empty()))
    }

    /// The commit that GitHub names, if it is here. A name from there never
    /// reaches git, only the number of a commit.
    fn commit_of(&self, p: &Pull) -> Result<Option<String>, Problem> {
        if p.head.is_empty() || !p.head.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        self.commit(&p.head)
    }

    /// Whether `new` has everything that `old` has.
    fn contains(&self, new: &str, old: &str) -> Result<bool, Problem> {
        Ok(self.git(&["merge-base", "--is-ancestor", old, new])?.ok)
    }

    fn tree(&self, commit: &str) -> Result<String, Problem> {
        self.setting(&["rev-parse", &format!("{commit}^{{tree}}")])
    }

    /// The same for many, with one process.
    fn trees(&self, commits: &[&str]) -> Result<Vec<String>, Problem> {
        let lines: Vec<String> = commits.iter().map(|c| format!("{c}^{{tree}}")).collect();
        let r = self.feed(&["cat-file", "--batch-check=%(objectname)"], &lines)?;
        let out = String::from_utf8_lossy(&r.out);
        Ok(out.lines().map(str::to_owned).collect())
    }

    /// Makes commits of its own from a tree and parents, all with one process.
    /// Nothing in the repository leads to them.
    fn new_commits(&self, all: &[(&str, Vec<&str>)]) -> Result<Vec<String>, Problem> {
        if all.is_empty() {
            return Ok(Vec::new());
        }
        let folder = self.dir.join("../commits");
        fs::create_dir_all(&folder)?;
        let mut paths = Vec::new();
        for (i, (tree, parents)) in all.iter().enumerate() {
            let parents: String = parents.iter().map(|p| format!("parent {p}\n")).collect();
            let text = format!(
                "tree {tree}\n{parents}author prlane <prlane> 0 +0000\n\
                 committer prlane <prlane> 0 +0000\n\nx\n"
            );
            fs::write(folder.join(i.to_string()), text)?;
            paths.push(format!("../commits/{i}"));
        }
        let args = [
            "hash-object",
            "-t",
            "commit",
            "-w",
            "--no-filters",
            "--stdin-paths",
        ];
        let r = self.feed(&args, &paths)?;
        let out = String::from_utf8_lossy(&r.out);
        let ids: Vec<String> = out.lines().map(str::to_owned).collect();
        if !r.ok || ids.len() != all.len() {
            return Err(Problem::Failed(first_line(&r.err)));
        }
        Ok(ids)
    }

    fn setting(&self, args: &[&str]) -> Result<String, Problem> {
        let r = self.git(args)?;
        Ok(String::from_utf8_lossy(&r.out).trim().to_owned())
    }

    /// Tries each merge. `None` where git cannot.
    fn merges(&self, pairs: &[(String, String)]) -> Result<Vec<Option<Merge>>, Problem> {
        let mut out: Vec<Option<Merge>> = Vec::new();
        while out.len() < pairs.len() {
            let rest = &pairs[out.len()..];
            let lines: Vec<String> = rest.iter().map(|(a, b)| format!("{a} {b}")).collect();
            let args = [
                "merge-tree",
                "--write-tree",
                "--stdin",
                "-z",
                "--name-only",
                "--messages",
            ];
            let r = self.feed(&args, &lines)?;
            let mut done = read_merges(&strings(&r.out));
            done.truncate(rest.len());
            let complete = done.len() == rest.len();
            out.extend(done.into_iter().map(Some));
            // It gave up at the next one, so that is left out.
            if !complete {
                out.push(None);
            }
        }
        Ok(out)
    }

    /// What differs between two trees, for each pair of them.
    fn changes(&self, trees: &[(String, String)]) -> Result<Vec<Changes>, Problem> {
        let lines: Vec<String> = trees.iter().map(|(a, b)| format!("{a} {b}")).collect();
        let args = [
            "diff-tree",
            "--stdin",
            "-r",
            "-z",
            "--no-renames",
            "--name-status",
            "--ignore-submodules=none",
        ];
        let r = self.feed(&args, &lines)?;
        if !r.ok {
            return Err(Problem::Failed(first_line(&r.err)));
        }
        let mut out: Vec<Changes> = Vec::new();
        let mut parts = strings(&r.out).into_iter();
        while let Some(p) = parts.next() {
            // The two trees on a line of their own, then "M", "A", "D" or "T"
            // before each path.
            let (heads, state) = p.rsplit_once('\n').unwrap_or(("", p.as_str()));
            let new = heads.lines().filter(|l| !l.is_empty());
            out.extend(new.map(|_| Changes::default()));
            let (false, Some(c)) = (state.is_empty(), out.last_mut()) else {
                continue;
            };
            let to = match state {
                "A" => &mut c.added,
                "D" => &mut c.deleted,
                _ => &mut c.changed,
            };
            to.insert(parts.next().unwrap_or_default());
        }
        if out.len() != trees.len() {
            return Err(Problem::Failed("git diff-tree".into()));
        }
        Ok(out)
    }
}

/// The commits of branches that their base does not have.
#[derive(Default)]
struct History(HashMap<String, (Vec<String>, Vec<String>)>);

impl Git {
    /// With its parents and the files it changed, for each commit.
    fn history(&self, base: &str, tips: &[&str]) -> Result<History, Problem> {
        let mut lines: Vec<String> = tips.iter().map(|t| (*t).to_owned()).collect();
        lines.push(format!("^{base}"));
        let r = self.feed(&["rev-list", "--parents", "--stdin"], &lines)?;
        if !r.ok {
            return Err(Problem::Failed(first_line(&r.err)));
        }
        let mut all = History::default();
        let mut commits = Vec::new();
        for line in String::from_utf8_lossy(&r.out).lines() {
            let mut ids = line.split(' ').map(str::to_owned);
            let Some(id) = ids.next() else { continue };
            commits.push(id.clone());
            all.0.insert(id, (ids.collect(), Vec::new()));
        }
        let args = [
            "diff-tree",
            "--stdin",
            "-c",
            "-r",
            "-z",
            "--root",
            "--no-renames",
            "--name-only",
            "--ignore-submodules=none",
        ];
        let r = self.feed(&args, &commits)?;
        if !r.ok {
            return Err(Problem::Failed(first_line(&r.err)));
        }
        let mut now = String::new();
        for p in strings(&r.out).into_iter().filter(|p| !p.is_empty()) {
            if all.0.contains_key(&p) {
                now = p;
            } else if let Some((_, files)) = all.0.get_mut(&now) {
                files.push(p);
            }
        }
        Ok(all)
    }
}

impl History {
    /// This commit and all before it, as far as they are known.
    fn until<'a>(&'a self, tip: &'a str) -> HashSet<&'a str> {
        let mut out = HashSet::new();
        let mut next = vec![tip];
        while let Some(id) = next.pop() {
            if let Some((parents, _)) = self.0.get(id)
                && out.insert(id)
            {
                next.extend(parents.iter().map(String::as_str));
            }
        }
        out
    }

    /// Every file that a commit on the way to this one changed, also when a
    /// later one took it back.
    fn touched(&self, tip: &str) -> BTreeSet<String> {
        let all = self.until(tip).into_iter();
        all.flat_map(|id| &self.0[id].1).cloned().collect()
    }
}

/// One merge after the other: whether it is clean, the tree, the files with a
/// conflict, nothing, then for each message the number of its files, those
/// files, its kind, and its text, and nothing again.
fn read_merges(parts: &[String]) -> Vec<Merge> {
    let mut out = Vec::new();
    let mut parts = parts.iter();
    // The last one is not there completely when git gave up in it.
    while let Some(m) = read_merge(&mut parts) {
        out.push(m);
    }
    out
}

/// Where a file stands in the way of a folder, git puts the name of the commit
/// behind it.
fn plain_name(path: &str) -> String {
    let cut = path.rsplit_once('~').filter(|(_, end)| {
        let id = end.split('_').next().unwrap_or_default();
        id.len() >= 40 && id.bytes().all(|b| b.is_ascii_hexdigit())
    });
    clean(cut.map_or(path, |(name, _)| name))
}

fn read_merge<'a>(parts: &mut impl Iterator<Item = &'a String>) -> Option<Merge> {
    let clean_merge = parts.next().filter(|s| !s.is_empty())? == "1";
    let tree = parts.next()?.clone();
    let mut names = BTreeSet::new();
    loop {
        let p = parts.next()?;
        if p.is_empty() {
            break;
        }
        names.insert(plain_name(p));
    }
    let mut files = BTreeSet::new();
    let mut told = HashSet::new();
    loop {
        let count = parts.next()?;
        if count.is_empty() {
            break;
        }
        // Advice about submodules stands where the end should be.
        let Ok(count) = count.parse::<usize>() else {
            break;
        };
        let paths: Vec<&String> = parts.by_ref().take(count).collect();
        let group = parts.next()?;
        let said = parts.next()?;
        // It may also find a way by itself, and says so in the same words.
        if clean_merge || !group.starts_with("CONFLICT") {
            continue;
        }
        // "CONFLICT (add/add): Merge conflict in a.txt". Without it in the
        // text, the name of the group has to do.
        let kind = [said, group].into_iter().find_map(|s| {
            let (kind, _) = s.strip_prefix("CONFLICT (")?.split_once(')')?;
            Some(kind)
        });
        let kind = kind.unwrap_or("other");
        told.extend(paths.iter().map(|p| plain_name(p)));
        // The first is the one in question, the rest are where it came from.
        for path in paths.into_iter().take(1) {
            files.insert(File {
                path: plain_name(path),
                kind: clean(kind),
            });
        }
    }
    // One word is enough for a submodule. Of others, the second says more.
    let module = |f: &File| File {
        kind: "submodule".into(),
        ..f.clone()
    };
    let all = files.clone();
    files.retain(|f| !(f.kind.starts_with("submodule ") && all.contains(&module(f))));
    let more = |f: &File| files.iter().any(|o| o.path == f.path && o.kind != f.kind);
    let less: Vec<File> = files
        .iter()
        .filter(|f| f.kind == "content" && more(f))
        .cloned()
        .collect();
    files.retain(|f| !less.contains(f));
    if !clean_merge {
        for n in names {
            if !told.contains(&n) {
                files.insert(File {
                    path: n,
                    kind: "other".into(),
                });
            }
        }
    }
    Some(Merge { tree, files })
}

/// What a branch does to its base.
#[derive(Clone, Debug, Default, PartialEq)]
struct Changes {
    /// By any of its commits. A change that the base has as well, or that was
    /// taken back, can still conflict.
    touched: BTreeSet<String>,
    /// A clone can lack what `touched` is made of. Then it may be anything.
    unknown: bool,
    added: BTreeSet<String>,
    deleted: BTreeSet<String>,
    changed: BTreeSet<String>,
}

impl Changes {
    fn all(&self) -> impl Iterator<Item = &String> {
        let now = self.added.iter().chain(&self.deleted).chain(&self.changed);
        now.chain(&self.touched)
    }

    /// Whether a merge of both can have a conflict at all. Trying it takes much
    /// longer than looking at the names.
    fn meets(&self, other: &Changes) -> bool {
        if self.unknown || other.unknown {
            return true;
        }
        let theirs: HashSet<&str> = other.all().map(String::as_str).collect();
        self.all().any(|p| theirs.contains(p.as_str()))
            || self.is_in_the_way(other)
            || other.is_in_the_way(self)
            || self.moves_away_from(other)
            || other.moves_away_from(self)
    }

    /// A file here where the other one has a folder.
    fn is_in_the_way(&self, other: &Changes) -> bool {
        let folders: HashSet<&str> = other.all().flat_map(|p| folders(p)).collect();
        self.all().any(|p| folders.contains(p.as_str()))
    }

    /// When a folder moves, git moves new files along, and says so.
    fn moves_away_from(&self, other: &Changes) -> bool {
        if self.added.is_empty() {
            return false;
        }
        let left: HashSet<&str> = self.deleted.iter().flat_map(|p| folders(p)).collect();
        let top = self.deleted.iter().any(|p| !p.contains('/'));
        let new = other.added.iter();
        top && !other.added.is_empty() || new.flat_map(|p| folders(p)).any(|f| left.contains(f))
    }
}

/// All folders above a file.
fn folders(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(i, _)| &path[..i])
}

/// `owner/name` from the address of a remote, whatever its form.
fn slug(url: &str) -> Option<String> {
    let url = url.trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let mut parts = url.rsplit(['/', ':']);
    let name = parts.next().filter(|s| !s.is_empty())?;
    let owner = parts.next().filter(|s| !s.is_empty())?;
    Some(format!("{owner}/{name}").to_lowercase())
}

/// Whether the address leads to this host. A name without a dot is one from
/// the settings of ssh, such as `git@work:owner/name`, and could be any.
fn is_at(url: &str, host: &str) -> bool {
    let place = match url.split_once("://") {
        Some(("file", _)) => return false,
        Some((_, rest)) => rest.split('/').next().unwrap_or_default(),
        // `C:\` is a drive.
        None => match url.split_once(':') {
            Some((place, _)) if place.len() > 1 && !place.contains(['/', '\\']) => place,
            _ => return false,
        },
    };
    let place = place.rsplit_once('@').map_or(place, |(_, p)| p);
    let place = place.split(':').next().unwrap_or_default().to_lowercase();
    let host = host.to_lowercase();
    let alias = !url.starts_with("http") && !place.contains('.');
    place == host || place.ends_with(&format!(".{host}")) || alias
}

/// The repositories on `host` that this clone knows, `origin` and `upstream`
/// first.
pub fn repositories(dir: &Path, scratch: &Path, host: &str) -> Result<Vec<String>, Problem> {
    let mut all = remotes(&Git::open(dir, scratch)?)?;
    all.retain(|(_, url)| is_at(url, host));
    all.sort_by_key(|(name, _)| match name.as_str() {
        "origin" => 0,
        "upstream" => 1,
        _ => 2,
    });
    let mut out: Vec<String> = Vec::new();
    for s in all.iter().filter_map(|(_, url)| slug(url)) {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

/// Names and addresses.
fn remotes(g: &Git) -> Result<Vec<(String, String)>, Problem> {
    let urls = g.git(&["config", "-z", "--get-regexp", r"^remote\..*\.url$"])?;
    let all = strings(&urls.out).into_iter().filter_map(|s| {
        let (name, url) = s.split_once('\n')?;
        let name = name.strip_prefix("remote.")?.strip_suffix(".url")?;
        Some((name.to_owned(), url.to_owned()))
    });
    Ok(all.collect())
}

/// Something to compare.
struct Item {
    side: Side,
    commit: String,
    /// Of a pull request that goes elsewhere.
    base: Option<String>,
    at: Ts,
    gone: bool,
    /// Asked for by name, so nothing speaks against it.
    named: bool,
    mine: bool,
    /// The one that everything goes to. Worth a word only when it has commits
    /// of its own.
    is_base: bool,
}

/// One that goes to its base, and what comes of it.
struct Found {
    item: Item,
    base: usize,
    merge: Merge,
}

struct Base {
    /// As people write it: `origin/main`.
    name: String,
    commit: String,
    tree: String,
}

/// The branch that everything goes to.
struct Target {
    /// As people write it: `origin/main`.
    name: String,
    /// Without the remote.
    branch: String,
    commit: String,
}

/// Where pull requests go. In the clone of a fork that is not `origin`, and the
/// main branch of a fork can be old.
fn home<'a>(remotes: &'a [(String, String)], ask: &Ask) -> &'a str {
    let goes_to = |all: &[Pull]| -> BTreeSet<&'a str> {
        let of = |s: String| all.iter().any(|p| p.repo.eq_ignore_ascii_case(&s));
        let to = |url: &str| slug(url).is_some_and(of);
        let those = remotes.iter().filter(|(_, url)| to(url));
        those.map(|(name, _)| name.as_str()).collect()
    };
    let all = [goes_to(&ask.mine), goes_to(&ask.others)];
    let first = all.iter().find(|names| !names.is_empty());
    let other = first.filter(|names| !names.contains("origin"));
    other.and_then(|names| names.first()).unwrap_or(&"origin")
}

fn find_base(g: &Git, asked: Option<&str>, home: &str) -> Result<Target, Problem> {
    let target = |name: &str, remote: bool, commit| Target {
        name: name.to_owned(),
        branch: match name.split_once('/') {
            Some((_, branch)) if remote => branch.to_owned(),
            _ => name.to_owned(),
        },
        commit,
    };
    if let Some(name) = asked {
        let id = g.commit(name)?;
        let id = id.ok_or_else(|| Problem::Unknown(clean(name)))?;
        // A name with a slash may be a branch here.
        let local = g.commit(&format!("refs/heads/{name}"))?.is_some();
        let remote = !local && g.commit(&format!("refs/remotes/{name}"))?.is_some();
        return Ok(target(name, remote, id));
    }
    let head = |at: &str| g.setting(&["symbolic-ref", "--quiet", &format!("{at}HEAD")]);
    let usual = |at: &str| USUAL_BASES.map(|b| format!("{at}{b}"));
    let origin = "refs/remotes/origin/";
    let of_origin = head(origin)?;
    let mut names = Vec::new();
    if home != "origin" {
        // Only a clone writes down the main branch, and a fork has the same.
        let at = format!("refs/remotes/{home}/");
        names.extend([head(&at)?, of_origin.replacen(origin, &at, 1)]);
        names.extend(usual(&at));
    }
    names.push(of_origin);
    let names = names.into_iter().chain(usual(origin));
    for name in names.chain(usual("refs/heads/")).filter(|n| !n.is_empty()) {
        if let Some(id) = g.commit(&name)? {
            let remote = name.strip_prefix("refs/remotes/");
            let short = remote.or(name.strip_prefix("refs/heads/")).unwrap_or(&name);
            return Ok(target(short, remote.is_some(), id));
        }
    }
    Err(Problem::NoBase)
}

/// What a branch of mine is by now. Its pull request may have got commits from
/// another machine. Nothing when those are not here.
fn newest(g: &Git, local: &str, pr: Option<&&Pull>) -> Result<Option<String>, Problem> {
    let Some(p) = pr.filter(|p| !p.head.is_empty() && p.head != local) else {
        return Ok(Some(local.to_owned()));
    };
    let Some(head) = g.commit_of(p)? else {
        return Ok(None);
    };
    // Else it has commits that are not pushed yet, or was rebased here.
    let behind = g.contains(&head, local)?;
    Ok(Some(if behind { head } else { local.to_owned() }))
}

/// Whether a local branch is only a copy of a pull request of someone else,
/// also an old one, such as after a review.
fn is_copy(g: &Git, local: &str, upstream: &str, p: &Pull) -> bool {
    let has = |new: &str, old: &str| g.contains(new, old).unwrap_or(false);
    let Ok(Some(head)) = g.commit_of(p) else {
        return false;
    };
    // They may have rebased it since.
    let follows = || !upstream.is_empty() && g.commit(upstream) == Ok(Some(head.clone()));
    has(&head, local) || follows() && !has(local, &head)
}

/// Local branches, and my pull requests whose branch is not here.
fn items(g: &Git, ask: &Ask, base: &Target, left: &mut Vec<Left>) -> Result<Vec<Item>, Problem> {
    let slugs: Vec<String> = remotes(g)?.iter().filter_map(|(_, u)| slug(u)).collect();
    let here = |p: &&Pull| slugs.contains(&p.repo.to_lowercase());
    let mine: Vec<&Pull> = ask.mine.iter().filter(here).collect();
    let format = "--format=%(refname)%00%(objectname)%00%(committerdate:unix)%00%(upstream)%00%(upstream:track)%00%(HEAD)";
    let r = g.git(&["for-each-ref", format, "refs/heads"])?;
    if !r.ok {
        return Err(Problem::Failed(first_line(&r.err)));
    }
    let heads: HashSet<&str> = mine.iter().map(|p| p.branch.as_str()).collect();
    // One on top of another branch of mine goes where that one goes.
    let elsewhere = |p: &Pull| {
        let same = base.branch == p.base;
        (!same && !heads.contains(p.base.as_str())).then(|| p.base.clone())
    };
    let side = |branch: &str, p: Option<&&Pull>| Side {
        branch: clean(branch),
        pr: p.map(|p| p.number),
        url: p.map(|p| p.url.clone()),
        author: p.map(|p| p.author.clone()).filter(|a| !a.is_empty()),
        title_untrusted: p.filter(|p| !p.author.is_empty()).map(|p| p.title.clone()),
    };
    let mut out = Vec::new();
    let mut wanted: HashSet<&str> = ask.only.iter().map(String::as_str).collect();
    let mut on_a_branch = false;
    // Branches here that are not compared, because the pull request is.
    let mut copies: HashSet<String> = HashSet::new();
    for line in String::from_utf8_lossy(&r.out).lines() {
        let [name, commit, at, upstream, track, head] = line.split('\0').collect::<Vec<_>>()[..]
        else {
            continue;
        };
        let name = name.strip_prefix("refs/heads/").unwrap_or(name);
        let current = head == "*";
        on_a_branch |= current;
        let named = wanted.remove(name) | (current && wanted.remove("HEAD"));
        // One branch can go to several places, such as main and a release.
        let mut prs: Vec<Option<&&Pull>> =
            mine.iter().filter(|p| p.branch == name).map(Some).collect();
        if prs.is_empty() {
            let mut same = ask.others.iter().filter(here).filter(|p| p.branch == name);
            if !named && same.any(|p| is_copy(g, commit, upstream, p)) {
                copies.insert(clean(name));
                continue;
            }
            prs.push(None);
        }
        for pr in prs {
            let Some(commit) = newest(g, commit, pr)? else {
                left.push(Left {
                    side: side(name, pr),
                    why: Why::NotFetched,
                    named,
                });
                copies.insert(clean(name));
                continue;
            };
            out.push(Item {
                side: side(name, pr),
                commit,
                base: pr.and_then(|p| elsewhere(p)),
                at: at.parse().unwrap_or(0),
                gone: track == "[gone]" && pr.is_none(),
                named,
                mine: true,
                is_base: base.branch == name && !named,
            });
        }
    }
    if !on_a_branch && wanted.remove("HEAD") {
        let commit = g.commit("HEAD")?;
        out.push(Item {
            side: side("HEAD", None),
            commit: commit.ok_or_else(|| Problem::Unknown("HEAD".into()))?,
            base: None,
            at: ask.now,
            gone: false,
            named: true,
            mine: true,
            is_base: false,
        });
    }
    let mut local: HashSet<String> = out.iter().map(|i| i.side.branch.clone()).collect();
    local.extend(copies);
    let absent = mine.iter().filter(|p| !local.contains(&clean(&p.branch)));
    let others = ask.others.iter().filter(here);
    for p in absent.copied().chain(others) {
        let side = side(&p.branch, Some(&p));
        let mine = p.author.is_empty();
        let named = mine && wanted.remove(p.branch.as_str());
        match g.commit_of(p)? {
            Some(commit) => out.push(Item {
                side,
                commit,
                base: elsewhere(p),
                at: ask.now,
                gone: false,
                named,
                mine,
                is_base: false,
            }),
            None => left.push(Left {
                side,
                why: Why::NotFetched,
                named,
            }),
        }
    }
    // A commit, or a branch of a remote.
    for name in ask.only.iter().filter(|n| wanted.contains(n.as_str())) {
        let commit = g.commit(name)?;
        out.push(Item {
            side: side(name, None),
            commit: commit.ok_or_else(|| Problem::Unknown(clean(name)))?,
            base: None,
            at: ask.now,
            gone: false,
            named: true,
            mine: true,
            is_base: false,
        });
    }
    Ok(out)
}

pub fn check(ask: &Ask) -> Result<Report, Problem> {
    let mut g = Git::open(&ask.dir, &ask.scratch)?;
    let remotes = remotes(&g)?;
    let home = home(&remotes, ask);
    let target = find_base(&g, ask.base.as_deref(), home)?;
    let mut left: Vec<Left> = Vec::new();
    let mut items = items(&g, ask, &target, &mut left)?;
    g.follow_attributes(&target.commit)?;
    // The newest first, so that the oldest go when there are too many.
    items.sort_by(|a, b| (b.named, b.at, &a.side.branch).cmp(&(a.named, a.at, &b.side.branch)));
    let mut kept = 0;
    items.retain(|i| {
        let quiet = i.mine && !i.named && i.side.pr.is_none() && !i.is_base;
        let why = match i {
            i if quiet && i.gone => Why::Gone,
            i if quiet && i.at < ask.now - OLD_SECS => Why::Old,
            i if i.mine && !i.is_base && kept == MAX_BRANCHES => Why::TooMany,
            i => {
                kept += usize::from(i.mine && !i.is_base);
                return true;
            }
        };
        left.push(Left {
            side: i.side.clone(),
            why,
            named: i.named,
        });
        false
    });

    let mut names: Vec<String> = remotes.iter().map(|(name, _)| name.clone()).collect();
    names.sort_by_key(|n| (n != home, n != "origin"));
    let mut bases: Vec<Base> = Vec::new();
    let mut base_of: Vec<usize> = Vec::new();
    bases.push(Base {
        tree: g.tree(&target.commit)?,
        name: target.name,
        commit: target.commit,
    });
    let mut there = Vec::new();
    for i in items {
        let at = match i.base.as_ref().filter(|_| ask.base.is_none()) {
            None => Some(0),
            Some(branch) => base_at(&g, &names, branch, &mut bases)?,
        };
        if let Some(at) = at {
            base_of.push(at);
            there.push(i);
        } else {
            left.push(Left {
                side: i.side,
                why: Why::NotFetched,
                named: i.named,
            });
        }
    }
    let items = there;

    // Each one alone first, as it will be once it is merged.
    let onto = items.iter().zip(&base_of);
    let onto: Vec<_> = onto
        .map(|(i, b)| (bases[*b].commit.clone(), i.commit.clone()))
        .collect();
    let alone = g.merges(&onto)?;
    // Only those that conflict. Asked for by name, that is worth knowing in any
    // case. One with a pull request may be merged since the board was saved.
    let doubtful: Vec<(&str, &str)> = items
        .iter()
        .zip(&onto)
        .zip(&alone)
        .filter(|((i, _), m)| {
            let conflicts = m.as_ref().is_some_and(|m| !m.files.is_empty());
            conflicts && i.mine && !i.named && !i.is_base && i.base.is_none()
        })
        .map(|((_, (base, tip)), _)| (base.as_str(), tip.as_str()))
        .collect();
    // Without an answer they stay conflicts.
    let merged = merged_before(&g, &doubtful).unwrap_or_default();
    let mut found: Vec<Found> = Vec::new();
    for ((item, base), merge) in items.into_iter().zip(base_of).zip(alone) {
        let why = match merge {
            None => Why::CannotCompare,
            Some(m) if m.files.is_empty() && m.tree == bases[base].tree => Why::Merged,
            Some(_) if base == 0 && !item.named && merged.contains(&item.commit) => Why::Merged,
            Some(merge) => {
                found.push(Found { item, base, merge });
                continue;
            }
        };
        if !item.is_base {
            left.push(Left {
                side: item.side,
                why,
                named: item.named,
            });
        }
    }
    let trees: Vec<_> = found
        .iter()
        .map(|f| (bases[f.base].tree.clone(), f.merge.tree.clone()))
        .collect();
    let mut changes = g.changes(&trees)?;
    for (at, base) in bases.iter().enumerate() {
        let here = || found.iter().zip(0..).filter(|(f, _)| f.base == at);
        let tips: Vec<&str> = here().map(|(f, _)| f.item.commit.as_str()).collect();
        if tips.len() > 1 {
            let history = g.history(&base.commit, &tips).ok();
            for (f, i) in here() {
                match &history {
                    Some(h) => changes[i].touched = h.touched(&f.item.commit),
                    None => changes[i].unknown = true,
                }
            }
        }
    }

    let focus = |i: &Item| ask.only.is_empty() || i.named;
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut count = 0;
    for a in 0..found.len() {
        for b in a + 1..found.len() {
            let (x, y) = (&found[a], &found[b]);
            let mine = x.item.mine || y.item.mine;
            if x.base != y.base || !mine || !(focus(&x.item) || focus(&y.item)) {
                continue;
            }
            count += 1;
            if x.item.commit != y.item.commit && changes[a].meets(&changes[b]) {
                pairs.push((a, b));
            }
        }
    }
    // One of them is merged, and then the other. The first is a commit on top
    // of the base by then, unless it conflicts there.
    let first: BTreeSet<usize> = pairs.iter().flat_map(|(a, b)| [*a, *b]).collect();
    let first: Vec<usize> = first
        .into_iter()
        .filter(|i| found[*i].merge.files.is_empty())
        .collect();
    let commits: Vec<_> = first
        .iter()
        .map(|i| {
            let f = &found[*i];
            let parents = vec![bases[f.base].commit.as_str(), f.item.commit.as_str()];
            (f.merge.tree.as_str(), parents)
        })
        .collect();
    let commits = g.new_commits(&commits)?;
    let ready: HashMap<usize, String> = first.into_iter().zip(commits).collect();
    let mut tries: Vec<usize> = Vec::new();
    let mut tried: Vec<(String, String)> = Vec::new();
    for (at, (a, b)) in pairs.iter().enumerate() {
        for (first, second) in [(a, b), (b, a)] {
            if let Some(id) = ready.get(first) {
                tries.push(at);
                tried.push((id.clone(), found[*second].item.commit.clone()));
            }
        }
        if !ready.contains_key(a) && !ready.contains_key(b) {
            tries.push(at);
            tried.push((found[*a].item.commit.clone(), found[*b].item.commit.clone()));
        }
    }
    let mut between: Vec<BTreeSet<File>> = vec![BTreeSet::new(); pairs.len()];
    for (at, m) in tries.into_iter().zip(g.merges(&tried)?) {
        let (a, b) = pairs[at];
        let Some(m) = m else {
            for Found { item, .. } in [&found[a], &found[b]] {
                let why = Why::CannotCompare;
                let side = item.side.clone();
                if !left.iter().any(|l| l.side == side && l.why == why) {
                    let named = item.named;
                    left.push(Left { side, why, named });
                }
            }
            continue;
        };
        between[at].extend(m.files);
    }
    // One that conflicts with the base does so in every pair. What the two do
    // to each other shows when both start from the same commit.
    let with_base = |i: usize| !found[i].merge.files.is_empty();
    let doubtful: Vec<usize> = (0..pairs.len())
        .filter(|at| with_base(pairs[*at].0) || with_base(pairs[*at].1))
        .filter(|at| !between[*at].is_empty())
        .collect();
    let of: Vec<(usize, usize)> = doubtful.iter().map(|at| pairs[*at]).collect();
    for (at, m) in doubtful
        .into_iter()
        .zip(side_by_side(&g, &found, &bases, &of)?)
    {
        let (a, b) = pairs[at];
        match m {
            Some(m) => between[at] = m.files,
            // Unknown, so only what neither has with the base.
            None => between[at].retain(|f| {
                let mut all = found[a].merge.files.iter().chain(&found[b].merge.files);
                all.all(|k| k.path != f.path)
            }),
        }
    }

    let mut conflicts: Vec<Clash> = Vec::new();
    for f in found.iter().filter(|f| f.item.mine && focus(&f.item)) {
        if !f.merge.files.is_empty() {
            conflicts.push(Clash {
                a: f.item.side.clone(),
                b: None,
                base: bases[f.base].name.clone(),
                files: f.merge.files.iter().cloned().collect(),
            });
        }
    }
    for ((a, b), files) in pairs.iter().zip(between) {
        if !files.is_empty() {
            let (x, y) = (&found[*a], &found[*b]);
            let (x, y) = if x.item.mine { (x, y) } else { (y, x) };
            conflicts.push(Clash {
                a: x.item.side.clone(),
                b: Some(y.item.side.clone()),
                base: bases[x.base].name.clone(),
                files: files.into_iter().collect(),
            });
        }
    }
    left.sort_by(|a, b| (a.why, &a.side.branch).cmp(&(b.why, &b.side.branch)));
    Ok(Report {
        base: clean(&bases[0].name),
        fetched_at: fetched_at(&g, &bases[0].commit),
        branches: found.into_iter().map(|f| f.item.side).collect(),
        pairs: count,
        conflicts,
        left_out: left,
    })
}

/// Those that were squashed or rebased into their base, which changed the same
/// lines again since then. No commit leads from one to the other, so this looks
/// for the place where the base got all of the branch. Takes pairs of a base and
/// a branch.
fn merged_before(g: &Git, pairs: &[(&str, &str)]) -> Result<HashSet<String>, Problem> {
    let mut out = HashSet::new();
    // Pull requests that go elsewhere are not among them, so there is one base.
    let Some((base, _)) = pairs.first() else {
        return Ok(out);
    };
    let mut starts = Vec::new();
    let mut sides = Vec::new();
    for (_, tip) in pairs {
        let start = g.setting(&["merge-base", base, tip])?;
        sides.push((g.tree(&start)?, g.tree(tip)?));
        starts.push(start);
    }
    let mut args = vec!["merge-base", "--octopus", base];
    args.extend(starts.iter().map(String::as_str));
    // A clone can lack what this is made of.
    let Ok(history) = g.history(&g.setting(&args)?, &[base]) else {
        return Ok(out);
    };
    let all = history.until(base);
    let mut tries: Vec<(String, String)> = Vec::new();
    let mut results: Vec<&str> = Vec::new();
    for (((_, tip), start), changes) in pairs.iter().zip(&starts).zip(g.changes(&sides)?) {
        let files: HashSet<&String> = changes.all().collect();
        let mut places: Vec<(usize, Reverse<usize>, &str)> = all
            .difference(&history.until(start))
            .map(|id| {
                let its = &history.0[*id].1;
                let same = its.iter().filter(|f| files.contains(f)).count();
                (same, Reverse(its.len()), *id)
            })
            .filter(|(same, ..)| *same > 0)
            .collect();
        // The one that brought the branch has most of its files, and few others.
        places.sort_unstable_by(|a, b| b.cmp(a));
        places.truncate(MAX_PLACES);
        for (.., id) in places {
            // One commit for all of it came from a merge into the one before.
            // Of several, the last has all.
            let before = history.0[id].0.first().map(String::as_str);
            for onto in before.into_iter().chain([id]) {
                tries.push((onto.to_owned(), (*tip).to_owned()));
                results.push(id);
            }
        }
    }
    let trees = g.trees(&results)?;
    let merges = g.merges(&tries)?.into_iter().zip(trees);
    for ((_, tip), (m, tree)) in tries.into_iter().zip(merges) {
        if m.is_some_and(|m| m.files.is_empty() && m.tree == tree) {
            out.insert(tip);
        }
    }
    Ok(out)
}

/// Where the branch of a remote stands in the list. It is added when it is new,
/// and nothing when it is not here.
fn base_at(
    g: &Git,
    remotes: &[String],
    branch: &str,
    bases: &mut Vec<Base>,
) -> Result<Option<usize>, Problem> {
    for remote in remotes {
        let name = format!("{remote}/{branch}");
        if let Some(at) = bases.iter().position(|b| b.name == name) {
            return Ok(Some(at));
        }
        if let Some(commit) = g.commit(&format!("refs/remotes/{name}"))? {
            let tree = g.tree(&commit)?;
            bases.push(Base { name, commit, tree });
            return Ok(Some(bases.len() - 1));
        }
    }
    Ok(None)
}

/// Merges the changes of two branches without what the base got since. When
/// they started from different commits, the changes of one are first put on the
/// start of the other. `None` where that does not work either way round.
fn side_by_side(
    g: &Git,
    found: &[Found],
    bases: &[Base],
    pairs: &[(usize, usize)],
) -> Result<Vec<Option<Merge>>, Problem> {
    let mut starts: HashMap<usize, String> = HashMap::new();
    for i in pairs.iter().flat_map(|(a, b)| [*a, *b]) {
        if let Entry::Vacant(e) = starts.entry(i) {
            let f = &found[i];
            e.insert(g.setting(&["merge-base", &bases[f.base].commit, &f.item.commit])?);
        }
    }
    let mut trees: HashMap<&str, String> = HashMap::new();
    let mut wanted: BTreeSet<(usize, &str)> = BTreeSet::new();
    for (a, b) in pairs {
        if starts[a] != starts[b] {
            wanted.extend([(*b, starts[a].as_str()), (*a, starts[b].as_str())]);
        }
    }
    for (i, _) in &wanted {
        for id in [&starts[i], &found[*i].item.commit] {
            if let Entry::Vacant(e) = trees.entry(id) {
                e.insert(g.tree(id)?);
            }
        }
    }
    // Moving from one start to another needs commits with nothing else before
    // them, or git would find the true history again.
    let from: BTreeSet<&str> = wanted.iter().map(|(i, _)| starts[i].as_str()).collect();
    let plain: Vec<_> = from.iter().map(|s| (trees[s].as_str(), vec![])).collect();
    let plain = g.new_commits(&plain)?;
    let roots: HashMap<&str, &str> = from
        .into_iter()
        .zip(plain.iter().map(String::as_str))
        .collect();
    let sides: Vec<_> = wanted
        .iter()
        .flat_map(|(i, to)| {
            let root = roots[starts[i].as_str()];
            [*to, &found[*i].item.commit].map(|c| (trees[c].as_str(), vec![root]))
        })
        .collect();
    let sides = g.new_commits(&sides)?;
    let merges: Vec<_> = sides
        .chunks(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect();
    let merges = wanted.into_iter().zip(g.merges(&merges)?);
    let clean: Vec<_> = merges
        .filter_map(|(key, m)| Some((key, m.filter(|m| m.files.is_empty())?.tree)))
        .collect();
    let commits: Vec<_> = clean
        .iter()
        .map(|((_, to), tree)| (tree.as_str(), vec![*to]))
        .collect();
    let commits = g.new_commits(&commits)?;
    let moved: HashMap<(usize, &str), String> =
        clean.iter().map(|(key, _)| *key).zip(commits).collect();
    let both: Vec<Option<(String, String)>> = pairs
        .iter()
        .map(|(a, b)| {
            let (x, y) = (&found[*a].item.commit, &found[*b].item.commit);
            if starts[a] == starts[b] {
                return Some((x.clone(), y.clone()));
            }
            let there = |i: &usize, to: &usize| moved.get(&(*i, starts[to].as_str())).cloned();
            let first = there(b, a).map(|y| (x.clone(), y));
            first.or_else(|| there(a, b).map(|x| (x, y.clone())))
        })
        .collect();
    let known: Vec<_> = both.iter().flatten().cloned().collect();
    let mut done = g.merges(&known)?.into_iter();
    let all = both
        .into_iter()
        .map(|p| p.and_then(|_| done.next().flatten()));
    Ok(all.collect())
}

/// When this commit came from the remote. Git writes what it got into a file,
/// one for each work tree, and empties it before it tries.
fn fetched_at(g: &Git, base: &str) -> Option<Ts> {
    let place = |what: &[&str]| {
        let args = [&["rev-parse", "--path-format=absolute"], what].concat();
        let r = g.git(&args).ok()?;
        Some(PathBuf::from(path_of(r.out.strip_suffix(b"\n")?)))
    };
    let common = place(&["--git-common-dir"])?;
    let trees = fs::read_dir(common.join("worktrees"));
    let trees = trees.into_iter().flatten().flatten().map(|e| e.path());
    let times = trees.chain([common]).filter_map(|dir| {
        let file = dir.join("FETCH_HEAD");
        let has = fs::read_to_string(&file).ok()?.contains(base);
        let at = fs::metadata(file).ok()?.modified().ok()?;
        let at = at.duration_since(std::time::UNIX_EPOCH).ok()?;
        has.then_some(at.as_secs() as Ts)
    });
    times.max()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::files::tests::temp;
    use std::collections::BTreeMap;

    const NOW: Ts = 1_800_000_000;

    /// A real repository of its own, with nobody's settings.
    pub struct Repo {
        pub dir: PathBuf,
        scratch: PathBuf,
        now: Ts,
    }

    impl Repo {
        pub fn new(name: &str) -> Repo {
            let at = temp(&format!("git {name}")).data_dir().to_owned();
            let _ = fs::remove_dir_all(&at);
            let r = Repo {
                dir: at.join("clone"),
                scratch: at.join("own"),
                now: NOW,
            };
            fs::create_dir_all(&r.dir).unwrap();
            fs::create_dir_all(&r.scratch).unwrap();
            r.git(&["init", "-q", "-b", "main"]);
            r.write("base.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
            r.write("keep.txt", "k\n");
            r.commit("start");
            r
        }

        fn command(&self, args: &[&str]) -> Output {
            let mut c = command();
            c.current_dir(&self.dir)
                .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_COMMITTER_DATE", format!("{} +0000", self.now))
                .env("GIT_AUTHOR_DATE", format!("{} +0000", self.now));
            run(c, None).unwrap()
        }

        pub fn git(&self, args: &[&str]) -> String {
            let r = self.command(args);
            let out = String::from_utf8_lossy(&r.out).into_owned();
            assert!(r.ok, "{args:?}: {out}{}", r.err);
            out.trim().to_owned()
        }

        pub fn write(&self, path: &str, text: &str) {
            let p = self.dir.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }

        fn remove(&self, path: &str) {
            fs::remove_file(self.dir.join(path)).unwrap();
        }

        pub fn commit(&self, message: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        }

        /// A new branch from `from`, with one commit.
        pub fn branch(&self, name: &str, from: &str, edit: impl FnOnce(&Repo)) {
            self.git(&["checkout", "-q", "-b", name, from]);
            edit(self);
            self.commit(name);
            self.git(&["checkout", "-q", "main"]);
        }

        pub fn ask(&self) -> Ask {
            Ask {
                dir: self.dir.clone(),
                scratch: self.scratch.clone(),
                now: NOW,
                ..Ask::default()
            }
        }

        fn check(&self) -> Report {
            check(&self.ask()).unwrap()
        }

        fn is_clean_after(&self) {
            let rest: Vec<_> = fs::read_dir(&self.scratch).unwrap().collect();
            assert!(rest.is_empty(), "{rest:?}");
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.dir.parent().unwrap());
        }
    }

    /// "a+b: file kind", in order.
    fn short(r: &Report) -> Vec<String> {
        let line = |c: &Clash| {
            let mut names = vec![c.a.branch.clone()];
            names.push(c.b.as_ref().map_or(c.base.clone(), |b| b.branch.clone()));
            if c.b.is_some() {
                names.sort();
            }
            let files: Vec<String> = c
                .files
                .iter()
                .map(|f| format!("{} {}", f.path, f.kind))
                .collect();
            format!("{}: {}", names.join("+"), files.join(", "))
        };
        let mut all: Vec<String> = r.conflicts.iter().map(line).collect();
        all.sort();
        all
    }

    fn left(r: &Report) -> Vec<(&str, Why)> {
        r.left_out
            .iter()
            .map(|l| (l.side.branch.as_str(), l.why))
            .collect()
    }

    type Edit = fn(&Repo);

    /// Two branches, and what they do to each other.
    #[test]
    fn each_kind_of_conflict_is_found() {
        let line = |n: usize| -> Edit {
            match n {
                1 => |r| r.write("base.txt", "1\nA\n3\n4\n5\n6\n7\n8\n9\n"),
                2 => |r| r.write("base.txt", "1\nB\n3\n4\n5\n6\n7\n8\n9\n"),
                3 => |r| r.write("base.txt", "1\n2\nB\n4\n5\n6\n7\n8\n9\n"),
                _ => |r| r.write("base.txt", "1\n2\n3\n4\n5\n6\n7\n8\nB\n"),
            }
        };
        let cases: [(&str, Edit, Edit, &str); 14] = [
            ("the same line", line(1), line(2), "base.txt content"),
            ("the next line", line(1), line(3), "base.txt content"),
            ("far apart", line(1), line(9), ""),
            ("the same change", line(1), line(1), ""),
            ("other files", line(1), |r| r.write("keep.txt", "x\n"), ""),
            (
                "deleted",
                line(1),
                |r| r.remove("base.txt"),
                "base.txt modify/delete",
            ),
            (
                "both deleted",
                |r| r.remove("base.txt"),
                |r| r.remove("base.txt"),
                "",
            ),
            (
                "both new",
                |r| r.write("new", "a\n"),
                |r| r.write("new", "b\n"),
                "new add/add",
            ),
            (
                "both new and the same",
                |r| r.write("new", "a\n"),
                |r| r.write("new", "a\n"),
                "",
            ),
            (
                "renamed and changed",
                |r| {
                    r.git(&["mv", "base.txt", "moved.txt"]);
                },
                line(1),
                "",
            ),
            (
                "renamed and changed in the same line",
                |r| {
                    r.git(&["mv", "base.txt", "moved.txt"]);
                    r.write("moved.txt", "1\nA\n3\n4\n5\n6\n7\n8\n9\n");
                },
                line(2),
                "moved.txt content",
            ),
            (
                "renamed to two names",
                |r| {
                    r.git(&["mv", "base.txt", "one.txt"]);
                },
                |r| {
                    r.git(&["mv", "base.txt", "two.txt"]);
                },
                "base.txt rename/rename",
            ),
            (
                "renamed and deleted",
                |r| {
                    r.git(&["mv", "base.txt", "one.txt"]);
                },
                |r| r.remove("base.txt"),
                "one.txt rename/delete",
            ),
            (
                "a file and a folder",
                |r| r.write("lib", "x\n"),
                |r| r.write("lib/a", "x\n"),
                "lib file/directory",
            ),
        ];
        for (what, a, b, want) in cases {
            let r = Repo::new(&format!("kinds {what}"));
            r.branch("a", "main", a);
            r.branch("b", "main", b);
            let got = r.check();
            let want: Vec<String> = match want {
                "" => vec![],
                w => vec![format!("a+b: {w}")],
            };
            assert_eq!(short(&got), want, "{what}");
            assert_eq!((got.pairs, got.branches.len()), (1, 2), "{what}");
            r.is_clean_after();
        }
    }

    #[test]
    fn binary_files_and_odd_names() {
        let r = Repo::new("odd");
        let name = "ordner mit platz/ä ü;'1.bin";
        r.write(name, "\0\x01");
        r.commit("binary");
        r.branch("a", "main", |r| r.write(name, "\0\x02"));
        r.branch("b", "main", |r| r.write(name, "\0\x03"));
        assert_eq!(short(&r.check()), [format!("a+b: {name} binary")]);
    }

    /// Everything there is, with its content and the time of its last change.
    /// Git sets a new time on an object that it would have written again.
    fn everything(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
        let mut out = BTreeMap::new();
        for e in fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            // Asks for the file itself. Windows may still have an older time in
            // the folder.
            let m = fs::symlink_metadata(e.path()).unwrap();
            if m.is_dir() {
                out.insert(e.path(), (vec![], m.modified().unwrap()));
                out.extend(everything(&e.path()));
            } else {
                out.insert(
                    e.path(),
                    (fs::read(e.path()).unwrap(), m.modified().unwrap()),
                );
            }
        }
        out
    }

    /// In the middle of a merge, with changes that were not saved anywhere.
    #[test]
    fn nothing_in_the_repository_changes() {
        let r = Repo::new("untouched");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        r.branch("c", "main", |r| r.write("c", "c\n"));
        r.git(&["checkout", "-q", "a"]);
        assert!(!r.command(&["merge", "b"]).ok);
        r.write("staged", "s\n");
        r.git(&["add", "staged"]);
        r.write("staged", "changed again\n");
        r.write("untracked", "u\n");
        let before = everything(&r.dir);
        let refs = r.git(&["for-each-ref"]);
        // `git status` above may have written the index, so nothing after it.
        for only in [vec![], vec!["HEAD".to_owned()], vec!["nosuch".to_owned()]] {
            let _ = check(&Ask { only, ..r.ask() });
            let after = everything(&r.dir);
            let names = |all: &BTreeMap<PathBuf, _>| all.keys().cloned().collect::<Vec<_>>();
            assert_eq!(names(&before), names(&after));
            for (path, (content, at)) in &before {
                let object = path
                    .parent()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .ends_with("objects");
                assert!(after[path].0 == *content, "{path:?}");
                assert!(
                    object || after[path].1 == *at,
                    "{path:?}: {at:?}, {:?}",
                    after[path].1
                );
            }
        }
        assert_eq!(short(&r.check()), ["a+b: base.txt content"]);
        assert_eq!(r.git(&["for-each-ref"]), refs);
        r.is_clean_after();
    }

    #[test]
    fn conflicts_with_the_base_stand_beside_those_of_the_pairs() {
        let r = Repo::new("base");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        r.branch("c", "main", |r| {
            r.write("base.txt", "c\n");
            r.write("keep.txt", "c\n");
        });
        r.branch("d", "main", |r| r.write("keep.txt", "d\n"));
        r.write("base.txt", "main\n");
        r.commit("on");
        assert_eq!(
            short(&r.check()),
            [
                "a+b: base.txt content",
                "a+c: base.txt content",
                "a+main: base.txt content",
                "b+c: base.txt content",
                "b+main: base.txt content",
                "c+d: keep.txt content",
                "c+main: base.txt content",
            ]
        );
    }

    #[test]
    fn a_branch_on_top_of_another_is_no_conflict() {
        let r = Repo::new("stack");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "a", |r| r.write("base.txt", "b\n"));
        assert_eq!(short(&r.check()), Vec::<String>::new());
        // Changed below it after that.
        r.git(&["checkout", "-q", "a"]);
        r.write("base.txt", "a2\n");
        r.commit("a2");
        assert_eq!(short(&r.check()), ["a+b: base.txt content"]);
    }

    #[test]
    fn what_needs_no_look_is_left_out_with_a_reason() {
        let mut r = Repo::new("left");
        r.branch("merged", "main", |r| r.write("m", "m\n"));
        r.git(&["merge", "-q", "merged"]);
        r.branch("squashed", "main", |r| r.write("s", "s\n"));
        r.git(&["merge", "-q", "--squash", "squashed"]);
        r.commit("squash");
        r.branch("empty", "main", |_| {});
        r.now = NOW - OLD_SECS;
        r.branch("almost-old", "main", |r| r.write("base.txt", "x\n"));
        r.now -= 1;
        r.branch("old", "main", |r| r.write("base.txt", "y\n"));
        r.now = NOW;
        r.git(&["checkout", "-q", "--orphan", "alone"]);
        r.commit("alone");
        r.git(&["checkout", "-q", "main"]);
        // Its branch on the remote is gone.
        r.branch("gone", "main", |r| r.write("base.txt", "z\n"));
        r.git(&["config", "remote.origin.url", "https://example.com/o/r.git"]);
        r.git(&[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ]);
        r.git(&["config", "branch.gone.remote", "origin"]);
        r.git(&["config", "branch.gone.merge", "refs/heads/gone"]);
        let got = r.check();
        assert_eq!(
            left(&got),
            [
                ("empty", Why::Merged),
                ("merged", Why::Merged),
                ("squashed", Why::Merged),
                ("gone", Why::Gone),
                ("old", Why::Old),
                ("alone", Why::CannotCompare),
            ]
        );
        assert_eq!(got.branches.len(), 1);
        // Asked for by name, they are looked at.
        let only = vec!["old".to_owned(), "gone".to_owned()];
        let got = check(&Ask { only, ..r.ask() }).unwrap();
        assert_eq!(
            short(&got),
            [
                "almost-old+gone: base.txt content",
                "almost-old+old: base.txt content",
                "gone+old: base.txt content",
            ]
        );
    }

    /// GitHub squashes, and the branch stays here until somebody deletes it. The
    /// next change of the same lines must not bring it back as a conflict.
    #[test]
    fn a_squashed_branch_stays_merged_when_the_base_goes_on() {
        let r = Repo::new("squashed");
        r.write("ends.txt", "b\n}\n}\n");
        r.commit("ends");
        r.branch("squashed", "main", |r| r.write("base.txt", "a\n"));
        r.branch("rebased", "main", |r| {
            r.write("keep.txt", "1\n");
            r.commit("one");
            r.write("keep.txt", "2\n");
        });
        // Merged once more into the squashed commit, this one does not fit.
        r.branch("odd", "main", |r| r.write("ends.txt", "b\n}\n"));
        r.branch("more", "squashed", |r| r.write("base.txt", "more\n"));
        r.branch("open", "main", |r| r.write("base.txt", "open\n"));
        r.write("ends.txt", "}\n}\n");
        r.commit("before odd");
        for name in ["squashed", "odd"] {
            r.git(&["merge", "-q", "--squash", name]);
            r.commit(name);
        }
        r.git(&["cherry-pick", "main..rebased"]);
        for file in ["base.txt", "keep.txt", "ends.txt"] {
            r.write(file, "on\n");
        }
        r.commit("on");
        let got = r.check();
        // What was never merged is still told, also on top of what was.
        assert_eq!(
            short(&got),
            [
                "more+main: base.txt content",
                "more+open: base.txt content",
                "open+main: base.txt content",
            ]
        );
        let merged = ["odd", "rebased", "squashed"].map(|n| (n, Why::Merged));
        assert_eq!(left(&got), merged);
        // Pushed again, it does conflict.
        let base = "squashed+main: base.txt content";
        let only = vec!["squashed".to_owned()];
        r.git(&["branch", "-q", "copy", "squashed"]);
        let got = check(&Ask { only, ..r.ask() }).unwrap();
        assert!(short(&got).contains(&base.into()), "{got:?}");
        r.git(&["branch", "-q", "-D", "copy"]);
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        // The board was saved before the merge.
        let mine = vec![pull(1, "squashed", &r.git(&["rev-parse", "squashed"]))];
        let got = check(&Ask { mine, ..r.ask() }).unwrap();
        assert!(!short(&got).contains(&base.into()), "{got:?}");
        assert_eq!(left(&got), merged);
    }

    /// The same branch still has to go to a release.
    #[test]
    fn merged_into_one_base_is_not_merged_into_another() {
        let r = Repo::new("backport");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.branch("release", "main", |r| r.write("base.txt", "old\n"));
        let id = r.git(&["rev-parse", "release"]);
        r.git(&["update-ref", "refs/remotes/origin/release", &id]);
        r.git(&["branch", "-q", "-D", "release"]);
        r.branch("fix", "main", |r| r.write("base.txt", "fix\n"));
        r.git(&["merge", "-q", "--squash", "fix"]);
        // Another text, or it would be the same commit.
        r.commit("fix (#1)");
        r.write("base.txt", "on\n");
        r.commit("on");
        let head = r.git(&["rev-parse", "fix"]);
        let mut back = pull(2, "fix", &head);
        back.base = "release".into();
        let got = check(&Ask {
            mine: vec![back, pull(1, "fix", &head)],
            ..r.ask()
        });
        let got = got.unwrap();
        assert_eq!(short(&got), ["fix+origin/release: base.txt content"]);
        assert_eq!(left(&got), [("fix", Why::Merged)]);
    }

    /// As many as are looked at, and one more.
    #[test]
    fn a_merge_is_looked_for_in_a_few_places() {
        for (after, merged) in [(MAX_PLACES - 1, true), (MAX_PLACES, false)] {
            let r = Repo::new("places-of-merge");
            r.branch("a", "main", |r| r.write("base.txt", "a\n"));
            r.git(&["merge", "-q", "--squash", "a"]);
            // It touches one more file, so the others come first.
            r.write("more", "x\n");
            r.commit("a");
            for i in 0..after {
                r.write("base.txt", &format!("{i}\n"));
                r.commit("on");
            }
            assert_eq!(r.check().conflicts.is_empty(), merged, "{after}");
        }
    }

    /// As many as are compared, and one more.
    #[test]
    fn too_many_branches_leave_the_oldest_out() {
        let mut r = Repo::new("many");
        for i in 0..=MAX_BRANCHES {
            r.now = NOW - i as Ts;
            r.git(&["branch", "-q", &format!("b{i:02}")]);
            r.git(&["checkout", "-q", &format!("b{i:02}")]);
            r.git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        }
        r.git(&["checkout", "-q", "main"]);
        let count = |r: &Report, why| r.left_out.iter().filter(|l| l.why == why).count();
        let got = r.check();
        assert_eq!(
            (count(&got, Why::TooMany), count(&got, Why::Merged)),
            (1, MAX_BRANCHES)
        );
        assert_eq!(left(&got).last().unwrap().0, "b50");
        r.git(&["branch", "-q", "-D", "b50"]);
        assert_eq!(count(&r.check(), Why::TooMany), 0);
    }

    #[test]
    fn only_what_concerns_the_named_ones() {
        let r = Repo::new("focus");
        for (name, text) in [("a", "a\n"), ("b", "b\n"), ("c", "c\n")] {
            r.branch(name, "main", |r| r.write("base.txt", text));
        }
        let ask = |only: &[&str]| Ask {
            only: only.iter().map(|s| (*s).to_owned()).collect(),
            ..r.ask()
        };
        assert_eq!(short(&r.check()).len(), 3);
        let got = check(&ask(&["b"])).unwrap();
        assert_eq!(got.pairs, 2);
        assert_eq!(
            short(&got),
            ["a+b: base.txt content", "b+c: base.txt content"]
        );
        r.git(&["checkout", "-q", "c"]);
        let got = check(&ask(&["HEAD"])).unwrap();
        assert_eq!(
            short(&got),
            ["a+c: base.txt content", "b+c: base.txt content"]
        );
        // Without a branch it goes by its commit.
        r.git(&["checkout", "-q", "--detach", "c"]);
        r.write("base.txt", "loose\n");
        r.commit("loose");
        assert_eq!(
            short(&check(&ask(&["HEAD"])).unwrap()),
            ["HEAD+a: base.txt content", "HEAD+b: base.txt content"]
        );
        for name in ["nosuch", "", "--help", "a..b", "main:base.txt"] {
            assert_eq!(check(&ask(&[name])), Err(Problem::Unknown(name.into())));
        }
    }

    #[test]
    fn the_base_is_found_or_named() {
        let r = Repo::new("bases");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        assert_eq!(r.check().base, "main");
        r.git(&["branch", "-m", "main", "work"]);
        assert_eq!(check(&r.ask()), Err(Problem::NoBase));
        let ask = |base: &str| Ask {
            base: Some(base.to_owned()),
            ..r.ask()
        };
        assert_eq!(check(&ask("work")).unwrap().base, "work");
        for name in ["nosuch", "--help", ""] {
            assert_eq!(check(&ask(name)), Err(Problem::Unknown(name.into())));
        }
        // What the remote calls its own comes first.
        let id = r.git(&["rev-parse", "work"]);
        r.git(&["branch", "main"]);
        r.git(&["update-ref", "refs/remotes/origin/dev", &id]);
        r.git(&["update-ref", "refs/remotes/origin/main", &id]);
        assert_eq!(r.check().base, "origin/main");
        r.git(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/dev",
        ]);
        assert_eq!(r.check().base, "origin/dev");
        assert_eq!(r.check().fetched_at, None);
        // Empty while git tries, and when that failed.
        r.write(".git/FETCH_HEAD", "");
        assert_eq!(r.check().fetched_at, None);
        // Something else was fetched.
        r.write(".git/FETCH_HEAD", &"0".repeat(40));
        assert_eq!(r.check().fetched_at, None);
        let base = r.git(&["rev-parse", "main"]);
        r.write(".git/FETCH_HEAD", &format!("{base}\t\tbranch 'main'\n"));
        assert!(r.check().fetched_at.is_some());
        // Fetched in another work tree of the same repository.
        r.git(&["worktree", "add", "-q", "--detach", "../second"]);
        fs::rename(
            r.dir.join(".git/FETCH_HEAD"),
            r.dir.join(".git/worktrees/second/FETCH_HEAD"),
        )
        .unwrap();
        assert!(r.check().fetched_at.is_some());
    }

    fn pull(number: u32, branch: &str, head: &str) -> Pull {
        Pull {
            repo: "Example/Web".into(),
            number,
            title: format!("title {number}"),
            url: format!("https://github.com/example/web/pull/{number}"),
            branch: branch.into(),
            base: "main".into(),
            head: head.into(),
            author: String::new(),
        }
    }

    #[test]
    fn pull_requests_stand_for_their_branches() {
        let r = Repo::new("pulls");
        r.git(&["remote", "add", "origin", "git@github.com:example/web.git"]);
        for (name, text) in [("a", "a\n"), ("b", "b\n"), ("c", "c\n"), ("d", "d\n")] {
            r.branch(name, "main", |r| r.write("base.txt", text));
        }
        let head = |b: &str| r.git(&["rev-parse", b]);
        let (b, c) = (head("b"), head("c"));
        // Not here as branches, but their commits are.
        r.git(&["update-ref", "refs/remotes/origin/b", &b]);
        r.git(&["update-ref", "refs/remotes/origin/c", &c]);
        r.git(&["branch", "-q", "-D", "b", "c", "d"]);
        let mut other = pull(9, "c", &c);
        other.author = "aki".into();
        let mut elsewhere = pull(7, "x", &b);
        elsewhere.repo = "example/docs".into();
        let ask = Ask {
            mine: vec![
                pull(1, "a", &head("a")),
                pull(2, "b", &b),
                pull(3, "z", &"0".repeat(40)),
                pull(4, "odd", "--help"),
                elsewhere,
            ],
            others: vec![other],
            ..r.ask()
        };
        let got = check(&ask).unwrap();
        assert_eq!(
            short(&got),
            [
                "a+b: base.txt content",
                "a+c: base.txt content",
                "b+c: base.txt content"
            ]
        );
        assert_eq!(
            left(&got),
            [("odd", Why::NotFetched), ("z", Why::NotFetched)]
        );
        let theirs = got
            .conflicts
            .iter()
            .find_map(|c| c.b.as_ref().filter(|b| b.author.is_some()));
        let theirs = theirs.unwrap();
        assert_eq!(
            (theirs.pr, theirs.title_untrusted.as_deref()),
            (Some(9), Some("title 9"))
        );
        // Mine comes first, and mine have no author.
        assert!(
            got.conflicts
                .iter()
                .all(|c| c.a.author.is_none() && c.a.pr.is_some())
        );
        // What is wrong between theirs and the base is up to them.
        r.write("base.txt", "on\n");
        r.commit("on");
        let theirs = check(&Ask {
            mine: vec![],
            ..ask.clone()
        });
        let theirs = theirs.unwrap();
        assert_eq!(
            short(&theirs),
            ["a+c: base.txt content", "a+main: base.txt content"]
        );
        // A name asks for one of mine.
        let named = check(&Ask {
            only: vec!["c".into()],
            ..ask.clone()
        });
        assert!(matches!(named, Err(Problem::Unknown(n)) if n == "c"));
        r.git(&["reset", "-q", "--hard", "HEAD~1"]);
        // Those of others are not compared with each other.
        let mut second = pull(10, "b2", &b);
        second.author = "ken".into();
        let got = check(&Ask {
            mine: vec![],
            others: vec![ask.others[0].clone(), second],
            ..r.ask()
        })
        .unwrap();
        assert_eq!(
            short(&got),
            ["a+b2: base.txt content", "a+c: base.txt content"]
        );
    }

    /// Commits that came to a pull request from another machine.
    #[test]
    fn a_branch_behind_its_pull_request_does_not_stand_for_it() {
        let r = Repo::new("behind");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.branch("a", "main", |r| r.write("keep.txt", "a\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        r.branch("newer", "a", |r| r.write("base.txt", "a\n"));
        r.branch("rebased", "main", |r| r.write("base.txt", "c\n"));
        let head = |b: &str| r.git(&["rev-parse", b]);
        let (old, newer, rebased) = (head("a"), head("newer"), head("rebased"));
        r.git(&["branch", "-q", "-D", "newer", "rebased"]);
        let look = |local: &str, head: &str, only: &[&str]| {
            r.git(&["branch", "-q", "-f", "a", local]);
            let got = check(&Ask {
                mine: vec![pull(1, "a", head)],
                only: only.iter().map(|s| (*s).to_owned()).collect(),
                ..r.ask()
            });
            let got = got.unwrap();
            let left = left(&got).into_iter().map(|(b, why)| (b.to_owned(), why));
            (short(&got), left.collect::<Vec<_>>(), got.is_partial())
        };
        let clash = || vec!["a+b: base.txt content".to_owned()];
        assert_eq!(look(&old, &newer, &[]), (clash(), vec![], false));
        // Not pushed yet, or rebased here.
        assert_eq!(look(&newer, &old, &[]), (clash(), vec![], false));
        assert_eq!(look(&newer, &rebased, &[]), (clash(), vec![], false));
        assert_eq!(look(&old, &rebased, &[]), (vec![], vec![], false));
        // Its commits are not here, so nobody can tell.
        let left = || vec![("a".to_owned(), Why::NotFetched)];
        let unknown = "0".repeat(40);
        assert_eq!(look(&old, &unknown, &[]), (vec![], left(), false));
        assert_eq!(look(&old, &unknown, &["a"]), (vec![], left(), true));
    }

    /// The branch of someone else, left here after a review, is no other branch
    /// than their pull request.
    #[test]
    fn a_copy_of_their_branch_does_not_conflict_with_it() {
        let r = Repo::new("review");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.branch("mine", "main", |r| r.write("base.txt", "m\n"));
        r.branch("theirs", "main", |r| r.write("base.txt", "1\n"));
        r.branch("on", "theirs", |r| r.write("base.txt", "2\n"));
        r.branch("rebased", "main", |r| r.write("base.txt", "3\n"));
        let head = |b: &str| r.git(&["rev-parse", b]);
        let (old, on, rebased) = (head("theirs"), head("on"), head("rebased"));
        r.git(&["branch", "-q", "-D", "on", "rebased"]);
        let look = |head: &str, only: &[&str]| {
            let mut p = pull(9, "theirs", head);
            p.author = "aki".into();
            let got = check(&Ask {
                others: vec![p],
                only: only.iter().map(|s| (*s).to_owned()).collect(),
                ..r.ask()
            });
            let got = got.unwrap();
            (short(&got), got.branches.len())
        };
        let once = || (vec!["mine+theirs: base.txt content".to_owned()], 2);
        assert_eq!(look(&old, &[]), once());
        assert_eq!(look(&on, &[]), once());
        // Only by its name, it may be another one.
        assert_eq!(look(&rebased, &[]).1, 3);
        r.git(&["update-ref", "refs/remotes/origin/theirs", &rebased]);
        r.git(&[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ]);
        r.git(&["branch", "-q", "-u", "origin/theirs", "theirs"]);
        assert_eq!(look(&rebased, &[]), once());
        // With a commit of mine on top, or asked for by name, it counts.
        assert_eq!(look(&on, &["theirs"]).1, 3);
        r.git(&["update-ref", "refs/remotes/origin/theirs", &old]);
        r.git(&["branch", "-q", "-f", "theirs", &on]);
        assert_eq!(look(&old, &[]).1, 3);
    }

    /// One that goes to a release is not compared with one that goes to main.
    #[test]
    fn each_goes_to_its_own_base() {
        let r = Repo::new("targets");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.branch("release", "main", |r| r.write("base.txt", "old\n"));
        let id = r.git(&["rev-parse", "release"]);
        r.git(&["update-ref", "refs/remotes/origin/release", &id]);
        r.git(&["branch", "-q", "-D", "release"]);
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("fix", "origin/release", |r| r.write("base.txt", "fix\n"));
        r.branch("top", "a", |r| r.write("top", "a\n"));
        let mut fix = pull(1, "fix", "");
        fix.base = "release".into();
        // On top of another one of mine, so it goes where that one goes.
        let mut top = pull(2, "top", "");
        top.base = "a".into();
        let got = check(&Ask {
            mine: vec![fix, top, pull(3, "a", "")],
            ..r.ask()
        })
        .unwrap();
        assert_eq!((short(&got), got.pairs), (vec![], 1));
        assert_eq!(got.branches.len(), 3);
        // Without its pull request nothing says so.
        assert_eq!(
            short(&r.check()),
            ["a+fix: base.txt content", "fix+top: base.txt content"]
        );
    }

    /// Settings of the user that would run a program in the middle of it.
    #[test]
    fn no_program_of_the_user_is_run() {
        let r = Repo::new("programs");
        r.write(
            ".gitattributes",
            "base.txt merge=mine\nkeep.txt filter=mine\nlog merge=union\n",
        );
        r.write("log", "1\n");
        r.commit("attributes");
        for name in [
            "merge.mine.driver",
            "filter.mine.clean",
            "filter.mine.smudge",
        ] {
            r.git(&["config", name, "echo ran >> \"$PWD/ran\"; false"]);
        }
        let ran = |name: &str| r.git(&["config", name, "touch \"${GIT_DIR:-.git}/ran\" && cat"]);
        ran("filter.mine.clean");
        ran("filter.mine.smudge");
        r.git(&["config", "merge.renormalize", "true"]);
        r.git(&[
            "config",
            "merge.mine.driver",
            "touch \"${GIT_DIR:-.git}/ran\"",
        ]);
        for (name, text) in [("a", "a\n"), ("b", "b\n")] {
            r.branch(name, "main", |r| {
                r.write("base.txt", text);
                r.write("log", &format!("1\n{text}"));
                r.write("keep.txt", text);
            });
        }
        // They did run for the commits above.
        let ran = r.dir.join(".git/ran");
        fs::remove_file(&ran).unwrap();
        // The usual merge, and the union of the log.
        assert_eq!(
            short(&r.check()),
            ["a+b: base.txt content, keep.txt content"]
        );
        assert!(!ran.exists());
    }

    #[test]
    fn from_a_folder_or_another_work_tree() {
        let r = Repo::new("places");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "main", |r| r.write("sub/base.txt", "b\n"));
        r.branch("c", "main", |r| r.write("base.txt", "c\n"));
        let tree = r.dir.parent().unwrap().join("second tree");
        r.git(&["worktree", "add", "-q", tree.to_str().unwrap(), "b"]);
        for dir in [tree.clone(), tree.join("sub"), r.dir.join(".git")] {
            let got = check(&Ask {
                dir: dir.clone(),
                ..r.ask()
            })
            .unwrap();
            assert_eq!(short(&got), ["a+c: base.txt content"], "{dir:?}");
        }
        let got = check(&Ask {
            dir: tree,
            only: vec!["HEAD".into()],
            ..r.ask()
        });
        assert_eq!(
            (got.as_ref().unwrap().pairs, short(&got.unwrap()).len()),
            (2, 0)
        );
        // Outside of any.
        let none = check(&Ask {
            dir: std::env::temp_dir(),
            ..r.ask()
        });
        assert_eq!(none, Err(Problem::NotARepository));
    }

    /// Only the last commits are here, so nothing is known about the rest.
    #[test]
    fn a_shallow_clone_says_what_it_cannot_do() {
        let r = Repo::new("shallow");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.write("more", "m\n");
        r.commit("more");
        let from = format!("file://{}", r.dir.display());
        let to = r.dir.parent().unwrap().join("shallow");
        let to = to.to_str().unwrap();
        r.git(&[
            "clone",
            "-q",
            "--depth",
            "1",
            "--no-single-branch",
            &from,
            to,
        ]);
        let shallow = Repo {
            dir: to.into(),
            scratch: r.scratch.clone(),
            now: NOW,
        };
        shallow.git(&["branch", "-q", "a", "origin/a"]);
        let got = shallow.check();
        assert_eq!(left(&got), [("a", Why::CannotCompare)]);
        assert_eq!(got.base, "origin/main");
        std::mem::forget(shallow);
    }

    fn numbered(changes: &[(usize, &str)]) -> String {
        let line = |i| changes.iter().find(|(at, _)| *at == i).map(|(_, s)| *s);
        (1..=12)
            .map(|i| line(i).map_or(format!("{i}\n"), |s| format!("{s}\n")))
            .collect()
    }

    /// A stale branch conflicts with the base, not with everything newer that
    /// has the same file.
    #[test]
    fn the_base_is_not_blamed_on_the_other_branch() {
        let r = Repo::new("blame");
        r.write("f", &numbered(&[]));
        r.commit("f");
        r.branch("stale", "main", |r| {
            r.write("f", &numbered(&[(1, "a"), (12, "a")]))
        });
        r.branch("old", "main", |r| r.write("f", &numbered(&[(9, "old")])));
        r.branch("moves", "main", |r| {
            r.git(&["mv", "f", "g"]);
        });
        r.write("f", &numbered(&[(1, "main")]));
        r.commit("on");
        r.branch("fresh", "main", |r| {
            r.write("f", &numbered(&[(1, "main"), (6, "b")]));
        });
        r.git(&["checkout", "-q", "old"]);
        r.git(&["merge", "-q", "--no-edit", "main"]);
        r.git(&["checkout", "-q", "main"]);
        assert_eq!(short(&r.check()), ["stale+main: f content"]);
        // The same place, although one of them has the newer base.
        r.branch("clash", "main", |r| {
            r.write("f", &numbered(&[(1, "main"), (12, "c")]));
        });
        let want = ["clash+stale: f content", "stale+main: f content"];
        assert_eq!(short(&r.check()), want);
        let only = vec!["clash".to_owned()];
        assert_eq!(short(&check(&Ask { only, ..r.ask() }).unwrap()), want[..1]);
    }

    #[test]
    fn a_clone_without_all_folders_still_answers() {
        let r = Repo::new("treeless");
        r.git(&["config", "uploadpack.allowFilter", "true"]);
        for name in ["a", "b"] {
            r.branch(name, "main", |r| r.write("keep.txt", "1\n"));
            r.git(&["checkout", "-q", name]);
            for text in ["x", name] {
                r.write("base.txt", text);
                r.commit(text);
            }
            r.git(&["checkout", "-q", "main"]);
        }
        let from = format!("file://{}", r.dir.display());
        let to = r.dir.parent().unwrap().join("part");
        r.git(&[
            "clone",
            "-q",
            "--filter=tree:0",
            &from,
            to.to_str().unwrap(),
        ]);
        let part = Repo {
            dir: to,
            scratch: r.scratch.clone(),
            now: NOW,
        };
        for name in ["a", "b", "main"] {
            part.git(&["checkout", "-q", name]);
        }
        let got = part.check();
        std::mem::forget(part);
        assert_eq!(short(&got), ["a+b: base.txt content"]);
        assert_eq!(left(&got), []);
    }

    /// The files of a branch are still on the remote. GitHub is not asked for
    /// them, and nobody says that there is no conflict.
    #[test]
    fn missing_files_are_not_fetched() {
        let r = Repo::new("blobless");
        r.git(&["config", "uploadpack.allowFilter", "true"]);
        for name in ["a", "b"] {
            r.branch(name, "main", |r| r.write("base.txt", name));
        }
        let from = format!("file://{}", r.dir.display());
        let to = r.dir.parent().unwrap().join("part");
        let part = to.to_str().unwrap();
        r.git(&["clone", "-q", "--filter=blob:none", &from, part]);
        let part = Repo {
            dir: to,
            scratch: r.scratch.clone(),
            now: NOW,
        };
        for name in ["a", "b"] {
            part.git(&["branch", "-q", name, &format!("origin/{name}")]);
        }
        let missing = || {
            let args = ["rev-list", "--objects", "--all", "--missing=print"];
            let all = part.git(&args);
            all.lines().filter(|l| l.starts_with('?')).count()
        };
        let before = missing();
        assert_eq!(before, 2);
        let got = part.check();
        assert_eq!(missing(), before);
        std::mem::forget(part);
        assert_eq!(short(&got), Vec::<String>::new());
        let cannot = ["a", "b"].map(|n| (n, Why::CannotCompare));
        assert_eq!(left(&got), cannot);
    }

    /// Such as the one that holds the pages of a web site.
    #[test]
    fn a_branch_with_a_start_of_its_own_stops_nobody() {
        let r = Repo::new("orphan");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        r.git(&["checkout", "-q", "--orphan", "gh-pages"]);
        r.write("index.html", "x\n");
        r.commit("pages");
        let got = r.check();
        assert_eq!(short(&got), ["a+b: base.txt content"]);
        assert_eq!(left(&got), [("gh-pages", Why::CannotCompare)]);
        assert!(!got.is_partial());
    }

    /// Work that was committed on `main`, also when it is a pull request from
    /// the main branch of a fork.
    #[test]
    fn commits_on_the_main_branch_count() {
        let r = Repo::new("on main");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        r.write("base.txt", "mine\n");
        r.commit("mine");
        for mine in [vec![], vec![pull(1, "main", "")]] {
            let got = check(&Ask { mine, ..r.ask() }).unwrap();
            assert_eq!(short(&got), ["b+main: base.txt content"]);
        }
    }

    /// Large files are text that says where they are, and a link is a file too.
    #[test]
    fn large_files_and_links_conflict_too() {
        let r = Repo::new("large");
        let large = |c: &str| format!("oid sha256:{}\nsize 9\n", c.repeat(64));
        r.write(".gitattributes", "*.psd filter=lfs merge=lfs -text\n");
        r.git(&[
            "config",
            "merge.lfs.driver",
            "git lfs merge-driver %O %A %B",
        ]);
        r.write("a.psd", &large("0"));
        r.commit("large");
        for name in ["1", "2"] {
            r.branch(name, "main", |r| {
                r.write("a.psd", &large(name));
                // As `ln -s` does it, which Windows may not allow.
                r.remove("keep.txt");
                r.write("to", name);
                let id = r.git(&["hash-object", "-w", "to"]);
                r.remove("to");
                let link = format!("120000,{id},keep.txt");
                r.git(&["update-index", "--add", "--cacheinfo", &link]);
                r.git(&["commit", "-q", "-m", "link"]);
                r.git(&["checkout", "-q", "--", "keep.txt"]);
            });
        }
        let both = ["1+2: a.psd content, keep.txt content"];
        assert_eq!(short(&r.check()), both);
    }

    /// In the clone of a fork, whose main branch is as old as the fork.
    #[test]
    fn a_fork_goes_where_its_pull_requests_go() {
        let r = Repo::new("fork");
        r.git(&["remote", "add", "origin", "https://github.com/me/web"]);
        let theirs = "https://github.com/example/web.git";
        r.git(&["remote", "add", "company", theirs]);
        let at = |name: &str, commit: &str| {
            let id = r.git(&["rev-parse", commit]);
            r.git(&["update-ref", &format!("refs/remotes/{name}"), &id]);
        };
        at("origin/next", "main");
        at("origin/main", "main");
        let head = ["refs/remotes/origin/HEAD", "refs/remotes/origin/next"];
        r.git(&["symbolic-ref", head[0], head[1]]);
        r.branch("fix", "main", |r| r.write("base.txt", "fix\n"));
        r.branch("old", "main", |r| r.write("old.txt", "a\n"));
        at("origin/release", "old");
        r.branch("back", "main", |r| r.write("old.txt", "b\n"));
        r.write("base.txt", "on\n");
        r.commit("on");
        at("company/next", "main");
        at("company/main", "main");
        at("company/release", "main");
        r.git(&["reset", "-q", "--hard", "origin/main"]);
        r.git(&["branch", "-q", "-D", "old"]);
        let told = |mine: &[Pull], others: &[Pull], base: Option<&str>| {
            let ask = Ask {
                mine: mine.to_vec(),
                others: others.to_vec(),
                base: base.map(str::to_owned),
                ..r.ask()
            };
            let got = check(&ask).unwrap();
            (got.base.clone(), short(&got))
        };
        let mut fix = pull(1, "fix", "");
        fix.base = "next".into();
        let found = vec!["fix+company/next: base.txt content".to_owned()];
        let upstream = ("company/next".to_owned(), found);
        let origin = ("origin/next".to_owned(), vec![]);
        assert_eq!(told(&[fix.clone()], &[], None), upstream);
        // Its release is that of the same repository.
        let mut back = pull(2, "back", "");
        back.base = "release".into();
        assert_eq!(told(&[fix.clone(), back], &[], None), upstream);
        // Nothing says so, or a pull request inside of the fork.
        assert_eq!(told(&[], &[], None), origin);
        let mut inside = pull(3, "back", "");
        inside.repo = "me/web".into();
        assert_eq!(told(&[fix.clone(), inside], &[], None), origin);
        // Those of other people tell it as well.
        let mut other = pull(4, "theirs", "");
        other.author = "aki".into();
        assert_eq!(told(&[], &[other], None), upstream);
        assert_eq!(told(&[fix.clone()], &[], Some("origin/next")), origin);
        r.git(&["update-ref", "-d", "refs/remotes/company/next"]);
        assert_eq!(told(&[fix.clone()], &[], None).0, "company/main");
        // Never fetched.
        for name in ["main", "release"] {
            r.git(&["update-ref", "-d", &format!("refs/remotes/company/{name}")]);
        }
        assert_eq!(told(&[fix], &[], None), origin);
    }

    /// Its base is on another remote, or nowhere here.
    #[test]
    fn a_base_that_is_not_here_is_no_other_base() {
        let r = Repo::new("elsewhere");
        r.git(&["remote", "add", "work", "https://github.com/example/web"]);
        r.branch("fix", "main", |r| r.write("base.txt", "fix\n"));
        let mut p = pull(1, "fix", "");
        p.base = "release".into();
        let ask = Ask {
            mine: vec![p],
            ..r.ask()
        };
        assert_eq!(left(&check(&ask).unwrap()), [("fix", Why::NotFetched)]);
        r.git(&["checkout", "-q", "-b", "tmp"]);
        r.write("base.txt", "old\n");
        r.commit("old");
        r.git(&["checkout", "-q", "main"]);
        r.git(&["update-ref", "refs/remotes/work/release", "tmp"]);
        r.git(&["branch", "-q", "-D", "tmp"]);
        let got = check(&ask).unwrap();
        assert_eq!(short(&got), ["fix+work/release: base.txt content"]);
    }

    /// A conflict with the base must not hide one between the two.
    #[test]
    fn the_base_hides_no_conflict_between_two() {
        let r = Repo::new("hidden");
        r.write("f", &numbered(&[]));
        r.commit("f");
        r.branch("x", "main", |r| {
            r.write("f", &numbered(&[(1, "x"), (11, "x")]))
        });
        r.branch("y", "main", |r| r.write("f", &numbered(&[(11, "y")])));
        r.branch("z", "main", |r| r.write("f", &numbered(&[(6, "z")])));
        r.write("f", &numbered(&[(1, "main")]));
        r.commit("on");
        assert_eq!(short(&r.check()), ["x+main: f content", "x+y: f content"]);
        for (name, want) in [("y", vec!["x+y: f content"]), ("z", vec![])] {
            let only = vec![name.to_owned()];
            assert_eq!(short(&check(&Ask { only, ..r.ask() }).unwrap()), want);
        }
    }

    /// The base has a change of a branch already, picked or squashed, so only
    /// one order of the two merges fails.
    #[test]
    fn a_change_that_the_base_took_over_still_counts() {
        let r = Repo::new("picked");
        r.write("f", &numbered(&[]));
        r.commit("f");
        r.branch("b", "main", |r| r.write("f", &numbered(&[(5, "fix")])));
        r.git(&["checkout", "-q", "b"]);
        r.write("more", "b\n");
        r.commit("more");
        r.git(&["checkout", "-q", "main"]);
        r.write("f", &numbered(&[(5, "fix")]));
        r.commit("fix");
        r.branch("a", "main", |r| r.write("f", &numbered(&[(5, "again")])));
        assert_eq!(short(&r.check()), ["a+b: f content"]);
    }

    #[test]
    fn a_change_that_was_taken_back_still_counts() {
        let r = Repo::new("reverted");
        r.branch("c", "main", |r| r.write("base.txt", "c\n"));
        r.branch("b", "c", |r| r.write("base.txt", "b\n"));
        r.git(&["checkout", "-q", "-b", "a", "c"]);
        r.git(&["revert", "--no-edit", "HEAD"]);
        r.write("keep.txt", "a\n");
        r.commit("a");
        r.git(&["checkout", "-q", "main"]);
        assert!(short(&r.check()).contains(&"a+b: base.txt content".into()));
    }

    #[test]
    fn submodules_conflict_too() {
        let r = Repo::new("modules");
        let set = |c: &str| {
            let entry = format!("160000,{},lib", c.repeat(40));
            r.git(&["update-index", "--add", "--cacheinfo", &entry]);
        };
        r.write(
            ".gitmodules",
            "[submodule \"lib\"]\n\tpath = lib\n\turl = ./lib\n\tignore = all\n",
        );
        r.git(&["add", ".gitmodules"]);
        set("1");
        r.git(&["commit", "-qm", "lib"]);
        for (name, c) in [("a", "2"), ("b", "3")] {
            r.git(&["checkout", "-q", "-b", name, "main"]);
            r.write("base.txt", name);
            r.git(&["add", "base.txt"]);
            set(c);
            r.git(&["commit", "-qm", name]);
        }
        r.git(&["checkout", "-q", "main"]);
        let got = r.check();
        assert_eq!(short(&got), ["a+b: base.txt content, lib submodule"]);
        assert_eq!(left(&got), []);
    }

    /// With the git that Macs come with, and with a newer one.
    #[test]
    fn the_base_says_how_files_are_merged() {
        let r = Repo::new("attributes");
        r.write(".gitattributes", "*.log merge=union\n");
        r.write("sub/.gitattributes", "*.lock -merge\n");
        r.write("sub/x.lock", &numbered(&[]));
        r.write("a.log", "1\n");
        r.commit("rules");
        for (name, at) in [("a", 1), ("b", 10)] {
            r.branch(name, "main", |r| {
                r.write("sub/x.lock", &numbered(&[(at, name)]));
                r.write("a.log", &format!("1\n{name}\n"));
            });
        }
        assert_eq!(short(&r.check()), ["a+b: sub/x.lock binary"]);
        let mut g = Git::open(&r.dir, &r.scratch).unwrap();
        g.version = (2, 42);
        g.follow_attributes(&r.git(&["rev-parse", "main"])).unwrap();
        assert!(g.env.iter().all(|(k, _)| k != "GIT_ATTR_SOURCE"));
        let got = g.merges(&[("a".into(), "b".into())]).unwrap();
        let files = got[0].as_ref().unwrap().files.iter();
        let paths: Vec<_> = files.map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["sub/x.lock"]);
    }

    #[test]
    fn a_name_with_a_slash_hides_no_other_branch() {
        let r = Repo::new("slash");
        r.git(&["branch", "release/1.0"]);
        r.branch("1.0", "main", |r| r.write("base.txt", "1.0\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        let base = Some("release/1.0".to_owned());
        let got = check(&Ask { base, ..r.ask() }).unwrap();
        assert_eq!(short(&got), ["1.0+b: base.txt content"]);
        // Work that was committed on main by mistake.
        let id = r.git(&["rev-parse", "main"]);
        r.git(&["update-ref", "refs/remotes/origin/main", &id]);
        assert_eq!(left(&r.check()), [("release/1.0", Why::Merged)]);
        r.write("base.txt", "here\n");
        r.commit("oops");
        assert!(short(&r.check()).contains(&"b+main: base.txt content".into()));
    }

    /// A fix that goes to main and to a release.
    #[test]
    fn one_branch_with_two_pull_requests() {
        let r = Repo::new("backport");
        r.git(&["remote", "add", "origin", "https://github.com/example/web"]);
        r.branch("release", "main", |r| r.write("base.txt", "old\n"));
        r.git(&["update-ref", "refs/remotes/origin/release", "release"]);
        r.git(&["branch", "-q", "-D", "release"]);
        r.branch("fix", "main", |r| r.write("base.txt", "fix\n"));
        let mut back = pull(2, "fix", "");
        back.base = "release".into();
        let front = pull(1, "fix", "");
        for mine in [vec![front.clone(), back.clone()], vec![back, front]] {
            let got = check(&Ask { mine, ..r.ask() }).unwrap();
            assert_eq!(short(&got), ["fix+origin/release: base.txt content"]);
            assert_eq!(got.conflicts[0].a.pr, Some(2));
        }
    }

    #[test]
    fn what_a_stopped_one_left_is_deleted() {
        let r = Repo::new("stopped");
        let left = r.scratch.join("merges-1-1-1");
        fs::create_dir_all(left.join("objects")).unwrap();
        fs::write(left.join(LOCK), "").unwrap();
        // Just begun, so it has no lock yet.
        let new = r.scratch.join("merges-2-2-2");
        fs::create_dir_all(&new).unwrap();
        let busy = Scratch::new(&r.scratch).unwrap();
        assert!(!left.exists() && new.exists());
        r.check();
        assert!(busy.path.exists() && new.exists());
        let path = busy.path.clone();
        drop(busy);
        assert!(!path.exists());
    }

    #[test]
    fn my_pull_requests_that_the_board_does_not_know() {
        let mut ask = Ask {
            mine: vec![pull(1, "a", "")],
            ..Ask::default()
        };
        let mut other = pull(3, "c", "");
        other.author = "aki".into();
        ask.add(vec![pull(1, "newer", ""), pull(2, "b", ""), other]);
        let numbers = |v: &[Pull]| v.iter().map(|p| p.number).collect::<Vec<_>>();
        assert_eq!(numbers(&ask.mine), [1, 2]);
        assert_eq!(numbers(&ask.others), [3]);
        // The board can be days old.
        assert_eq!(ask.mine[0].branch, "newer");
    }

    /// Random repositories, against a merge as people do it.
    #[test]
    fn it_agrees_with_real_merges() {
        let runs = std::env::var("PRLANE_RANDOM_REPOS");
        let runs: u64 = runs.ok().and_then(|n| n.parse().ok()).unwrap_or(4);
        let mut some = 0;
        for seed in 1..=runs {
            let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut random = |n: usize| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x % n as u64) as usize
            };
            let paths = ["a", "d/a", "d/b", "d/e/a", "e/a", "e/b", "f/g/a", "lib"];
            let r = Repo::new(&format!("random {seed}"));
            let text = |n: usize, at: usize, with: usize| -> String {
                let line = |i: usize| {
                    if i == at {
                        format!("new {with}\n")
                    } else {
                        format!("{n} {i}\n")
                    }
                };
                (0..12).map(line).collect()
            };
            for (i, p) in paths.iter().enumerate().take(7) {
                r.write(p, &text(i, 99, 0));
            }
            r.commit("files");
            r.git(&["branch", "start"]);
            let mut edit = |r: &Repo| {
                for _ in 0..1 + random(3) {
                    let i = random(paths.len());
                    let (p, to) = (paths[i], paths[random(paths.len())]);
                    let is = |p: &str| r.dir.join(p).is_file();
                    match random(6) {
                        0 if is(p) => r.remove(p),
                        1 if is(p) && !r.dir.join(to).exists() && !r.dir.join("lib").is_file() => {
                            r.command(&["mv", p, to]);
                        }
                        // A whole folder.
                        2 if r.dir.join("d").is_dir() && !r.dir.join("moved").exists() => {
                            r.command(&["mv", "d", "moved"]);
                        }
                        3 if !r.dir.join("d").is_file() => {
                            r.write(
                                &format!("d/new{}", random(3)),
                                &text(50, random(3), random(3)),
                            );
                        }
                        4 if !r.dir.join("lib").is_file() => r.write("lib/x", "x\n"),
                        _ if is(p) => r.write(p, &text(i, random(3), random(3))),
                        _ => {}
                    }
                    r.git(&["add", "-A"]);
                }
            };
            let mut turn = seed;
            for (i, name) in ["b1", "b2", "b3", "b4"].into_iter().enumerate() {
                turn = turn.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(11);
                // Some on top of another, and some that take a commit back.
                let on_top = i > 0 && (turn >> 33) & 3 == 0;
                let from = if on_top {
                    format!("b{i}")
                } else {
                    "start".into()
                };
                r.git(&["checkout", "-q", "-b", name, &from]);
                if on_top && (turn >> 35) & 1 == 0 {
                    r.command(&["revert", "--no-edit", "HEAD"]);
                }
                edit(&r);
                r.commit(name);
                if (turn >> 37) & 1 == 0 {
                    edit(&r);
                    r.commit("more");
                }
            }
            r.git(&["checkout", "-q", "main"]);
            // Main has a part of one already.
            if (turn >> 39) & 1 == 0 && !r.command(&["cherry-pick", "b2"]).ok {
                r.command(&["cherry-pick", "--abort"]);
                r.command(&["reset", "-q", "--hard"]);
            }
            edit(&r);
            r.commit("on");
            let got = short(&r.check());
            let gone: Vec<String> = r
                .check()
                .left_out
                .iter()
                .map(|l| l.side.branch.clone())
                .collect();
            let merge = |onto: &str, what: &str| {
                r.git(&["checkout", "-q", "--detach", onto]);
                let ok = r.command(&["merge", "-q", "--no-edit", what]).ok;
                if ok {
                    return Some(r.git(&["rev-parse", "HEAD"]));
                }
                r.command(&["merge", "--abort"]);
                r.git(&["reset", "-q", "--hard"]);
                r.git(&["clean", "-qfdx"]);
                None
            };
            let same = |a: &str, b: &str| {
                r.git(&["rev-parse", &format!("{a}^{{tree}}")])
                    == r.git(&["rev-parse", &format!("{b}^{{tree}}")])
            };
            let names: Vec<&str> = ["b1", "b2", "b3", "b4"]
                .into_iter()
                .filter(|n| !gone.contains(&(*n).to_owned()))
                .collect();
            // Left out only when some state of main had all of it.
            for name in &gone {
                let had = |at: &str| merge(at, name).is_some_and(|m| same(&m, at));
                assert!(had("main") || had("main~1"), "{seed} {name}: {got:?}");
            }
            for (i, a) in names.iter().enumerate() {
                let says = |what: String| got.iter().any(|g| g.starts_with(&what));
                let Some(with_a) = merge("main", a) else {
                    assert!(says(format!("{a}+main:")), "{seed} {a}: {got:?}");
                    some += 1;
                    continue;
                };
                assert!(!says(format!("{a}+main:")), "{seed} {a}: {got:?}");
                for b in &names[i + 1..] {
                    let Some(with_b) = merge("main", b) else {
                        continue;
                    };
                    // In both orders.
                    let clean = merge(&with_a, b).is_some() && merge(&with_b, a).is_some();
                    assert_eq!(!clean, says(format!("{a}+{b}:")), "{seed} {a} {b}: {got:?}");
                    some += usize::from(!clean);
                }
            }
        }
        assert!(some >= runs as usize / 2, "{some} conflicts prove little");
    }

    #[test]
    fn an_old_git_is_told_apart() {
        for (said, want) in [
            ("git version 2.39.0", Some((2, 39))),
            ("git version 2.56.1.windows.2", Some((2, 56))),
            ("git version 2.39.5 (Apple Git-154)", Some((2, 39))),
            ("git version 3.0-rc1", None),
            ("", None),
        ] {
            assert_eq!(version(said), want, "{said}");
        }
        assert!((2, 38) < GIT_NEEDED && (2, 39) >= GIT_NEEDED && (3, 0) > GIT_NEEDED);
    }

    #[test]
    fn addresses_of_remotes() {
        for (url, want) in [
            ("https://github.com/Example/Web.git", Some("example/web")),
            ("https://github.com/example/web/", Some("example/web")),
            ("git@github.com:example/web.git", Some("example/web")),
            ("ssh://git@github.com:22/example/web", Some("example/web")),
            ("work:example/web", Some("example/web")),
            ("web", None),
            ("", None),
        ] {
            assert_eq!(slug(url).as_deref(), want, "{url}");
        }
    }

    #[test]
    fn only_github_is_asked() {
        for (url, want) in [
            ("https://github.com/example/web.git", true),
            ("https://me@GitHub.com/example/web", true),
            ("ssh://git@ssh.github.com:443/example/web.git", true),
            ("git@github.com:example/web.git", true),
            // From the settings of ssh.
            ("git@work:example/web.git", true),
            ("git@work:example/http-client.git", true),
            ("https://gitlab.com/example/web.git", false),
            ("https://notgithub.com/example/web.git", false),
            ("git@gitlab.com:example/web.git", false),
            ("http://localhost/example/web.git", false),
            ("file:///srv/alice/plans", false),
            ("/srv/alice/plans", false),
            ("../alice/plans", false),
            ("C:\\alice\\plans", false),
            ("C:/alice/plans", false),
        ] {
            assert_eq!(is_at(url, "github.com"), want, "{url}");
        }
        let r = Repo::new("remotes");
        for (name, of) in [
            ("a", "x/web"),
            ("origin", "me/web"),
            ("upstream", "example/web"),
        ] {
            r.git(&["remote", "add", name, &format!("https://github.com/{of}")]);
        }
        r.git(&["remote", "add", "lab", "https://gitlab.com/example/other"]);
        let all = repositories(&r.dir, &r.scratch, "github.com").unwrap();
        assert_eq!(all, ["me/web", "example/web", "x/web"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_with_a_colon_is_found() {
        assert_eq!(quoted(OsStr::new("/a b/c")), "/a b/c");
        assert_eq!(quoted(OsStr::new("/a:b/\"c\\")), r#""/a:b/\"c\\""#);
        let r = Repo::new("with : colon\nand line");
        r.branch("a", "main", |r| r.write("base.txt", "a\n"));
        r.branch("b", "main", |r| r.write("base.txt", "b\n"));
        assert_eq!(short(&r.check()).len(), 1);
    }
}
