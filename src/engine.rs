//! Fetching. One `step` sends at most one query, and never two at a time.
//!
//! Three kinds of query share the work.
//! - watch: the state of every open pull request, every 5 seconds. One point per 100.
//! - list: new pull requests, today's merges, the monthly count, every 30 seconds.
//! - detail: only what changed. Quiet changes, such as a resolved thread, are found by taking turns.

use crate::classify::{Ci, PrState};
use crate::client::{FetchError, Reply, Transport};
use crate::config::{Config, Rules, Scope, valid_repo};
use crate::digest;
use crate::files::Local;
use crate::model::{Board, FILE_VERSION, Pulse};
use crate::pace::{Pace, Quota};
use crate::query::{self, *};
use crate::store::Store;
use crate::talk::{self, Talk};
use crate::text::{DAY, HOUR, Ts, day_start, iso, month_start};
use crate::ui_labels::Labels;
use serde_json::json;
use std::collections::HashSet;
use std::time::Instant;

/// How often to look again without any sign of change. Sooner with open threads.
const REVIEW_TALKING_SECS: i64 = 30;
const REVIEW_QUIET_SECS: i64 = 600;
/// Merged before today, and only here for its follow-ups.
const REVIEW_MERGED_SECS: i64 = HOUR;
/// Merged longer ago than this, hardly anything happens there any more.
const OLD_SECS: i64 = 14 * DAY;
const REVIEW_OLD_SECS: i64 = DAY;
const REFRESH_CHECKS_SECS: i64 = 300;
/// Before trying again when the details of a pull request cannot be read.
const BROKEN_SECS: i64 = 300;
/// GitHub limits how much a search can exclude. The rest is dropped here.
const REFRESH_ORGANIZATIONS_SECS: i64 = HOUR;
const MAX_EXCLUDES_IN_QUERY: usize = 5;
const MIN_PAGE: usize = 10;
/// A search gives at most 1,000 results, and there are two of them.
const MAX_PAGES: usize = 2 * 1_000 / MIN_PAGE;

#[derive(Debug, PartialEq)]
pub enum Step {
    /// Asked once. There may be more, so call again right away.
    Worked,
    /// Nothing to do until then.
    Idle(Ts),
}

#[derive(Clone, Debug)]
enum Job {
    Organizations,
    List,
    Page {
        q: String,
        after: String,
        merged: bool,
    },
    Probe(Vec<String>),
    Detail {
        ids: Vec<String>,
        threads: usize,
    },
    Checks(Vec<String>),
}

/// A further page of a list.
#[derive(Debug)]
struct More {
    q: String,
    after: String,
    merged: bool,
}

#[derive(Debug)]
pub struct Engine<T> {
    net: T,
    store: Store,
    cfg: Config,
    scope: Scope,
    rules: Rules,
    labels: &'static Labels,
    pace: Pace,
    pub pulse: Pulse,
    next_watch: Ts,
    next_list: Ts,
    next_organizations: Ts,
    /// After a failure, ask nothing before this.
    hold_until: Ts,
    more: Vec<More>,
    probing: Vec<Vec<String>>,
    /// Pull requests with many threads, read again one by one with a wider limit.
    wide: Vec<String>,
    /// Second looks allowed after the current list.
    reviews_left: u32,
    page: usize,
    pages_left: usize,
    batch: usize,
    probe: usize,
    seen_at: Ts,
    last_now: Ts,
    dirty: bool,
    renewed: bool,
    /// Conversations that wait to be written. They are not kept in memory.
    pub talks: Vec<Talk>,
}

impl<T: Transport> Engine<T> {
    pub fn new(net: T, host: &str, cfg: &Config, previous: Option<(Board, Pulse)>) -> Self {
        let (board, pulse) = previous.unzip();
        let scope = cfg.scope(None);
        let store = Store::new(host, board, &scope);
        let fetched_at = if store.board.prs.is_empty() {
            0
        } else {
            pulse.map_or(0, |p| p.fetched_at)
        };
        Engine {
            net,
            store,
            cfg: cfg.clone(),
            scope,
            rules: cfg.rules(),
            labels: cfg.labels(),
            pace: Pace::new(cfg.watch_seconds, cfg.list_seconds),
            pulse: Pulse {
                version: FILE_VERSION,
                fetched_at,
                interval: cfg.watch_seconds,
                ..Pulse::default()
            },
            next_watch: 0,
            next_list: 0,
            next_organizations: 0,
            hold_until: 0,
            more: Vec::new(),
            probing: Vec::new(),
            wide: Vec::new(),
            reviews_left: 0,
            page: LIST_PAGE,
            pages_left: 0,
            batch: DETAIL_MAX,
            probe: PROBE_MAX,
            seen_at: 0,
            last_now: 0,
            dirty: false,
            renewed: false,
            talks: Vec::new(),
        }
    }

    pub fn board(&self) -> &Board {
        &self.store.board
    }

    /// What was noted here. A follow-up that is not done keeps its pull request.
    pub fn set_local(&mut self, local: Local) {
        self.store.local = local;
    }

    /// `true` once after every change to the board.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Refresh now. Does not skip the wait after a failure or for the quota.
    pub fn refresh(&mut self) {
        self.next_list = 0;
        self.next_organizations = 0;
        self.next_watch = 0;
    }

    /// Takes over changed settings without starting from scratch.
    pub fn reconfigure(&mut self, cfg: &Config) {
        let mut before = std::mem::replace(&mut self.cfg, cfg.clone());
        before.organizations_only = cfg.organizations_only;
        if before == *cfg {
            // The board holds both views. Unknown organizations are next in the plan.
            return;
        }
        self.scope = cfg.scope(None);
        self.rules = cfg.rules();
        self.labels = cfg.labels();
        self.pace.watch_secs = cfg.watch_seconds;
        self.pace.list_secs = cfg.list_seconds;
        self.leave_out();
        // Read every pull request again under the new rules.
        for p in &mut self.store.board.prs {
            p.detail_at = 0;
        }
        self.refresh();
    }

    pub fn step(&mut self, now: Ts) -> Step {
        // The clock went back a long way, so plan again.
        if now + 5 < self.last_now {
            self.next_list = now;
            self.next_organizations = now;
            self.next_watch = now;
            self.hold_until = now;
        }
        self.last_now = now;
        if now < self.hold_until {
            return Step::Idle(self.hold_until);
        }
        if let Some(until) = self.pace.blocked_until(now) {
            self.wait_for_quota(now, until);
            return Step::Idle(until);
        }
        let Some(job) = self.plan(now) else {
            return Step::Idle(self.next_watch.min(self.next_list));
        };
        let before = self.store.board.clone();
        let started = Instant::now();
        let result = self.run(&job, now);
        self.pace.took(started.elapsed().as_millis() as u64);
        match result {
            Ok(()) => {
                self.pace.succeeded();
                self.renewed = false;
                self.pulse.error = None;
                self.pulse.next_try_at = 0;
                self.store.refile(now);
                self.finish_round(now);
            }
            Err(e) => self.fail(&job, e, now),
        }
        self.dirty |= before != self.store.board;
        Step::Worked
    }

