//! The data on this machine. The screen, the files and `status` are all made from it.

use crate::classify::{Ci, Column, Decision, Mergeability, PrState, Reason};
use crate::config::Scope;
use crate::text::Ts;
use serde::{Deserialize, Serialize};

/// Raise when the shape changes. Files of another version are fetched again, not read.
pub const FILE_VERSION: u32 = 2;

/// A person or team, and when they acted or were asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Who {
    pub name: String,
    #[serde(default)]
    pub team: bool,
    pub at: Option<Ts>,
}

/// A comment that waits for an answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub author: String,
    pub bot: bool,
    /// The place for a line comment, `None` for the text of a review.
    pub path: Option<String>,
    pub line: Option<u32>,
    pub at: Ts,
    pub url: String,
    pub excerpt: String,
}

/// A review comment that asks for another pull request later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Followup {
    pub author: String,
    pub url: String,
    pub excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub url: Option<String>,
}

/// What the reviews say. Fetched again only when something changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub blockers: Vec<Who>,
    pub approvals: Vec<Who>,
    pub pending: Vec<Who>,
    pub reviewed: bool,
    /// New commits were pushed after the approval.
    pub pushed_after_approval: bool,
    pub threads: Vec<Note>,
    /// There are older threads that were not read.
    pub threads_truncated: bool,
    pub comments: Vec<Note>,
    pub followups: Vec<Followup>,
    /// A label that puts it on hold.
    pub hold_label: Option<String>,
    /// The details could not be read, so only the list was used.
    #[serde(default)]
    pub missing: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pr {
    pub id: String,
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub base: String,
    pub head: String,
    pub state: PrState,
    pub draft: bool,
    pub created_at: Ts,
    pub updated_at: Ts,
    pub merged_at: Option<Ts>,
    pub ci: Ci,
    pub merge: Mergeability,
    /// Shows the previous `merge` while GitHub works it out again.
    pub merge_checking: bool,
    pub decision: Decision,
    pub queued: bool,
    pub comments_total: u32,

    /// Fingerprint of the latest list entry. Differs from `detail_key` until the details catch up.
    pub light_key: u64,
    pub detail: Option<Detail>,
    /// The fingerprint when `detail` was read.
    pub detail_key: u64,
    pub detail_at: Ts,
    pub failed_checks: Vec<Check>,
    /// When `failed_checks` was read, 0 for never.
    pub checks_at: Ts,
    /// Number of my open pull request that this one is based on.
    pub parent: Option<u32>,

    pub column: Option<Column>,
    pub reason: Option<Reason>,
    pub also: Vec<Reason>,
    /// Since when it has been like this. Decides the order within a column.
    pub since: Ts,
    /// When this tool saw it enter the column.
    pub entered_at: Ts,
    /// When it changed columns. Stays 0 on the first load.
    pub moved_at: Ts,
}

impl Pr {
    /// Whether the details match the list. Until they do, the card stays put.
    pub fn in_sync(&self) -> bool {
        self.detail.is_some() && self.detail_key == self.light_key
    }

    pub fn repo_name(&self) -> &str {
        self.repo.rsplit('/').next().unwrap_or(&self.repo)
    }

    /// Short name for the screen, such as `web #101`.
    pub fn label(&self) -> String {
        format!("{} #{}", self.repo_name(), self.number)
    }
}

/// One state of the board. Saved only when something in it changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub version: u32,
    pub host: String,
    pub viewer: String,
    /// The organizations of the viewer. Asked for only when the board is limited to them.
    #[serde(default)]
    pub organizations: Option<Vec<String>>,
    /// Merged this month, in organizations only, and when the month began.
    pub month_merged: u32,
    #[serde(default)]
    pub month_merged_organizations: Option<u32>,
    pub month_start: Ts,
    pub prs: Vec<Pr>,
    /// Pull requests not shown yet because their details are missing.
    pub loading: usize,
}

impl Board {
    /// Merged this month in the repositories that are shown.
    pub fn month_merged(&self, scope: &Scope) -> u32 {
        let limited = scope.owners.is_some();
        self.month_merged_organizations
            .filter(|_| limited)
            .unwrap_or(self.month_merged)
    }

    /// Only what is shown, for those who read the board without a screen.
    pub fn limit(&mut self, scope: &Scope) {
        self.month_merged = self.month_merged(scope);
        self.prs.retain(|p| scope.includes(&p.repo));
    }
}

/// A small record rewritten on every check, in its own file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pulse {
    pub version: u32,
    /// When it was last compared with GitHub, 0 for never.
    pub fetched_at: Ts,
    /// Seconds between checks right now.
    pub interval: u32,
    pub error: Option<String>,
    /// Fetching works, but this is worth knowing, such as missing single sign-on.
    pub warning: Option<String>,
    pub next_try_at: Ts,
    /// What is left of GitHub's rate limit, and the limit.
    pub remaining: Option<u32>,
    pub limit: Option<u32>,
}

impl Pulse {
    /// The age from which the data counts as late: three checks missed, but
    /// at least `floor` seconds.
    pub fn late_after(&self, floor: i64) -> i64 {
        (i64::from(self.interval) * 3).max(floor)
    }
}
