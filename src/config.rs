//! Saved settings. `Scope` says which pull requests to fetch, `Rules` says how
//! to read them, and the rest is about display.

use crate::files;
use crate::tongues;
use crate::ui_labels::{self, Labels};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// Never faster than this, out of respect for GitHub's limits.
pub const GITHUB: &str = "github.com";
pub const MIN_WATCH_SECS: u32 = 5;
pub const MIN_LIST_SECS: u32 = 15;
const MAX_SECS: u32 = 3_600;

/// Blanks, hyphens, and capitals do not matter. What takes them back, such as
/// "not in", is in `later.rs`, and so is what makes them say something else, as
/// in "this could create an issue".
const FOLLOWUP_PHRASES: [&str; 117] = [
    "別PR",
    "別のPR",
    "別プルリク",
    "別のプルリク",
    "別pull request",
    "別途PR",
    "後続PR",
    "後続のPR",
    "次のPR",
    "次回のPR",
    "次回PR",
    "今後のPR",
    "フォローアップPR",
    "このPRでなくて",
    "このPRじゃなくて",
    "このPRではなくて",
    "PRのスコープ外",
    "PRの範囲外",
    "PRの対象外",
    "別issue",
    "別のissue",
    "別イシュー",
    "別のイシュー",
    "別チケット",
    "別ブランチ",
    "別タスク",
    "別対応",
    "別途対応",
    "別途修正",
    "別でPR",
    "今回のPRじゃなくて",
    "今回のPRでなくて",
    "別で対応",
    "後日対応",
    "後日修正",
    "フォローアップで",
    "issue切",
    "issueを切",
    "後で対応",
    "後で修正",
    "あとで対応",
    "あとで修正",
    "後ほど対応",
    "のちほど対応",
    "PRでは対応不要",
    "PRでは対応しなくて",
    "後で直",
    "あとで直",
    "後で大丈夫",
    "あとで大丈夫",
    "後でも大丈夫",
    "あとでも大丈夫",
    "後日で",
    "issueを立て",
    "issueに切り出",
    "issue化",
    "起票",
    "チケット切",
    "チケット作",
    "チケットを作",
    "チケットを切",
    "separate PR",
    "another PR",
    "different PR",
    "follow-up PR",
    "future PR",
    "later PR",
    "next PR",
    "subsequent PR",
    "separate pull request",
    "another pull request",
    "different pull request",
    "follow-up pull request",
    "future pull request",
    "next pull request",
    "separate issue",
    "follow-up issue",
    "in a follow-up",
    "as a follow-up",
    "for a follow-up",
    "be a follow-up",
    "follow-up:",
    "follow-ups:",
    "a follow-up is",
    "follow-up is fine",
    "to a follow-up",
    "be follow-up",
    "not for this PR",
    "a new PR",
    "a new pull request",
    "its own PR",
    "their own PR",
    "own pull request",
    "done later",
    "fixed later",
    "handled later",
    "addressed later",
    "changed later",
    "do this later",
    "do it later",
    "later pull request",
    "with a follow-up",
    "some follow-up",
    "follow-up ticket",
    "open an issue",
    "raise an issue",
    "in an issue",
    "open a ticket",
    "file an issue",
    "create an issue",
    "creating an issue",
    "file a ticket",
    "create a ticket",
    "out of scope for this PR",
    "out of scope of this PR",
    "outside the scope of this PR",
    "outside of this PR",
];
/// What was saved with the other settings up to 0.1.5. Nobody chose it, so it
/// must not keep the newer ones away.
pub const FOLLOWUP_PHRASES_0_1_5: [&str; 7] = [
    "別PR",
    "別のPR",
    "別プルリク",
    "別のプルリク",
    "separate PR",
    "follow-up PR",
    "followup PR",
];

/// English and Japanese ones that came later. A version between may have saved
/// the list above, so that one stays as it is.
const MORE_PHRASES: [&str; 6] = [
    "別途issue",
    "別途課題",
    "issue立て",
    "out of scope for this particular PR",
    "out of the scope of this particular PR",
    "outside the scope of this particular PR",
];

/// Those of all languages.
fn followup_phrases() -> Vec<String> {
    let others = tongues::ALL.iter().flat_map(|t| t.phrases);
    let others = MORE_PHRASES.iter().chain(others);
    let mut all = strings(&FOLLOWUP_PHRASES);
    // Portuguese and Spanish share some.
    for p in others {
        if !all.iter().any(|known| known == p) {
            all.push((*p).to_owned());
        }
    }
    all
}