    fn leave_out(&mut self) {
        let before = self.store.board.prs.len();
        self.store.limit(&self.scope);
        self.dirty |= before != self.store.board.prs.len();
    }

    /// Picks the next query from the state of the board, so a failure loses nothing.
    fn plan(&mut self, now: Ts) -> Option<Job> {
        if let Some(m) = self.more.pop() {
            return Some(Job::Page {
                q: m.q,
                after: m.after,
                merged: m.merged,
            });
        }
        if let Some(id) = self.wide.pop() {
            return Some(Job::Detail {
                ids: vec![id],
                threads: THREADS_WIDE,
            });
        }
        let prs = &self.store.board.prs;
        let stale: Vec<String> = prs
            .iter()
            .filter(|p| p.detail.is_none() || p.detail_key != p.light_key)
            .take(self.batch)
            .map(|p| p.id.clone())
            .collect();
        if !stale.is_empty() {
            return Some(Job::Detail {
                ids: stale,
                threads: THREADS_PER_PR,
            });
        }
        let checks: Vec<String> = prs
            .iter()
            .filter(|p| p.state == PrState::Open && p.ci == Ci::Failed)
            .filter(|p| now - p.checks_at >= REFRESH_CHECKS_SECS)
            .take(CHECKS_MAX)
            .map(|p| p.id.clone())
            .collect();
        if !checks.is_empty() {
            return Some(Job::Checks(checks));
        }
        if let Some(ids) = self.probing.pop() {
            return Some(Job::Probe(ids));
        }
        // Before the list, because its search names them.
        let unknown = self.store.board.organizations.is_none();
        if self.cfg.organizations_only && (unknown || now >= self.next_organizations) {
            return Some(Job::Organizations);
        }
        if now >= self.next_list {
            return Some(Job::List);
        }
        if self.reviews_left > 0 {
            self.reviews_left -= 1;
            let mut old: Vec<_> = prs
                .iter()
                .filter(|p| {
                    let d = p.detail.as_ref();
                    let missing = d.is_some_and(|d| d.missing);
                    let talking = p.state == PrState::Open
                        && d.is_some_and(|d| !d.threads.is_empty() || !d.comments.is_empty());
                    let merged = p.merged_at.filter(|_| p.state == PrState::Merged);
                    let after = if merged.is_some_and(|at| at < now - OLD_SECS) {
                        REVIEW_OLD_SECS
                    } else if merged.is_some_and(|at| at < day_start(now)) {
                        REVIEW_MERGED_SECS
                    } else if missing {
                        BROKEN_SECS
                    } else if talking {
                        REVIEW_TALKING_SECS
                    } else {
                        REVIEW_QUIET_SECS
                    };
                    now - p.detail_at >= after
                })
                .collect();
            old.sort_by_key(|p| p.detail_at);
            let ids: Vec<String> = old.iter().take(self.batch).map(|p| p.id.clone()).collect();
            if !ids.is_empty() {
                return Some(Job::Detail {
                    ids,
                    threads: THREADS_PER_PR,
                });
            }
        }
        if now >= self.next_watch {
            let open: Vec<String> = prs
                .iter()
                .filter(|p| p.state == PrState::Open)
                .map(|p| p.id.clone())
                .collect();
            self.seen_at = now;
            if open.is_empty() {
                // Nothing to watch, so wait for the next list.
                self.next_watch = self.next_list.max(now + 1);
                return None;
            }
            self.probing = open.chunks(self.probe).map(<[_]>::to_vec).collect();
            return self.probing.pop().map(Job::Probe);
        }
        None
    }

    fn run(&mut self, job: &Job, now: Ts) -> Result<(), FetchError> {
        match job {
            Job::Organizations => self.organizations(now),
            Job::List => self.list(now),
            Job::Page { q, after, merged } => {
                let r: Reply<PageData> = self.net.send(
                    query::PAGE,
                    json!({"q": q, "first": self.page, "after": after}),
                )?;
                self.account(r.data.rate_limit.as_ref(), true);
                self.take_page(r.data.page, q, *merged);
                Ok(())
            }
            Job::Probe(ids) => {
                let r: Reply<NodesData<Light>> =
                    self.net.send(query::PROBE, json!({ "ids": ids }))?;
                self.account(r.data.rate_limit.as_ref(), false);
                self.take_nodes(ids, r.data.nodes, |me, l| me.store.apply_light(l));
                self.probe = (self.probe + 5).min(PROBE_MAX);
                Ok(())
            }
            Job::Detail { ids, threads } => {
                let r: Reply<NodesData<RawDetail>> = self
                    .net
                    .send(query::DETAIL, json!({"ids": ids, "threads": threads}))?;
                self.account(r.data.rate_limit.as_ref(), true);
                let viewer = self.store.board.viewer.clone();
                let threads = *threads;
                self.take_nodes(ids, r.data.nodes, |me, raw| {
                    let d = digest::detail(&raw, &viewer, &me.rules);
                    let more = threads < THREADS_WIDE
                        && raw.review_threads.total_count > raw.review_threads.nodes.len();
                    if more {
                        me.wide.push(raw.id.clone());
                    }
                    let t = talk::talk(&raw, &viewer, &me.rules, &d);
                    me.talks.retain(|o| o.id != t.id);
                    me.talks.push(t);
                    let unseen = digest::unseen(&raw);
                    me.store.apply_part(&raw.id, d, now, unseen, more);
                });
                self.batch = (self.batch + 1).min(DETAIL_MAX);
                Ok(())
            }
            Job::Checks(ids) => {
                let r: Reply<NodesData<RawChecks>> =
                    self.net.send(query::CHECKS, json!({ "ids": ids }))?;
                self.account(r.data.rate_limit.as_ref(), true);
                self.take_nodes(ids, r.data.nodes, |me, raw| {
                    let c = digest::failed_checks(&raw);
                    me.store.apply_checks(&raw.id, c, now);
                });
                Ok(())
            }
        }
    }

