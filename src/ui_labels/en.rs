use super::{Labels, Sample, Short};

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub const LABELS: Labels = Labels {
    columns: [
        "Needs action",
        "In review",
        "Ready to merge",
        "Merged today",
    ],
    columns_short: ["Needs action", "In review", "Ready", "Merged today"],
    columns_tab: ["Action", "Review", "Ready", "Today"],
    merged: "merged",
    month_merged: "Merged this month",
    open: "Open",
    open_count: |n| format!("{n} open"),
    draft_count: |n| plural(n, "draft", "drafts"),
    all_repos: "all repositories",
    excluded_count: |n| plural(n, "repository excluded", "repositories excluded"),
    organizations_only: "your organizations only",
    finding_organizations: "finding your organizations",
    no_organizations: "You are not in an organization",
    today_merged: |n| format!("{n} merged today"),
    just_updated: "just updated",
    updated_ago: |age| format!("updated {age} ago"),
    loading: "loading",
    loading_left: |n| format!("loading, {n} left"),
    retry_in: |wait| format!("retrying in {wait}"),
    slowed_down: |every| format!("rate limit low, every {every}"),
    empty_column: "none",
    more_above: |n| format!("↑{n}"),
    more_below: |n| format!("↓{n}"),
    density: ["Spacing: auto", "Spacing: compact", "Spacing: roomy"],
    too_small: "Please make the window a little larger",

    now: "now",
    seconds: |n| format!("{n}s"),
    minutes: |n| format!("{n}m"),
    hours: |n| format!("{n}h"),
    days: |n| format!("{n}d"),
    ago: |age| format!("{age} ago"),

    person: str::to_owned,
    and_others: |first, n| format!("{first} +{n}"),
    former_user: "a deleted user",
    hidden_team: "a hidden team",

    conflict: "conflict",
    ci_failed: "CI failed",
    ci_failed_one: |name| format!("CI failed: {name}"),
    ci_failed_many: |n| format!("CI failed: {}", plural(n, "check", "checks")),
    changes_requested: "changes requested",
    changes_requested_by: |who| format!("changes requested by {who}"),
    threads: |n| plural(n, "comment to answer", "comments to answer"),
    threads_or_more: |n| format!("{n}+ comments to answer"),
    comments: |n| plural(n, "review to answer", "reviews to answer"),
    behind: "branch is behind",
    blocked: "blocked by merge rules",
    no_reviewer: "review not requested",
    rereview_not_requested: "re-review not requested",
    draft: "draft",
    rereview_by: |who| format!("re-review requested from {who}"),
    details_missing: "details unavailable",
    ci_running: "CI running",
    approved_ci_running: "approved, CI running",
    checking_merge: "checking mergeability",
    parent_first: |n| format!("waiting for #{n} to merge"),
    in_merge_queue: "in the merge queue",
    approved: "approved, CI passed",
    approved_no_ci: "approved, no CI",
    no_review_needed: "no review needed",
    pushed_after_approval: "new commits since approval",
    also_threads: "comments to answer",
    also_comments: "reviews to answer",
    on_hold: "on hold",
    on_hold_for: |why| format!("on hold: {why}"),
    followups: |n| plural(n, "follow-up", "follow-ups"),
    followups_in_pr: |n| format!("{}, in a PR", plural(n, "follow-up", "follow-ups")),

    short: Short {
        ci_failed: "CI failed",
        ci_running: "in CI",
        merged: "merged",
        conflict: "conflict",
        changes_requested: "changes",
        comments: |n| format!("answer {n}"),
        behind: "behind",
        blocked: "blocked",
        no_reviewer: "not asked",
        rereview_not_requested: "ask again",
        rereview: "re-review",
        details_missing: "no data",
        checking_merge: "checking",
        parent_first: |n| format!("wait #{n}"),
        in_merge_queue: "queued",
        approved: "approved",
        no_review_needed: "CI passed",
        no_review_no_ci: "no CI",
        followups: |n| format!("{n} to do"),
        has_pr: "in a PR",
    },

    sample: Sample {
        search: "Search filters",
        csv: "Export to CSV",
        guide: "New quick start",
        steps: "Setup steps",
        retry: "Retry notices",
        invite: "Invite form",
        colors: "Color settings",
        load: "Load settings",
        terms: "Shared glossary",
        empty_query: "This also seems to filter when the text is empty",
        reuse: "An existing function could do this",
        asked: "Does this cover tags too?",
        answered: "Yes, I tried it with three tags",
        name: "`flag` could be called `is_filtered`",
        renamed: "Renamed",
        summary: "Reads well. Two small points are left",
        split: "Moved the query into its own function, so that the list can use it too",
        later: "LGTM. The error messages can go in a separate PR",
    },

    footer: &[
        ("jk", "choose"),
        ("hl", "lane"),
        ("enter", "details"),
        ("o", "open"),
        ("x", "exclude"),
        ("a", "orgs"),
        ("?", "help"),
    ],
    footer_quit: ("q", "quit"),
    help_title: "Help",
    help: &[
        ("h l ← →", "change lane, or card in the details"),
        ("j k ↑ ↓", "choose a card, scroll"),
        ("wheel", "scroll the lane"),
        ("click", "open the pull request, on its number and title"),
        ("1 2 3 4", "jump to a lane"),
        ("g G", "first or last card"),
        ("enter", "show details"),
        ("o", "open in the browser"),
        ("n N", "next or previous comment, which o opens"),
        ("p", "put on hold, or resume"),
        ("d", "mark follow-ups done, or undo"),
        ("f", "all follow-ups"),
        ("a", "only repositories of your organizations, or all"),
        ("x", "exclude this repository"),
        ("u", "undo the last exclusion"),
        ("e", "choose repositories to exclude"),
        ("c", "change the spacing: auto, compact, roomy"),
        ("b", "conflicts between your branches, found by git here"),
        ("r", "refresh now"),
        ("q", "quit"),
    ],

    detail_branch: "Branch",
    detail_state: "Status",
    detail_reviewers: "Reviews",
    detail_checks: "Failed checks",
    detail_threads: "Comments to answer",
    detail_followups: "Follow-ups",
    review_approved: "approved",
    review_changes: "changes requested",
    review_pending: "requested",
    detail_history: "Earlier",
    detail_next: ("n", "next"),
    review_dismissed: "dismissed",
    bot: "bot",
    talk_waiting: "to answer",
    talk_answered: "answered",
    talk_resolved: "resolved",
    talk_not_counted: "bot, not counted",
    talk_comment: "comment",
    text_cut: |n| {
        format!(
            "{} more only on GitHub",
            plural(n, "character", "characters")
        )
    },
    on_github: |n| {
        format!(
            "{} only on GitHub",
            plural(n, "older comment", "older comments")
        )
    },
    detail_footer: &[
        ("jk", "scroll"),
        ("hl", "cards"),
        ("o", "open"),
        ("esc", "back"),
    ],
    detail_done: ("d", "mark follow-ups done"),
    detail_undo: ("d", "reopen follow-ups"),

    followups_empty: "No follow-ups",
    followups_footer: &[
        ("jk", "choose"),
        ("d", "done, or undo"),
        ("o", "open"),
        ("enter", "details"),
        ("esc", "close"),
    ],
    followup_open: "to do",
    followup_mine: "you",
    followup_in: |pr| format!("in {pr}"),
    followup_maybe: |prs| format!("maybe in {prs}"),

    repos_title: "Repositories to exclude",
    repos_empty: "No repositories yet",
    repos_footer: &[
        ("jk", "move"),
        ("space", "exclude or include"),
        ("esc", "close"),
    ],

    excluded: |repo| format!("Excluded {repo}. Press u to undo"),
    included: |repo| format!("Included {repo} again"),
    organizations_on: "Only repositories of your organizations. Press a for all",
    organizations_off: "All repositories",
    hold_prompt: "Why is it on hold? (optional)",
    hold_footer: &[("enter", "put on hold"), ("esc", "cancel")],
    hold_off: |pr| format!("Took {pr} off hold"),
    followup_done: |pr| format!("Marked the follow-ups of {pr} as done"),
    followup_undone: |pr| format!("Reopened the follow-ups of {pr}"),
    no_followups: "This pull request has no follow-ups",
    one_followup_done: |pr| format!("Marked one follow-up of {pr} as done"),
    one_followup_undone: |pr| format!("Reopened one follow-up of {pr}"),
    done: "done",
    cannot_open: |url| format!("Cannot open the browser: {url}"),
    cannot_save: |why| format!("Cannot save: {why}"),
    refreshing: "Refreshing",

    offline: "cannot reach GitHub",
    no_gh: "GitHub CLI (gh) not found. Install it from https://cli.github.com",
    not_logged_in: |host| format!("not logged in, run: gh auth login --hostname {host}"),
    login_expired: "login expired, run: gh auth login",
    rate_limited: "waiting for the GitHub rate limit",
    server_error: |code| format!("GitHub error ({code})"),
    unreadable: |place| format!("could not parse the response ({place})"),
    refused: |why| format!("GitHub rejected the request: {why}"),
    sso_needed: "Some organizations need single sign-on, so their pull requests are missing",
    some_hidden: "Some pull requests are not visible to you",
    timed_out: "timed out",
    no_terminal: "the board needs a terminal. For plain text, run prlane status",

    config_syntax: |path, why| format!("cannot read the settings ({path}): {why}"),
    config_range: |name, min, max| format!("{name} must be between {min} and {max}"),
    config_repo: |got| format!("repositories must look like owner/name, not {got}"),
    config_host: |got| format!("the host must be a bare name, not {got}"),
    config_lang: |got| format!("unsupported language: {got}"),
    config_saved: |path| format!("Saved {path}"),

    cli_about: "Watch your GitHub pull requests on a terminal kanban board",
    cli_examples: "\
Examples:
  prlane                      Open the board
  prlane watch                Keep the data fresh without a screen
  prlane status --json        Print the saved board as JSON, without contacting GitHub
  prlane status web-app#142   Show one pull request in detail
  prlane config --exclude owner/name",
    cli_watch: "Keep the data fresh without a screen",
    cli_status: "Print the saved board, without contacting GitHub",
    cli_status_after: "\
Exit codes:
  0  printed, up to date
  2  bad arguments, or several pull requests match
  3  printed, but old (for example, no prlane is running)
  4  nothing saved yet
  5  no such pull request on the board",
    cli_status_target: "web-app#142, owner/name#142, 142 or a pull request URL",
    cli_status_json: "Print JSON",
    cli_status_history: "With one pull request, also what was answered or resolved",
    cli_status_column: "Only this lane",
    cli_status_branch: "Find the pull request by its branch",
    cli_status_max_age: "Exit with 3 when the data is older than this many seconds",
    cli_status_refresh: "Fetch from GitHub first",
    cli_followups: "List what was left for another pull request, without contacting GitHub",
    cli_followups_after: "\
Examples:
  prlane followups                      What is left, with the oldest first
  prlane followups --json web-app#142   Those of one pull request, with the whole comments
  prlane followups done 3f0c2a91be      Mark one as done
A pull request whose description links to the comment takes care of it, and once
that one is merged, the follow-up is done. The exit codes are those of status.",
    cli_followups_target: "An id, or a pull request as for status",
    cli_followups_all: "What is done, too",
    cli_followups_done: "Mark as done",
    cli_followups_reopen: "Mark as not done",
    cli_followups_id: "The id of a follow-up",
    cli_config: "Show or change settings",
    cli_config_exclude: "Leave a repository off the board",
    cli_config_include: "Bring an excluded repository back",
    cli_config_organizations: "Show only repositories of organizations you belong to",
    cli_config_animation: "Slide cards to their new place",
    cli_config_mouse: "Mouse clicks and wheel",
    cli_config_density: "Space between cards",
    cli_config_ascii: "Draw with ASCII only",
    cli_config_lang: "Display language",
    cli_skill: "Print the skill that tells coding agents how to use prlane",
    cli_doctor: "Check the login and measure what the queries cost",
    cli_demo_merged: "Merges this month to begin with. Shows every color in turn if left out",
    cli_demo: "Try the board with sample data, without contacting GitHub",
    watch_started: |dir| format!("Updating {dir}. Press Ctrl+C to stop"),

    status_none: "Nothing saved yet. Run prlane or prlane watch",
    status_stale: |age| format!("This is {age} old and may differ from GitHub"),
    status_not_running: "Nothing is updating it. Run prlane or prlane watch",
    status_not_found: |target| format!("Not on the board: {target}"),
    status_history: |n| {
        format!(
            "{} before that. See them with --history",
            plural(n, "comment", "comments")
        )
    },
    status_ambiguous: |target, found| format!("Several pull requests match {target}: {found}"),

    doctor_login: |user, host| format!("Logged in as @{user} ({host})"),
    doctor_header: "Measured per query",
    doctor_list: "list",
    doctor_watch: "watch",
    doctor_detail: "detail",
    doctor_row: |name, prs, cost, ms| {
        format!(
            "  {name}  {}  {}  {ms} ms",
            plural(prs, "PR", "PRs"),
            plural(cost as usize, "point", "points")
        )
    },
    doctor_total: |per_hour, limit, percent| {
        format!("Estimated per hour: about {per_hour} points ({percent}% of {limit})")
    },
    doctor_left: |left, limit, reset| format!("Remaining: {left} of {limit} (resets at {reset})"),
    doctor_ok: "The current update interval fits in the rate limit",
    doctor_tight: "Little of the rate limit is left, so updates slow down until the reset",
    doctor_data: |dir| format!("Data: {dir}"),

    conflicts_title: "Conflicts between branches",
    conflicts_checking: "Trying the merges...",
    conflicts_checked: |n, base| format!("{} against {base}", plural(n, "branch", "branches")),
    conflicts_fetched: |age| format!("fetched {age}"),
    conflicts_none: "No conflicts",
    conflicts_left_out: "Not compared:",
    left_merged: "already merged",
    left_gone: "deleted on GitHub",
    left_old: "not touched for 30 days",
    left_too_many: "beyond the newest 50",
    left_not_fetched: "not on this machine, run git fetch",
    left_cannot_compare: "git cannot compare",
    conflicts_no_git: "git was not found",
    conflicts_old_git: |v| format!("git 2.39 or newer is needed. This is {v}"),
    conflicts_no_repository: "This folder is not in a git repository. Start prlane inside one",
    conflicts_no_base: "The main branch was not found. Name it with prlane conflicts --base",
    conflicts_no_remote: |host| format!("No remote of this repository is on {host}"),
    conflicts_no_access: |repo| format!("GitHub shows no repository {repo} to this account"),
    conflicts_unknown: |name| format!("No such branch or commit here: {name}"),
    conflicts_failed: |why| format!("git failed: {why}"),
    conflicts_footer: &[("jk", "scroll"), ("r", "check again"), ("esc", "close")],
    cli_conflicts: "Find branches that will conflict, without changing anything",
    cli_conflicts_after: "\
Examples:
  prlane conflicts                 All your local branches with each other
  prlane conflicts HEAD            Only what concerns the current branch
  prlane conflicts --others --json Also the open pull requests of other people
It tries the merges with git and leaves your files and branches alone. What is
not committed yet is not seen. Exit code 0 means no conflicts, 6 means that there
are some, 5 that a name is not known here, and 1 that it could not be checked.",
    cli_conflicts_branch: "Only what concerns this branch. HEAD is the current one",
    cli_conflicts_base: "The branch they go to, if it is not the default one of origin",
    cli_conflicts_others: "Also compare with open pull requests of others. Asks GitHub, 1 point for every 100",
};
