//! The queries for GitHub's GraphQL API and the shape of the answers.
//!
//! `tools/check-queries.mjs` checks them against the schema that GitHub publishes.

use crate::classify::{Ci, Decision, Mergeability, PrState};
use crate::text::{Ts, de_clean, de_opt_ts, de_ts};
use serde::Deserialize;

/// How many to ask for at once in a list, a watch and a detail query.
pub const LIST_PAGE: usize = 50;
pub const PROBE_MAX: usize = 100;
pub const DETAIL_MAX: usize = 10;
pub const CHECKS_MAX: usize = 20;
/// Threads read per pull request. Those with more are read alone with `THREADS_WIDE`.
pub const THREADS_PER_PR: usize = 30;
pub const THREADS_WIDE: usize = 100;

/// Has no nested connection, so any number of nodes costs a single point.
macro_rules! light {
    () => {
        "fragment Light on PullRequest { id number title url state isDraft createdAt updatedAt \
         mergedAt mergeable mergeStateStatus reviewDecision headRefOid headRefName baseRefName \
         isInMergeQueue totalCommentsCount repository { nameWithOwner } \
         statusCheckRollup { state } }"
    };
}

/// The first 100 are enough. Hardly anybody belongs to more.
pub const ORGANIZATIONS: &str = "query Organizations { viewer { login \
     organizations(first: 100) { nodes { login } } } \
     rateLimit { cost limit remaining resetAt } }";

pub const LIST: &str = concat!(
    "query List($open: String!, $merged: String!, $month: String!, $ours: String!, $limited: Boolean!, $first: Int!) { \
     viewer { login } \
     open: search(query: $open, type: ISSUE, first: $first) { \
       pageInfo { hasNextPage endCursor } nodes { ...Light } } \
     merged: search(query: $merged, type: ISSUE, first: $first) { \
       pageInfo { hasNextPage endCursor } nodes { ...Light } } \
     month: search(query: $month, type: ISSUE, first: 1) { issueCount } \
     ours: search(query: $ours, type: ISSUE, first: 1) @include(if: $limited) { issueCount } \
     rateLimit { cost limit remaining resetAt } } ",
    light!()
);

pub const PAGE: &str = concat!(
    "query Page($q: String!, $first: Int!, $after: String!) { \
     page: search(query: $q, type: ISSUE, first: $first, after: $after) { \
       pageInfo { hasNextPage endCursor } nodes { ...Light } } \
     rateLimit { cost limit remaining resetAt } } ",
    light!()
);

pub const PROBE: &str = concat!(
    "query Probe($ids: [ID!]!) { nodes(ids: $ids) { ...Light } \
     rateLimit { cost limit remaining resetAt } } ",
    light!()
);

pub const DETAIL: &str = "query Detail($ids: [ID!]!, $threads: Int!) { nodes(ids: $ids) { ... on PullRequest { \
     id headRefOid body \
     commits(last: 1) { nodes { commit { committedDate } } } \
     reviews(last: 50) { totalCount nodes { state body bodyText submittedAt url author { __typename login } commit { oid } } } \
     opinions: latestOpinionatedReviews(first: 50) { nodes { state submittedAt author { __typename login } commit { oid } } } \
     reviewRequests(first: 30) { nodes { requestedReviewer { ...Reviewer } } } \
     asked: timelineItems(last: 50, itemTypes: [REVIEW_REQUESTED_EVENT]) { nodes { \
       ... on ReviewRequestedEvent { createdAt requestedReviewer { ...Reviewer } } } } \
     labels(first: 30) { nodes { name } } \
     comments(last: 30) { totalCount nodes { body createdAt url author { __typename login } } } \
     reviewThreads(last: $threads) { totalCount nodes { isResolved path line \
       comments(last: 20) { totalCount nodes { body bodyText diffHunk createdAt url author { __typename login } } } } } \
     } } rateLimit { cost limit remaining resetAt } } \
     fragment Reviewer on RequestedReviewer { __typename ... on User { login } ... on Bot { login } \
       ... on Mannequin { login } ... on Team { name } ... on EnterpriseTeam { name } }";

/// The open pull requests of one repository. Only for `conflicts --others`.
pub const OTHERS: &str = "query Others($owner: String!, $name: String!, $after: String) { \
     viewer { login } repository(owner: $owner, name: $name) { \
       pullRequests(states: OPEN, first: 100, after: $after, orderBy: {field: UPDATED_AT, direction: DESC}) { \
         pageInfo { hasNextPage endCursor } \
         nodes { number title url headRefOid headRefName baseRefName author { __typename login } } } } \
     rateLimit { cost limit remaining resetAt } }";