    fn organizations(&mut self, now: Ts) -> Result<(), FetchError> {
        let r: Reply<OrganizationsData> = self.net.send(query::ORGANIZATIONS, json!({}))?;
        self.account(r.data.rate_limit.as_ref(), true);
        let me = r.data.viewer;
        self.store.set_viewer(&me.login);
        self.store.limit(&self.scope);
        let mut names: Vec<String> = me
            .organizations
            .nodes
            .into_iter()
            .flatten()
            .map(|o| o.login)
            .collect();
        // They end up inside a search.
        names.retain(|n| valid_repo(&format!("{n}/x")));
        if self.store.board.organizations.as_ref() != Some(&names) {
            self.store.board.organizations = Some(names);
            self.store.board.month_merged_organizations = None;
            // Their count comes with the list.
            self.next_list = now;
        }
        self.next_organizations = now + REFRESH_ORGANIZATIONS_SECS;
        Ok(())
    }

    fn list(&mut self, now: Ts) -> Result<(), FetchError> {
        let month = month_start(now);
        let mut limits = String::new();
        for r in self.scope.exclude.iter().take(MAX_EXCLUDES_IN_QUERY) {
            limits.push_str(" -repo:");
            limits.push_str(r);
        }
        let open = format!("is:pr is:open archived:false author:@me sort:updated-desc{limits}");
        let merged = format!(
            "is:pr is:merged author:@me merged:>={} sort:updated-desc{limits}",
            iso(day_start(now))
        );
        let month_q = format!("is:pr is:merged author:@me merged:>={}{limits}", iso(month));
        // Several of them mean any of them.
        let mut ours = month_q.clone();
        let organizations = self.store.board.organizations.iter().flatten();
        for o in organizations {
            ours.push_str(" org:");
            ours.push_str(o);
        }
        let limited = ours != month_q;
        self.seen_at = now;
        let r: Reply<ListData> = self.net.send(
            query::LIST,
            json!({"open": open, "merged": merged, "month": month_q, "ours": ours,
                "limited": limited, "first": self.page}),
        )?;
        self.pulse.warning = r.warning.map(|w| w.message(self.labels));
        let d = r.data;
        self.account(d.rate_limit.as_ref(), true);
        self.store.set_viewer(&d.viewer.login);
        self.store.limit(&self.scope);
        self.store.board.month_merged = d.month.issue_count;
        self.store.board.month_merged_organizations = d.ours.map(|c| c.issue_count);
        self.store.board.month_start = month;
        self.pages_left = MAX_PAGES;
        self.take_page(d.open, &open, false);
        self.take_page(d.merged, &merged, true);
        self.page = (self.page + 5).min(LIST_PAGE);
        self.reviews_left = 1;
        self.next_list = now + i64::from(self.pace.list_delay(now));
        Ok(())
    }

    fn take_page(&mut self, page: SearchPage, q: &str, merged: bool) {
        for l in page.nodes.into_iter().flatten() {
            let repo = &l.repository.name_with_owner;
            if valid_repo(repo) && self.scope.includes(repo) {
                self.store.apply_light(l);
            }
        }
        let more = page.page_info.has_next_page && self.pages_left > 0;
        if let (true, Some(after)) = (more, page.page_info.end_cursor) {
            self.pages_left -= 1;
            self.more.push(More {
                q: q.to_owned(),
                after,
                merged,
            });
        }
    }

    /// A `null` is a pull request that is gone or no longer visible.
    fn take_nodes<N>(
        &mut self,
        ids: &[String],
        nodes: Vec<Option<N>>,
        mut apply: impl FnMut(&mut Self, N),
    ) {
        for (id, node) in ids.iter().zip(nodes) {
            match node {
                Some(n) => apply(self, n),
                None => self.store.hidden(id, self.last_now),
            }
        }
    }

    fn account(&mut self, rl: Option<&RateLimit>, listing: bool) {
        let Some(rl) = rl else { return };
        self.pace.quota = Some(Quota {
            limit: rl.limit,
            remaining: rl.remaining,
            reset_at: rl.reset_at,
        });
        self.pulse.remaining = Some(rl.remaining);
        self.pulse.limit = Some(rl.limit);
        if listing {
            self.pace.spent_list(rl.cost);
        } else {
            self.pace.spent_watch(rl.cost);
        }
    }

    /// The round counts as done once nothing is left over.
    fn finish_round(&mut self, now: Ts) {
        let pending = !self.more.is_empty()
            || !self.probing.is_empty()
            || !self.wide.is_empty()
            || self
                .store
                .board
                .prs
                .iter()
                .any(|p| p.detail.is_none() || p.detail_key != p.light_key);
        if pending {
            return;
        }
        let delay = self.pace.watch_delay(now);
        self.pulse.fetched_at = self.seen_at;
        self.pulse.interval = delay;
        self.next_watch = self.next_watch.max(self.seen_at + i64::from(delay));
        self.store.prime();
    }

    fn wait_for_quota(&mut self, now: Ts, until: Ts) {
        self.pulse.error = Some(
            FetchError::Limited {
                until: None,
                wait: None,
            }
            .message(self.labels),
        );
        self.pulse.next_try_at = until;
        self.hold_until = until.max(now + 1);
    }