/// A list that nobody changed is not saved, so that it follows the next one.
fn is_unchanged(phrases: &[String]) -> bool {
    phrases == followup_phrases()
}

/// The settings with the phrases, also where nobody changed them. Somebody who
/// wants to add one needs the list.
#[derive(Serialize)]
struct Shown<'a> {
    #[serde(flatten)]
    saved: &'a Config,
    #[serde(skip_serializing_if = "Option::is_none")]
    followup_phrases: Option<&'a [String]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Host name, for GitHub Enterprise.
    pub host: Option<String>,
    /// Seconds between checks of the open pull requests.
    pub watch_seconds: u32,
    /// Seconds between searches for new ones.
    pub list_seconds: u32,
    /// Repositories to leave out, as `owner/name`.
    pub exclude: Vec<String>,
    /// Leave out what does not belong to an organization of yours.
    pub organizations_only: bool,
    /// Slide cards to their new place when the board changes.
    pub animation: bool,
    /// Space between cards.
    pub density: Density,
    /// Clicks and the wheel. Off gives plain text selection back.
    pub mouse: bool,
    /// Draw with ASCII only.
    pub ascii: bool,
    /// Language code from `ui_labels`. Follows the locale when absent.
    pub lang: Option<String>,
    /// Count line comments left by bots as yours to answer.
    pub count_bots: bool,
    /// Labels that put a pull request on hold.
    pub hold_labels: Vec<String>,
    /// Phrases that mark a review comment as work for another pull request.
    #[serde(skip_serializing_if = "is_unchanged")]
    pub followup_phrases: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    /// Roomy while every card fits, compact as soon as one would not.
    #[default]
    Auto,
    Compact,
    Roomy,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Auto, Density::Compact, Density::Roomy];

    pub fn code(self) -> &'static str {
        match self {
            Density::Auto => "auto",
            Density::Compact => "compact",
            Density::Roomy => "roomy",
        }
    }

    pub fn next(self) -> Density {
        Density::ALL[(self as usize + 1) % 3]
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

impl Default for Config {
    fn default() -> Self {
        Config {
            host: None,
            watch_seconds: MIN_WATCH_SECS,
            list_seconds: 30,
            exclude: Vec::new(),
            organizations_only: false,
            animation: true,
            density: Density::Auto,
            mouse: true,
            ascii: false,
            lang: None,
            count_bots: true,
            hold_labels: strings(&["hold", "on hold", "do not merge", "blocked", "保留"]),
            followup_phrases: followup_phrases(),
        }
    }
}

/// Which pull requests to show. Excluded repositories are not even asked for.
/// Those outside the organizations stay on the board, so that switching takes
/// no time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scope {
    pub exclude: Vec<String>,
    /// Only repositories of these organizations. Never empty.
    pub owners: Option<Vec<String>>,
}

impl Scope {
    pub fn includes(&self, repo: &str) -> bool {
        let owner = repo.split('/').next().unwrap_or_default();
        !listed(&self.exclude, repo) && self.owners.as_ref().is_none_or(|o| listed(o, owner))
    }
}

fn listed(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// How to read what GitHub returned.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub count_bots: bool,
    pub hold_labels: Vec<String>,
    pub followup_phrases: Vec<String>,
}