pub const CHECKS: &str = "query Checks($ids: [ID!]!) { nodes(ids: $ids) { ... on PullRequest { id \
     statusCheckRollup { contexts(first: 100) { nodes { __typename \
       ... on CheckRun { name conclusion detailsUrl } \
       ... on StatusContext { context state targetUrl } } } } } } \
     rateLimit { cost limit remaining resetAt } }";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimit {
    pub cost: u32,
    pub limit: u32,
    pub remaining: u32,
    #[serde(deserialize_with = "de_ts")]
    pub reset_at: Ts,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", bound = "T: Deserialize<'de>")]
pub struct Nodes<T> {
    /// Only where the query asks for it.
    #[serde(default)]
    pub total_count: usize,
    #[serde(deserialize_with = "present")]
    pub nodes: Vec<T>,
}

/// The schema allows a `null` for anything this account may not see.
fn present<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Vec::<Option<T>>::deserialize(d)?
        .into_iter()
        .flatten()
        .collect())
}

impl<T> Default for Nodes<T> {
    fn default() -> Self {
        Nodes {
            total_count: 0,
            nodes: Vec::new(),
        }
    }
}

impl<T> Nodes<T> {
    /// How many there are beyond those that were read.
    pub fn left_out(&self) -> usize {
        self.total_count.saturating_sub(self.nodes.len())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    pub page_info: PageInfo,
    /// `null` when access changed halfway.
    pub nodes: Vec<Option<Light>>,
}

#[derive(Debug, Deserialize)]
pub struct Viewer {
    #[serde(deserialize_with = "de_clean")]
    pub login: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationsData {
    pub viewer: Member,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
pub struct Member {
    #[serde(deserialize_with = "de_clean")]
    pub login: String,
    pub organizations: Organizations,
}

#[derive(Debug, Deserialize)]
pub struct Organizations {
    pub nodes: Vec<Option<Viewer>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCount {
    pub issue_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListData {
    pub viewer: Viewer,
    pub open: SearchPage,
    pub merged: SearchPage,
    pub month: IssueCount,
    /// The same in organizations only, once they are known.
    pub ours: Option<IssueCount>,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageData {
    pub page: SearchPage,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", bound = "T: Deserialize<'de>")]
pub struct NodesData<T> {
    /// `null` when it is gone or hidden. In the order of the ids asked for.
    pub nodes: Vec<Option<T>>,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OthersData {
    pub viewer: Viewer,
    /// `null` when it is not there for this account.
    pub repository: Option<OpenPulls>,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenPulls {
    pub pull_requests: OtherPage,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherPage {
    pub page_info: PageInfo,
    #[serde(deserialize_with = "present")]
    pub nodes: Vec<OtherPull>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherPull {
    pub number: u32,
    #[serde(deserialize_with = "de_clean")]
    pub title: String,
    #[serde(deserialize_with = "de_clean")]
    pub url: String,
    pub head_ref_oid: String,
    #[serde(deserialize_with = "de_clean")]
    pub head_ref_name: String,
    #[serde(deserialize_with = "de_clean")]
    pub base_ref_name: String,
    /// `null` when the account was deleted.
    pub author: Option<Actor>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    #[serde(deserialize_with = "de_clean")]
    pub name_with_owner: String,
}

#[derive(Debug, Deserialize)]
pub struct Rollup {
    pub state: RollupState,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RollupState {
    Success,
    Failure,
    Error,
    Pending,
    Expected,
    /// Unknown values count as unfinished, so nothing is called ready by mistake.
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RawMergeable {
    Mergeable,
    Conflicting,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MergeStateStatus {
    Behind,
    Blocked,
    Clean,
    Dirty,
    Draft,
    HasHooks,
    Unstable,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RawState {
    Open,
    Closed,
    Merged,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RawDecision {
    Approved,
    ChangesRequested,
    /// Unknown values count as not approved.
    #[serde(other)]
    ReviewRequired,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Light {
    pub id: String,
    pub number: u32,
    #[serde(deserialize_with = "de_clean")]
    pub title: String,
    #[serde(deserialize_with = "de_clean")]
    pub url: String,
    pub state: RawState,
    pub is_draft: bool,
    #[serde(deserialize_with = "de_ts")]
    pub created_at: Ts,
    #[serde(deserialize_with = "de_ts")]
    pub updated_at: Ts,
    #[serde(deserialize_with = "de_opt_ts")]
    pub merged_at: Option<Ts>,
    pub mergeable: RawMergeable,
    pub merge_state_status: MergeStateStatus,
    pub review_decision: Option<RawDecision>,
    #[serde(deserialize_with = "de_clean")]
    pub head_ref_oid: String,
    #[serde(deserialize_with = "de_clean")]
    pub head_ref_name: String,
    #[serde(deserialize_with = "de_clean")]
    pub base_ref_name: String,
    pub is_in_merge_queue: bool,
    pub total_comments_count: Option<u32>,
    pub repository: Repository,
    pub status_check_rollup: Option<Rollup>,
}

impl Light {
    pub fn state(&self) -> PrState {
        match self.state {
            RawState::Open => PrState::Open,
            RawState::Closed => PrState::Closed,
            RawState::Merged => PrState::Merged,
        }
    }

    pub fn ci(&self) -> Ci {
        match self.status_check_rollup.as_ref().map(|r| r.state) {
            None => Ci::None,
            Some(RollupState::Success) => Ci::Passed,
            Some(RollupState::Failure | RollupState::Error) => Ci::Failed,
            Some(RollupState::Pending | RollupState::Expected | RollupState::Other) => Ci::Running,
        }
    }

    pub fn merge(&self) -> Mergeability {
        use MergeStateStatus as S;
        match (self.mergeable, self.merge_state_status) {
            (RawMergeable::Conflicting, _) | (_, S::Dirty) => Mergeability::Conflict,
            (_, S::Behind) => Mergeability::Behind,
            (_, S::Blocked) => Mergeability::Blocked,
            (RawMergeable::Unknown, _) | (_, S::Unknown) => Mergeability::Unknown,
            (_, S::Clean | S::HasHooks | S::Unstable | S::Draft) => Mergeability::Ok,
        }
    }

    pub fn decision(&self) -> Decision {
        match self.review_decision {
            None => Decision::Unset,
            Some(RawDecision::Approved) => Decision::Approved,
            Some(RawDecision::ChangesRequested) => Decision::ChangesRequested,
            Some(RawDecision::ReviewRequired) => Decision::ReviewRequired,
        }
    }

    /// Tells whether the details need another look. CI does not touch them, so it is left out.
    pub fn detail_key(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        (
            self.updated_at,
            &self.head_ref_oid,
            self.decision(),
            self.total_comments_count,
            self.state(),
            self.is_draft,
        )
            .hash(&mut h);
        h.finish()
    }
}

#[derive(Debug, Deserialize)]
pub struct Actor {
    #[serde(rename = "__typename")]
    pub kind: String,
    #[serde(deserialize_with = "de_clean")]
    pub login: String,
}

impl Actor {
    pub fn is_bot(&self) -> bool {
        self.kind == "Bot"
    }
}

#[derive(Debug, Deserialize)]
pub struct Oid {
    pub oid: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewState {
    Approved,
    ChangesRequested,
    Commented,
    Dismissed,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub state: ReviewState,
    /// As it was written, and without the marks of Markdown.
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub body_text: String,
    #[serde(default, deserialize_with = "de_opt_ts")]
    pub submitted_at: Option<Ts>,
    #[serde(default)]
    pub url: String,
    /// `null` for deleted accounts.
    pub author: Option<Actor>,
    pub commit: Option<Oid>,
}

#[derive(Debug, Deserialize)]
pub struct Reviewer {
    #[serde(rename = "__typename")]
    pub kind: String,
    pub login: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requested {
    pub requested_reviewer: Option<Reviewer>,
    #[serde(default, deserialize_with = "de_opt_ts")]
    pub created_at: Option<Ts>,
}

#[derive(Debug, Deserialize)]
pub struct Label {
    #[serde(deserialize_with = "de_clean")]
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub body_text: String,
    /// The code it is about.
    #[serde(default)]
    pub diff_hunk: String,
    #[serde(deserialize_with = "de_ts")]
    pub created_at: Ts,
    #[serde(default)]
    pub url: String,
    pub author: Option<Actor>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub is_resolved: bool,
    #[serde(deserialize_with = "de_clean")]
    pub path: String,
    pub line: Option<u32>,
    pub comments: Nodes<Comment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Threads {
    pub total_count: usize,
    #[serde(deserialize_with = "present")]
    pub nodes: Vec<Thread>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    #[serde(deserialize_with = "de_ts")]
    pub committed_date: Ts,
}

#[derive(Debug, Deserialize)]
pub struct CommitNode {
    pub commit: Commit,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawDetail {
    pub id: String,
    #[serde(default)]
    pub body: String,
    pub head_ref_oid: String,
    pub commits: Nodes<CommitNode>,
    pub reviews: Option<Nodes<Review>>,
    pub opinions: Option<Nodes<Review>>,
    pub review_requests: Option<Nodes<Requested>>,
    pub asked: Nodes<Requested>,
    pub labels: Option<Nodes<Label>>,
    pub comments: Nodes<Comment>,
    pub review_threads: Threads,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename")]
pub enum Context {
    #[serde(rename_all = "camelCase")]
    CheckRun {
        #[serde(deserialize_with = "de_clean")]
        name: String,
        conclusion: Option<String>,
        details_url: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    StatusContext {
        #[serde(deserialize_with = "de_clean")]
        context: String,
        state: String,
        target_url: Option<String>,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub struct Contexts {
    pub contexts: Nodes<Context>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawChecks {
    pub id: String,
    pub status_check_rollup: Option<Contexts>,
}