    fn fail(&mut self, job: &Job, e: FetchError, now: Ts) {
        let backoff = i64::from(self.pace.failed());
        let mut until = now + backoff;
        match &e {
            // Took too long, or something in it cannot be read. Ask for half as
            // much, down to the one that causes it, which is then set aside.
            FetchError::Server(_) | FetchError::Decode(_) | FetchError::Rejected(_) => match job {
                Job::Detail { ids, .. } if ids.len() > 1 => {
                    self.batch = (ids.len() / 2).max(1);
                }
                Job::Detail { ids, .. } => {
                    for id in ids {
                        self.store.detail_failed(id, now);
                    }
                    self.store.refile(now);
                }
                Job::Checks(ids) => {
                    // The names of the checks are not worth holding up the rest.
                    for id in ids {
                        self.store.checks_failed(id, now);
                    }
                }
                Job::Probe(ids) => self.probe = (ids.len() / 2).max(1),
                Job::Organizations => {}
                Job::List | Job::Page { .. } => self.page = (self.page / 2).max(MIN_PAGE),
            },
            FetchError::Limited { until: u, wait } => {
                // Do as told, or wait a minute or more when told nothing.
                until = u
                    .or(wait.map(|w| now + i64::from(w)))
                    .unwrap_or(now + 60 * i64::from(self.pace.failures().min(10)))
                    .max(now + 1);
            }
            FetchError::Auth(_) => {
                if self.renewed {
                    until = now + 60;
                } else {
                    // Carries on by itself if someone logged in again with `gh`.
                    self.renewed = true;
                    if self.net.renew().is_ok() {
                        until = now + 1;
                    }
                }
            }
            _ => {}
        }
        self.pulse.error = Some(e.message(self.labels));
        self.pulse.next_try_at = until;
        self.hold_until = until;
        // Start over. Missing details show up again from the state of the board.
        self.more.clear();
        self.probing.clear();
        let known: HashSet<&str> = self.store.board.prs.iter().map(|p| p.id.as_str()).collect();
        self.wide.retain(|id| known.contains(id.as_str()));
        self.next_watch = until;
        if matches!(job, Job::List | Job::Page { .. }) {
            self.next_list = until;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::classify::Column;
    use crate::client::AuthError;
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, VecDeque};

    const T0: Ts = 1_800_000_000;

    /// Answers like GitHub would, from a small table of pull requests.
    #[derive(Default)]
    struct Fake {
        organizations: Vec<&'static str>,
        /// The searches of the last list.
        searches: Vec<String>,
        /// Always tells of one more page.
        endless: bool,
        prs: BTreeMap<u32, (Value, Value)>,
        fail: VecDeque<FetchError>,
        /// Ids whose details always time out.
        poison: Vec<u32>,
        log: Vec<(String, usize)>,
        spent: u32,
        remaining: u32,
        renewed: u32,
        clock: Ts,
        wide_error: Option<fn() -> FetchError>,
    }

    fn ts(t: Ts) -> String {
        jiff::Timestamp::from_second(t).unwrap().to_string()
    }

    impl Fake {
        fn add(&mut self, n: u32) {
            let light = json!({
                "id": format!("PR_{n}"), "number": n, "title": format!("title {n}"),
                "url": format!("https://github.com/example/web/pull/{n}"), "state": "OPEN", "isDraft": false,
                "createdAt": ts(T0 - 9_000), "updatedAt": ts(T0 - 9_000), "mergedAt": null,
                "mergeable": "MERGEABLE", "mergeStateStatus": "BLOCKED", "reviewDecision": "REVIEW_REQUIRED",
                "headRefOid": "h1", "headRefName": format!("feat-{n}"), "baseRefName": "main",
                "isInMergeQueue": false, "totalCommentsCount": 0,
                "repository": {"nameWithOwner": "example/web"}, "statusCheckRollup": {"state": "SUCCESS"}
            });
            let aki = json!({"__typename": "User", "login": "aki"});
            let detail = json!({
                "id": format!("PR_{n}"), "headRefOid": "h1",
                "commits": {"nodes": [{"commit": {"committedDate": ts(T0 - 9_000)}}]},
                "reviews": {"nodes": []}, "opinions": {"nodes": []},
                "reviewRequests": {"nodes": [{"requestedReviewer": aki}]},
                "asked": {"nodes": [{"createdAt": ts(T0 - 8_000), "requestedReviewer": aki}]},
                "labels": {"nodes": []}, "comments": {"nodes": []},
                "reviewThreads": {"totalCount": 0, "nodes": []}
            });
            self.prs.insert(n, (light, detail));
        }
        fn light(&mut self, n: u32) -> &mut Value {
            &mut self.prs.get_mut(&n).unwrap().0
        }
        fn detail(&mut self, n: u32) -> &mut Value {
            &mut self.prs.get_mut(&n).unwrap().1
        }
        fn thread(&mut self, n: u32, count: usize) {
            let at = ts(self.clock);
            let t = json!({"isResolved": false, "path": "a.rs", "line": 1, "comments": {"nodes": [
                {"bodyText": "why?", "createdAt": at, "url": "https://github.com/x", "author": {"__typename": "User", "login": "bo"}}]}});
            self.detail(n)["reviewThreads"] = json!({"totalCount": count, "nodes": vec![t; count]});
            self.light(n)["updatedAt"] = json!(at);
        }
        fn page(&self, want: &str, first: usize, skip: usize) -> Value {
            let all: Vec<&Value> = self
                .prs
                .values()
                .map(|p| &p.0)
                .filter(|l| l["state"] == want)
                // The search asks for those of today.
                .filter(|l| {
                    let at = l["mergedAt"].as_str().and_then(crate::text::parse_ts);
                    at.is_none_or(|at| at >= day_start(T0))
                })
                .collect();
            let nodes: Vec<&Value> = all.iter().skip(skip).take(first).copied().collect();
            let end = skip + nodes.len();
            json!({"pageInfo": {"hasNextPage": self.endless || end < all.len(), "endCursor": end.to_string()}, "nodes": nodes})
        }
        fn count(&self, name: &str) -> usize {
            self.log.iter().filter(|(q, _)| q == name).count()
        }
    }

    impl Transport for &mut Fake {
        fn send<T: DeserializeOwned>(
            &mut self,
            query: &'static str,
            v: Value,
        ) -> Result<Reply<T>, FetchError> {
            let name = query[6..].split(['(', ' ']).next().unwrap().to_owned();
            let ids: Vec<u32> = v["ids"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| i.as_str().unwrap()[3..].parse().unwrap())
                .collect();
            self.log.push((name.clone(), ids.len()));
            if let Some(e) = self.fail.pop_front() {
                return Err(e);
            }
            let first = v["first"].as_u64().unwrap_or(0) as usize;
            let threads = v["threads"].as_u64().unwrap_or(0) as usize;
            // GitHub's published formula, see docs/architecture.md.
            let cost = match name.as_str() {
                "Detail" => ((ids.len() * (8 + threads)) as f64 / 100.0).round() as u32,
                _ => 1,
            }
            .max(1);
            self.spent += cost;
            self.remaining = self.remaining.saturating_sub(cost);
            let nodes = |pick: &dyn Fn(&(Value, Value)) -> Value| -> Vec<Value> {
                ids.iter()
                    .map(|n| self.prs.get(n).map_or(Value::Null, pick))
                    .collect()
            };
            let mut data = match name.as_str() {
                "Organizations" => json!({"viewer": {"login": "me", "organizations": {
                    "nodes": self.organizations.iter().map(|o| json!({"login": o})).collect::<Vec<_>>()}}}),
                "List" => {
                    self.searches = ["open", "merged", "month", "ours"]
                        .map(|k| v[k].as_str().unwrap().to_owned())
                        .to_vec();
                    json!({
                    "viewer": {"login": "me"}, "open": self.page("OPEN", first, 0),
                    "merged": self.page("MERGED", first, 0), "month": {"issueCount": 7},
                    "ours": v["limited"].as_bool().unwrap().then(|| json!({"issueCount": 3}))})
                }
                "Page" => {
                    let want = if v["q"].as_str().unwrap().contains("is:open") {
                        "OPEN"
                    } else {
                        "MERGED"
                    };
                    let skip = v["after"].as_str().unwrap().parse().unwrap();
                    json!({"page": self.page(want, first, skip)})
                }
                "Probe" => json!({"nodes": nodes(&|p| p.0.clone())}),
                "Detail" => {
                    if ids.iter().any(|n| self.poison.contains(n)) {
                        return Err(FetchError::Server(502));
                    }
                    if let Some(e) = self.wide_error.filter(|_| threads == THREADS_WIDE) {
                        return Err(e());
                    }
                    json!({"nodes": nodes(&|p| {
                        let mut d = p.1.clone();
                        let t = d["reviewThreads"]["nodes"].as_array_mut().unwrap();
                        t.truncate(threads);
                        d
                    })})
                }
                "Checks" => {
                    json!({"nodes": nodes(&|p| json!({"id": p.0["id"], "statusCheckRollup": {"contexts": {"nodes": [
                    {"__typename": "CheckRun", "name": "lint", "conclusion": "FAILURE", "detailsUrl": null}]}}}))})
                }
                other => panic!("{other}"),
            };
            data["rateLimit"] = json!({"cost": cost, "limit": 5_000, "remaining": self.remaining,
                "resetAt": ts(T0 + 3_600)});
            Ok(Reply {
                data: serde_json::from_value(data).unwrap(),
                warning: None,
            })
        }

        fn renew(&mut self) -> Result<(), FetchError> {
            self.renewed += 1;
            Ok(())
        }
    }

    fn fake(n: u32) -> Fake {
        let mut f = Fake {
            endless: false,
            remaining: 5_000,
            clock: T0,
            wide_error: None,
            ..Fake::default()
        };
        (1..=n).for_each(|i| f.add(i));
        f
    }

    /// An engine after its first round, for tests elsewhere.
    pub fn loaded() -> Engine<impl Transport> {
        let mut e = engine(Box::leak(Box::new(fake(2))));
        settle(&mut e, T0);
        e
    }

    fn engine(f: &mut Fake) -> Engine<&mut Fake> {
        Engine::new(f, "github.com", &Config::default(), None)
    }

    /// Runs until there is nothing to do and returns the time of the next step.
    fn settle(e: &mut Engine<&mut Fake>, now: Ts) -> Ts {
        for _ in 0..200 {
            if let Step::Idle(at) = e.step(now) {
                return at;
            }
        }
        panic!("never settles");
    }

    fn column(e: &Engine<&mut Fake>, n: u32) -> Option<Column> {
        e.board().prs.iter().find(|p| p.number == n)?.column
    }

    #[test]
    fn first_round_loads_everything_and_then_waits_five_seconds() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        assert_eq!(settle(&mut e, T0), T0 + 5);
        assert_eq!(e.board().prs.len(), 3);
        assert_eq!((e.board().month_merged, e.board().loading), (7, 0));
        assert_eq!(column(&e, 1), Some(Column::InReview));
        assert_eq!(e.pulse.fetched_at, T0);
        assert!(e.board().prs.iter().all(|p| p.moved_at == 0));
        let names: Vec<_> = f.log.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["List", "Detail"]);
    }

    #[test]
    fn changes_show_up_with_the_next_watch() {
        let mut f = fake(2);
        let mut e = engine(&mut f);
        let t = settle(&mut e, T0);
        e.net.light(1)["statusCheckRollup"]["state"] = json!("FAILURE");
        let t = settle(&mut e, t);
        assert_eq!(column(&e, 1), Some(Column::NeedsWork));
        let pr = &e.board().prs[0];
        assert_eq!(
            (pr.failed_checks[0].name.as_str(), pr.moved_at),
            ("lint", T0 + 5)
        );

        // A comment needs the details, which come in the same round.
        e.net.clock = t;
        e.net.thread(2, 1);
        let t = settle(&mut e, t);
        assert_eq!(column(&e, 2), Some(Column::NeedsWork));

        // A merge is noticed without waiting for the list.
        let l = e.net.light(2);
        l["state"] = json!("MERGED");
        l["mergedAt"] = json!(ts(t));
        settle(&mut e, t);
        assert_eq!(column(&e, 2), Some(Column::Merged));
        assert_eq!(e.net.count("List"), 1);
    }

    #[test]
    fn a_resolved_thread_is_found_without_any_other_sign() {
        let mut f = fake(1);
        f.thread(1, 1);
        let mut e = engine(&mut f);
        let mut t = settle(&mut e, T0);
        assert_eq!(column(&e, 1), Some(Column::NeedsWork));
        e.net.detail(1)["reviewThreads"]["nodes"][0]["isResolved"] = json!(true);
        while t < T0 + 65 {
            t = settle(&mut e, t);
        }
        assert_eq!(column(&e, 1), Some(Column::InReview));
    }

    #[test]
    fn an_hour_fits_well_within_the_quota() {
        for (n, busy, most) in [(10, 0, 1_100), (60, 0, 1_400), (60, 10, 1_700)] {
            let mut f = fake(n);
            (1..=busy).for_each(|i| f.thread(i, 1));
            let mut e = engine(&mut f);
            let mut t = T0;
            while t < T0 + 3_600 {
                t = settle(&mut e, t).max(t + 1);
            }
            let (spent, probes, lists) = (e.net.spent, e.net.count("Probe"), e.net.count("List"));
            println!("{n} open, {busy} with threads: {spent} points an hour, {probes} watches");
            assert!(spent <= most, "{n} open: {spent} points");
            // A list covers the open ones too, so it takes the place of a watch.
            assert!(probes + lists >= 715, "{probes} {lists}");
        }
    }

    /// Merged at `at` with a follow-up, after it was open on the board.
    fn merged_with_followup(e: &mut Engine<&mut Fake>, n: u32, at: Ts) {
        let l = e.net.light(n);
        l["state"] = json!("MERGED");
        l["mergedAt"] = json!(ts(at));
        e.net.detail(n)["reviews"] = json!({"nodes": [{"state": "APPROVED", "commit": null,
            "body": "A separate PR is fine", "url": "https://github.com/x", "author": null,
            "submittedAt": ts(T0 - 9_000)}]});
    }

    /// Older ones are only here for their follow-ups, and cost less than when
    /// they were looked at every ten minutes.
    #[test]
    fn merged_ones_with_followups_cost_little() {
        let mut spent = Vec::new();
        for (n, most) in [(0, 1_010), (30, 1_030), (100, 1_060)] {
            let mut f = fake(60 + n);
            let mut e = engine(&mut f);
            settle(&mut e, T0);
            for i in 61..61 + n {
                merged_with_followup(&mut e, i, T0 - 3 * 86_400);
            }
            settle(&mut e, T0 + 5);
            assert_eq!(e.board().prs.len(), 60 + n as usize);
            let before = e.net.spent;
            let mut t = T0 + 6;
            while t < T0 + 3_720 {
                t = settle(&mut e, t).max(t + 1);
            }
            spent.push(e.net.spent - before);
            assert!(spent.last().unwrap() <= &most, "{n}: {spent:?}");
        }
        println!(
            "60 open, and 0, 30, and 100 merged with follow-ups: {spent:?} points in 62 minutes"
        );
    }

    #[test]
    fn one_merged_earlier_is_read_again_after_an_hour() {
        for (merged, after) in [
            (day_start(T0 + 5) - 1, REVIEW_MERGED_SECS),
            (day_start(T0 + 5), REVIEW_QUIET_SECS),
        ] {
            let mut f = fake(1);
            let mut e = engine(&mut f);
            settle(&mut e, T0);
            merged_with_followup(&mut e, 1, merged);
            settle(&mut e, T0 + 5);
            let before = e.net.count("Detail");
            // A second look needs a list, which comes every 30 seconds.
            settle(&mut e, T0 + 5 + after - 1);
            assert_eq!(e.net.count("Detail"), before, "{after}");
            settle(&mut e, T0 + 5 + after + 30);
            assert_eq!(e.net.count("Detail"), before + 1, "{after}");
        }
    }

    /// Those of the last two weeks are read again every hour, and older ones
    /// once a day.
    #[test]
    fn old_ones_that_nobody_did_cost_next_to_nothing() {
        let mut f = fake(260);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        for i in 61..261 {
            merged_with_followup(&mut e, i, T0 - 3 * 86_400);
        }
        settle(&mut e, T0 + 5);
        for p in &mut e.store.board.prs {
            p.merged_at = p.merged_at.map(|_| T0 - 60 * 86_400);
        }
        settle(&mut e, T0 + 35);
        let kept = |e: &Engine<&mut Fake>| {
            let prs = e.board().prs.iter();
            prs.filter(|p| p.state == PrState::Merged).count()
        };
        assert_eq!(kept(&e), 200);
        let before = e.net.spent;
        let mut t = T0 + 36;
        while t < T0 + 3_636 {
            t = settle(&mut e, t).max(t + 1);
        }
        let spent = e.net.spent - before;
        println!("60 open, and 200 merged long ago with follow-ups: {spent} points an hour");
        assert!(spent <= 970, "{spent}");
        settle(&mut e, T0 + 86_500);
        assert_eq!(kept(&e), 200);
    }

    /// The second and wider look must not come too late.
    #[test]
    fn a_followup_in_an_old_thread_survives_the_day() {
        for count in [THREADS_PER_PR, THREADS_PER_PR + 1] {
            let mut f = fake(1);
            f.thread(1, count);
            let mut e = engine(&mut f);
            settle(&mut e, T0);
            merged_with_followup(&mut e, 1, T0 - 86_400);
            let d = e.net.detail(1);
            d["reviews"] = json!({"nodes": []});
            let last = &mut d["reviewThreads"]["nodes"][count - 1]["comments"]["nodes"][0];
            last["body"] = json!("This can go to a separate PR");
            last["url"] = json!("https://github.com/x#discussion_r1");
            settle(&mut e, T0 + 5);
            assert_eq!(e.board().prs.len(), 1, "{count}");
            assert_eq!(crate::later::all(&e.board().prs[0]).len(), 1, "{count}");
            let detail = |e: &Engine<&mut Fake>| e.net.count("Detail");
            let before = detail(&e);
            settle(&mut e, T0 + 65);
            assert_eq!(detail(&e), before, "nothing is asked for again");
        }
    }

    /// The wider look fails for a while. The rest of the board goes on, and the
    /// follow-up is still found later.
    #[test]
    fn a_wide_look_that_fails_is_tried_again() {
        for error in [
            || FetchError::Network("slow".into()),
            || FetchError::Server(502),
        ] {
            let mut f = fake(1);
            f.thread(1, THREADS_PER_PR + 1);
            let mut e = engine(&mut f);
            settle(&mut e, T0);
            merged_with_followup(&mut e, 1, T0 - 86_400);
            let d = e.net.detail(1);
            d["reviews"] = json!({"nodes": []});
            let last = &mut d["reviewThreads"]["nodes"][THREADS_PER_PR]["comments"]["nodes"][0];
            last["body"] = json!("This can go to a separate PR");
            e.net.wide_error = Some(error);
            let before = (e.net.count("List"), e.net.count("Detail"));
            let mut t = T0 + 5;
            while t < T0 + 600 {
                t = settle(&mut e, t).max(t + 1);
            }
            let spent = (e.net.count("List"), e.net.count("Detail"));
            assert!(spent.0 - before.0 >= 15, "{spent:?} {before:?}");
            assert!(spent.1 - before.1 <= 4, "{spent:?} {before:?}");
            assert_eq!(e.board().prs.len(), 1);
            e.net.wide_error = None;
            settle(&mut e, T0 + 2 * HOUR);
            settle(&mut e, T0 + 2 * HOUR + 40);
            assert_eq!(crate::later::all(&e.board().prs[0]).len(), 1);
        }
    }

    #[test]
    fn many_pull_requests_are_paged() {
        let mut f = fake(120);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        assert_eq!(e.board().prs.len(), 120);
        assert_eq!(e.board().loading, 0);
        settle(&mut e, T0 + 5);
        assert_eq!(f.count("Page"), 2);
        let probes: Vec<usize> = f
            .log
            .iter()
            .filter(|(q, _)| q == "Probe")
            .map(|(_, n)| *n)
            .collect();
        assert_eq!(probes.iter().sum::<usize>(), 120);
        assert!(probes.iter().all(|n| *n <= 100));
    }

    #[test]
    fn a_list_without_an_end_is_left() {
        let mut f = fake(3);
        f.endless = true;
        let mut e = engine(&mut f);
        for _ in 0..3 * MAX_PAGES {
            let _ = e.step(T0);
        }
        assert_eq!(f.count("Page"), MAX_PAGES);
    }

    #[test]
    fn names_that_github_does_not_allow_stay_out() {
        let mut f = fake(3);
        f.light(1)["repository"]["nameWithOwner"] = json!("a/web\u{1b}]0;x\u{7}");
        f.light(2)["repository"]["nameWithOwner"] = json!("../../x");
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        assert_eq!(e.board().prs.len(), 1);
    }

    fn only_organizations() -> Config {
        Config {
            organizations_only: true,
            ..Config::default()
        }
    }

    #[test]
    fn the_board_can_be_limited_to_organizations() {
        let mut f = fake(3);
        f.organizations = vec!["Acme", "bad name org:x"];
        f.light(1)["repository"]["nameWithOwner"] = json!("acme/web");
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        assert_eq!(e.board().prs.len(), 3);
        assert_eq!(e.board().organizations, None, "not asked without need");
        e.reconfigure(&only_organizations());
        settle(&mut e, T0 + 5);
        assert_eq!(e.board().organizations, Some(vec!["Acme".to_owned()]));
        let (every, ours) = e.net.searches.split_at(3);
        assert!(every.iter().all(|q| !q.contains("org:")), "{every:?}");
        assert!(ours[0].ends_with(" org:Acme"), "{ours:?}");
        // Both views are on the board, so switching asks for nothing.
        assert_eq!(e.board().prs.len(), 3);
        let mut shown = e.board().clone();
        shown.limit(&only_organizations().scope(shown.organizations.as_deref()));
        assert_eq!((shown.prs.len(), shown.month_merged), (1, 3));
        let mut every = e.board().clone();
        every.limit(&Config::default().scope(every.organizations.as_deref()));
        assert_eq!((every.prs.len(), every.month_merged), (3, 7));
        let (asked, before) = (e.net.log.len(), e.board().clone());
        for cfg in [Config::default(), only_organizations()] {
            e.reconfigure(&cfg);
            settle(&mut e, T0 + 6);
        }
        assert_eq!((e.net.log.len(), e.board()), (asked, &before));
    }

    /// Other settings still read everything again.
    #[test]
    fn another_setting_asks_again() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        let lists = e.net.count("List");
        e.reconfigure(&Config {
            count_bots: !Config::default().count_bots,
            ..only_organizations()
        });
        settle(&mut e, T0 + 5);
        assert_eq!(e.net.count("List"), lists + 1);
    }

    #[test]
    fn without_an_organization_everything_stays() {
        let mut f = fake(3);
        let mut e = Engine::new(&mut f, "github.com", &only_organizations(), None);
        settle(&mut e, T0);
        assert_eq!(e.board().prs.len(), 3);
        assert_eq!(e.board().organizations, Some(vec![]));
        assert_eq!(e.net.count("Organizations"), 1);
        settle(&mut e, T0 + 60);
        assert_eq!(e.net.count("Organizations"), 1, "not with every list");
        settle(&mut e, T0 + HOUR + 60);
        assert_eq!(e.net.count("Organizations"), 2);
    }

    /// Around the sizes of a page and of a query.
    #[test]
    fn none_one_and_full_pages() {
        for (n, pages) in [
            (0, 0),
            (1, 0),
            (49, 0),
            (50, 0),
            (51, 1),
            (100, 1),
            (101, 2),
        ] {
            let mut f = fake(n);
            let mut e = engine(&mut f);
            settle(&mut e, T0);
            assert_eq!(e.board().prs.len(), n as usize);
            assert!(e.board().prs.iter().all(|p| p.column.is_some()), "{n}");
            assert_eq!(e.board().loading, 0, "{n}");
            settle(&mut e, T0 + 5);
            assert_eq!(e.board().prs.len(), n as usize);
            assert_eq!(f.count("Page"), pages, "{n}");
            assert_eq!(f.count("Probe"), n.div_ceil(100) as usize, "{n}");
        }
    }

    #[test]
    fn offline_keeps_the_board_and_backs_off() {
        let mut f = fake(2);
        let mut e = engine(&mut f);
        let t = settle(&mut e, T0);
        let before = e.board().clone();
        e.net.fail = vec![FetchError::Network("x".into()); 3].into();
        let mut waits = Vec::new();
        let mut now = t;
        for _ in 0..3 {
            let next = settle(&mut e, now);
            waits.push(next - now);
            now = next;
        }
        assert_eq!(waits, [5, 10, 20]);
        assert_eq!(e.board(), &before);
        assert!(e.pulse.error.is_some());
        assert_eq!(e.pulse.fetched_at, T0);
        settle(&mut e, now);
        assert!(e.pulse.error.is_none());
        assert_eq!(e.pulse.fetched_at, now);
    }

    #[test]
    fn one_unreadable_pull_request_does_not_hide_the_others() {
        let mut f = fake(8);
        f.poison = vec![5];
        let mut e = engine(&mut f);
        let mut now = T0;
        while e.pulse.fetched_at == 0 {
            now = settle(&mut e, now);
            assert!(now < T0 + 200);
        }
        assert_eq!(e.board().loading, 0);
        assert!(
            e.board()
                .prs
                .iter()
                .all(|p| p.column == Some(Column::InReview))
        );
        let missing: Vec<u32> = e
            .board()
            .prs
            .iter()
            .filter(|p| p.detail.as_ref().unwrap().missing)
            .map(|p| p.number)
            .collect();
        assert_eq!(missing, [5]);
    }

    #[test]
    fn unreadable_check_names_do_not_stop_the_watch() {
        let mut f = fake(2);
        let mut e = engine(&mut f);
        let t = settle(&mut e, T0);
        e.net.light(1)["statusCheckRollup"]["state"] = json!("FAILURE");
        assert_eq!(e.step(t), Step::Worked);
        e.net.fail = vec![FetchError::Server(502)].into();
        let t = settle(&mut e, t);
        assert_eq!(column(&e, 1), Some(Column::NeedsWork));
        let watched = e.net.count("Probe");
        settle(&mut e, t);
        assert_eq!(
            (e.net.count("Checks"), e.net.count("Probe")),
            (1, watched + 1)
        );
    }

    #[test]
    fn limits_are_obeyed() {
        let mut f = fake(1);
        f.fail = vec![FetchError::Limited {
            until: None,
            wait: Some(90),
        }]
        .into();
        let mut e = engine(&mut f);
        assert_eq!(settle(&mut e, T0), T0 + 90);
        e.refresh();
        assert_eq!(
            settle(&mut e, T0 + 1),
            T0 + 90,
            "a refresh does not jump the wait"
        );
        e.net.fail = vec![FetchError::Limited {
            until: None,
            wait: None,
        }]
        .into();
        assert_eq!(
            settle(&mut e, T0 + 90),
            T0 + 210,
            "a minute per failure when not told"
        );
        e.net.remaining = 1;
        assert_eq!(settle(&mut e, T0 + 210), T0 + 3_601);
        assert!(e.pulse.error.is_some());
        assert_eq!(e.net.remaining, 0);
    }

    #[test]
    fn expired_login_is_read_again_once() {
        let mut f = fake(1);
        f.fail = vec![FetchError::Auth(AuthError::Expired); 2].into();
        let mut e = engine(&mut f);
        assert_eq!(settle(&mut e, T0), T0 + 1);
        assert_eq!(settle(&mut e, T0 + 1), T0 + 61);
        settle(&mut e, T0 + 61);
        assert!(e.pulse.error.is_none());
        assert_eq!(f.renewed, 1);
    }

    /// Two that were merged some days ago, so no list has them. One has a
    /// follow-up that is still open, the other one that is done.
    fn with_homework(e: &mut Engine<&mut Fake>) {
        settle(e, T0);
        for n in [1, 2] {
            merged_with_followup(e, n, T0 - 3 * 86_400);
        }
        e.net.detail(2)["reviews"]["nodes"][0]["url"] = json!("https://github.com/y");
        settle(e, T0 + 5);
        let done = e.board().prs.iter().find(|p| p.number == 2).unwrap();
        let mark = crate::files::Mark {
            pr: done.id.clone(),
            done: true,
            but: None,
            at: T0,
        };
        let id = crate::later::all(done)[0].id.clone();
        let mut local = Local::default();
        local.followups.insert(id, mark);
        e.set_local(local);
    }

    fn numbers(e: &Engine<&mut Fake>) -> Vec<u32> {
        let mut all: Vec<u32> = e.board().prs.iter().map(|p| p.number).collect();
        all.sort_unstable();
        all
    }

    /// No list of GitHub brings them back, so what is left to do must not be
    /// lost with them.
    #[test]
    fn followups_come_back_with_their_repository() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        with_homework(&mut e);
        let mut c = Config::default();
        c.exclude("example/web");
        e.reconfigure(&c);
        settle(&mut e, T0 + 40);
        assert!(e.board().prs.is_empty());
        assert_eq!(
            e.board().aside.len(),
            2,
            "the open one and what is left to do"
        );
        // Also when prlane is started again in between.
        let json = serde_json::to_string(e.board()).unwrap();
        let saved = (serde_json::from_str(&json).unwrap(), Pulse::default());
        let mut f = fake(3);
        let mut e = Engine::new(&mut f, "github.com", &c, Some(saved));
        merged_with_followup(&mut e, 1, T0 - 3 * 86_400);
        merged_with_followup(&mut e, 2, T0 - 3 * 86_400);
        settle(&mut e, T0 + 80);
        assert!(e.board().prs.is_empty());
        e.reconfigure(&Config::default());
        settle(&mut e, T0 + 120);
        assert_eq!(numbers(&e), [1, 3]);
        assert!(e.board().aside.is_empty());
        // Read again, since a lot may have happened.
        let pr = e.board().prs.iter().find(|p| p.number == 1).unwrap();
        assert_eq!((pr.detail_at, crate::later::all(pr).len()), (T0 + 120, 1));
    }

    /// It was open, and has an approval that nobody here has read.
    #[test]
    fn one_merged_while_its_repository_was_excluded_is_read() {
        let mut f = fake(2);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        let mut c = Config::default();
        c.exclude("example/web");
        e.reconfigure(&c);
        settle(&mut e, T0 + 5);
        assert!(e.board().prs.is_empty());
        merged_with_followup(&mut e, 1, T0 - 2 * 86_400);
        e.net.light(2)["state"] = json!("CLOSED");
        e.reconfigure(&Config::default());
        // The next watch tells what became of them.
        settle(&mut e, T0 + 60);
        settle(&mut e, T0 + 65);
        assert_eq!(numbers(&e), [1]);
        assert_eq!(crate::later::all(&e.board().prs[0]).len(), 1);
    }

    #[test]
    fn followups_come_back_with_their_account_and_host() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        with_homework(&mut e);
        let me = e.board().viewer.clone();
        e.store.set_viewer("work");
        e.store.limit(&Scope::default());
        assert!(e.board().prs.is_empty(), "nobody else sees them");
        let scope = Scope::default();
        let elsewhere = Store::new("ghe.example.com", Some(e.board().clone()), &scope);
        assert!(elsewhere.board.prs.is_empty() && elsewhere.board.viewer.is_empty());
        // The same name there is another account.
        let mut elsewhere = elsewhere;
        elsewhere.set_viewer(&me);
        elsewhere.limit(&scope);
        assert!(elsewhere.board.prs.is_empty());
        e.store = Store::new("github.com", Some(elsewhere.board), &scope);
        assert!(e.board().prs.is_empty(), "nobody knows yet who it is");
        e.refresh();
        settle(&mut e, T0 + 60);
        assert_eq!(e.board().viewer, me);
        assert_eq!(numbers(&e), [1, 3]);
        // Read again at once, not with the next hour.
        assert!(e.board().prs.iter().all(|p| p.detail_at == T0 + 60));
    }

    /// Without single sign-on, GitHub shows nothing for a while.
    #[test]
    fn followups_stay_while_github_hides_them() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        with_homework(&mut e);
        let hidden = [1, 3].map(|n| (n, e.net.prs.remove(&n).unwrap()));
        settle(&mut e, T0 + 5 + HOUR + 40);
        // The one that is done stays for two weeks in any case.
        assert_eq!(numbers(&e), [1, 2]);
        assert_eq!(crate::later::all(&e.board().prs[0]).len(), 1);
        // Asked for again after an hour, and not before.
        let before = e.net.count("Detail");
        settle(&mut e, T0 + HOUR + 100);
        assert_eq!(e.net.count("Detail"), before);
        e.net.prs.extend(hidden);
        e.net.detail(1)["reviews"]["nodes"][0]["body"] = json!("Another PR for the docs, please");
        settle(&mut e, T0 + 3 * HOUR);
        settle(&mut e, T0 + 3 * HOUR + 40);
        assert_eq!(numbers(&e), [1, 2, 3]);
        let pr = e.board().prs.iter().find(|p| p.number == 1).unwrap();
        assert!(crate::later::all(pr)[0].excerpt.contains("docs"));
    }

    #[test]
    fn gone_closed_and_excluded_ones_leave() {
        let mut f = fake(3);
        let mut e = engine(&mut f);
        let t = settle(&mut e, T0);
        e.net.prs.remove(&1);
        e.net.light(2)["state"] = json!("CLOSED");
        let t = settle(&mut e, t);
        assert_eq!(e.board().prs.len(), 1);
        let mut c = Config::default();
        c.exclude("example/web");
        e.reconfigure(&c);
        assert!(e.board().prs.is_empty());
        settle(&mut e, t);
        assert!(e.board().prs.is_empty());
        e.reconfigure(&Config::default());
        settle(&mut e, t + 1);
        assert_eq!(e.board().prs.len(), 1);
    }

    #[test]
    fn crowded_threads_are_read_in_full() {
        let mut f = fake(1);
        f.thread(1, 45);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        assert_eq!(f.count("Detail"), 2);
    }

    #[test]
    fn a_saved_board_saves_queries() {
        let mut f = fake(40);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        let saved = (e.board().clone(), e.pulse.clone());
        assert_eq!(e.net.count("Detail"), 4);
        let mut f = fake(40);
        let mut e = Engine::new(&mut f, "github.com", &Config::default(), Some(saved));
        settle(&mut e, T0 + 60);
        assert_eq!(e.net.count("Detail"), 0);
        assert!(e.board().prs.iter().all(|p| p.moved_at == 0));
    }

    #[test]
    fn a_clock_set_back_does_not_freeze_it() {
        let mut f = fake(1);
        let mut e = engine(&mut f);
        settle(&mut e, T0);
        assert_eq!(settle(&mut e, T0 - 5_000), T0 - 4_995);
    }
}