impl Default for Rules {
    fn default() -> Self {
        Config::default().rules()
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Io(io::Error),
    Syntax {
        path: String,
        why: String,
    },
    Range {
        name: &'static str,
        min: u32,
        max: u32,
    },
    Repo(String),
    Host(String),
    Lang(String),
}

impl From<io::Error> for ConfigError {
    fn from(e: io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl ConfigError {
    pub fn message(&self, l: &Labels) -> String {
        match self {
            ConfigError::Io(e) => (l.cannot_save)(&e.to_string()),
            ConfigError::Syntax { path, why } => (l.config_syntax)(path, why),
            ConfigError::Range { name, min, max } => (l.config_range)(name, *min, *max),
            ConfigError::Repo(r) => (l.config_repo)(r),
            ConfigError::Host(h) => (l.config_host)(h),
            ConfigError::Lang(c) => (l.config_lang)(c),
        }
    }
}

type Result<T> = std::result::Result<T, ConfigError>;

impl Config {
    /// What `prlane config` prints.
    pub fn shown(&self) -> impl Serialize {
        Shown {
            saved: self,
            followup_phrases: is_unchanged(&self.followup_phrases)
                .then_some(&self.followup_phrases[..]),
        }
    }

    pub fn load(path: &Path) -> Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(t) => Config::parse(&t).map_err(|e| match e {
                ConfigError::Syntax { why, .. } => ConfigError::Syntax {
                    path: path.display().to_string(),
                    why,
                },
                other => other,
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(ConfigError::Syntax {
                path: path.display().to_string(),
                why: e.to_string(),
            }),
        }
    }

    pub fn parse(text: &str) -> Result<Config> {
        let mut c: Config = serde_json::from_str(text).map_err(|e| ConfigError::Syntax {
            path: String::new(),
            why: e.to_string(),
        })?;
        // Saved with the other settings by a version before this one.
        if c.followup_phrases == FOLLOWUP_PHRASES_0_1_5 || c.followup_phrases == FOLLOWUP_PHRASES {
            c.followup_phrases = followup_phrases();
        }
        c.validate()?;
        Ok(c)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let mut json = serde_json::to_string_pretty(self).map_err(io::Error::from)?;
        json.push('\n');
        // A dotfiles symlink keeps pointing at its target.
        let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        Ok(files::write_atomically(&target, json.as_bytes())?)
    }

    fn validate(&self) -> Result<()> {
        for (name, value, min) in [
            ("watch_seconds", self.watch_seconds, MIN_WATCH_SECS),
            ("list_seconds", self.list_seconds, MIN_LIST_SECS),
        ] {
            if !(min..=MAX_SECS).contains(&value) {
                return Err(ConfigError::Range {
                    name,
                    min,
                    max: MAX_SECS,
                });
            }
        }
        if let Some(bad) = self.exclude.iter().find(|r| !valid_repo(r)) {
            return Err(ConfigError::Repo(bad.clone()));
        }
        if let Some(h) = self.host.as_ref().filter(|h| !valid_host(h)) {
            return Err(ConfigError::Host(h.clone()));
        }
        if let Some(c) = self.lang.as_ref().filter(|c| ui_labels::code(c).is_none()) {
            return Err(ConfigError::Lang(c.clone()));
        }
        Ok(())
    }

    pub fn labels(&self) -> &'static Labels {
        ui_labels::choose(self.lang.as_deref())
    }

    pub fn host(&self) -> Result<String> {
        let h = std::env::var("GH_HOST")
            .ok()
            .filter(|h| !h.is_empty())
            .or_else(|| self.host.clone())
            .unwrap_or_else(|| GITHUB.into())
            .to_lowercase();
        if valid_host(&h) {
            Ok(h)
        } else {
            Err(ConfigError::Host(h))
        }
    }

    pub fn exclude(&mut self, repo: &str) {
        if !self.excludes(repo) {
            self.exclude.push(repo.to_owned());
            self.exclude.sort_by_key(|r| r.to_lowercase());
        }
    }

    pub fn include(&mut self, repo: &str) {
        self.exclude.retain(|r| !r.eq_ignore_ascii_case(repo));
    }

    pub fn excludes(&self, repo: &str) -> bool {
        listed(&self.exclude, repo)
    }

    /// Without any organization, or before they are known, everything is shown
    /// rather than an empty board.
    pub fn scope(&self, organizations: Option<&[String]>) -> Scope {
        let owners = organizations.filter(|o| self.organizations_only && !o.is_empty());
        Scope {
            exclude: self.exclude.clone(),
            owners: owners.map(<[String]>::to_vec),
        }
    }

    pub fn rules(&self) -> Rules {
        Rules {
            count_bots: self.count_bots,
            hold_labels: self.hold_labels.clone(),
            followup_phrases: self.followup_phrases.clone(),
        }
    }
}

/// Accepts `owner/name` only. The value ends up inside a search query, so
/// anything that could change the query is refused.
pub fn valid_repo(s: &str) -> bool {
    let ok = |p: &str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    s.split_once('/').is_some_and(|(o, n)| ok(o) && ok(n))
}

fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && !h.starts_with(['-', '.'])
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.:".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_object_means_defaults() {
        assert_eq!(Config::parse("{}").unwrap(), Config::default());
    }

    #[test]
    fn mistakes_are_reported_not_ignored() {
        for bad in [
            r#"{"watch_seconds": 1}"#,
            r#"{"list_seconds": 5}"#,
            r#"{"wach_seconds": 10}"#,
            r#"{"exclude": ["justname"]}"#,
            r#"{"exclude": ["a/b is:closed"]}"#,
            r#"{"host": "https://github.com/"}"#,
            r#"{"lang": "xx"}"#,
        ] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn intervals_have_a_lowest_and_a_highest_value() {
        for (name, low, high) in [("watch_seconds", 5, 3_600), ("list_seconds", 15, 3_600)] {
            for (n, ok) in [
                (low - 1, false),
                (low, true),
                (high, true),
                (high + 1, false),
            ] {
                let c = Config::parse(&format!("{{\"{name}\": {n}}}"));
                assert_eq!(c.is_ok(), ok, "{name} {n}");
            }
        }
    }

    /// Every setting is saved with any change, so most people have the old list
    /// without having chosen it.
    #[test]
    fn a_list_nobody_chose_follows_the_new_one() {
        let phrases = |v: &[&str]| {
            let json = serde_json::json!({ "followup_phrases": v }).to_string();
            Config::parse(&json).unwrap().followup_phrases
        };
        let all = Config::default().followup_phrases;
        assert!(all.len() > FOLLOWUP_PHRASES.len() + MORE_PHRASES.len());
        assert_eq!(phrases(&FOLLOWUP_PHRASES_0_1_5), all);
        assert_eq!(phrases(&FOLLOWUP_PHRASES), all);
        assert_eq!(phrases(&FOLLOWUP_PHRASES[1..]), FOLLOWUP_PHRASES[1..]);
        assert_eq!(
            phrases(&FOLLOWUP_PHRASES_0_1_5[1..]),
            FOLLOWUP_PHRASES_0_1_5[1..]
        );
        assert_eq!(phrases(&["later"]), ["later"]);
        assert!(phrases(&[]).is_empty());
    }

    /// So that the next version can add to it. One that somebody made is.
    #[test]
    fn only_a_list_of_ones_own_is_saved() {
        let saved = |c: &Config| serde_json::to_value(c).unwrap();
        let shown = |c: &Config| serde_json::to_string(&c.shown()).unwrap();
        let mut c = Config::default();
        assert!(saved(&c).get("followup_phrases").is_none());
        assert_eq!(Config::parse(&shown(&c)).unwrap(), c);
        assert_eq!(shown(&c).matches("followup_phrases").count(), 1);
        for last in [true, false] {
            let other = match last {
                true => c.followup_phrases[1..].to_vec(),
                false => vec![],
            };
            c.followup_phrases.clone_from(&other);
            assert_eq!(saved(&c)["followup_phrases"], serde_json::json!(other));
            assert_eq!(shown(&c), serde_json::to_string(&c).unwrap());
            assert_eq!(Config::parse(&saved(&c).to_string()).unwrap(), c);
        }
    }

    #[test]
    fn no_phrase_is_there_twice() {
        let all = Config::default().followup_phrases;
        let each: std::collections::HashSet<&String> = all.iter().collect();
        assert_eq!(each.len(), all.len());
    }

    /// Settings are never replaced by defaults because the file broke off.
    #[test]
    fn a_file_cut_anywhere_is_an_error() {
        let mut c = Config::default();
        c.exclude("example/old");
        let s = serde_json::to_string(&c).unwrap();
        for (n, _) in s.char_indices() {
            assert!(Config::parse(&s[..n]).is_err(), "{n}");
        }
    }

    #[test]
    fn exclude_and_include_ignore_case() {
        let mut c = Config::default();
        c.exclude("Example/Old");
        c.exclude("example/old");
        assert_eq!(c.exclude, ["Example/Old"]);
        assert!(!c.scope(None).includes("example/OLD"));
        c.include("example/old");
        assert!(c.scope(None).includes("example/old"));
    }

    #[test]
    fn survives_a_round_trip() {
        let mut c = Config::default();
        c.exclude("example/old");
        assert_eq!(
            Config::parse(&serde_json::to_string(&c).unwrap()).unwrap(),
            c
        );
    }
}
