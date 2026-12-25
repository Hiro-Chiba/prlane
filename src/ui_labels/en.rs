use super::{Labels, Short};

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub const LABELS: Labels = Labels {
    columns: [
        "Needs my work",
        "In review",
        "Ready to merge",
        "Merged today",
    ],
    columns_short: ["My work", "In review", "Ready", "Merged today"],
    columns_tab: ["Work", "Review", "Ready", "Today"],
    merged: "merged",
    month_merged: "Merged this month",
    all_repos: "all repositories",
    excluded_count: |n| plural(n, "repository excluded", "repositories excluded"),
    today_merged: |n| format!("{n} today"),
    just_updated: "just updated",
    updated_ago: |age| format!("updated {age} ago"),
    loading: "loading",
    loading_left: |n| format!("loading, {n} left"),
    retry_in: |wait| format!("retrying in {wait}"),
    slowed_down: |every| format!("saving rate limit, every {every}"),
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
    comments: |n| plural(n, "review comment", "review comments"),
    behind: "branch is behind",
    blocked: "blocked by merge rules",
    no_reviewer: "no reviewer yet",
    rereview_not_requested: "re-review not requested",
    draft: "draft",
    rereview_by: |who| format!("re-review by {who}"),
    details_missing: "details unavailable",
    ci_running: "CI running",
    approved_ci_running: "approved, CI running",
    checking_merge: "checking mergeability",
    parent_first: |n| format!("#{n} goes first"),
    in_merge_queue: "in the merge queue",
    approved: "approved, CI passed",
    approved_no_ci: "approved, no CI",
    no_review_needed: "no review needed",
    pushed_after_approval: "pushed since",
    also_threads: "open comments",
    also_comments: "open comments",
    on_hold: "on hold",
    on_hold_for: |why| format!("on hold: {why}"),
    followups: |n| plural(n, "follow-up", "follow-ups"),

    short: Short {
        ci_failed: "CI failed",
        ci_running: "CI runs",
        merged: "merged",
        conflict: "conflict",
        changes_requested: "to fix",
        comments: |n| format!("answer {n}"),
        behind: "behind",
        blocked: "blocked",
        no_reviewer: "no review",
        rereview_not_requested: "ask again",
        rereview: "re-review",
        details_missing: "no data",
        checking_merge: "checking",
        parent_first: |n| format!("after #{n}"),
        in_merge_queue: "queued",
        approved: "approved",
        no_review_needed: "CI passed",
        followups: |n| plural(n, "later", "later"),
    },

    footer: &[
        ("jk", "scroll"),
        ("hl", "lane"),
        ("enter", "details"),
        ("o", "open"),
        ("x", "exclude"),
        ("?", "help"),
    ],
    footer_quit: ("q", "quit"),
    help_title: "Help",
    help: &[
        ("h l ← →", "change column"),
        ("j k ↑ ↓", "choose a card, scroll"),
        ("wheel", "scroll the lane"),
        ("click", "open the pull request, on its number and title"),
        ("1 2 3 4", "jump to a column"),
        ("g G", "first or last card"),
        ("enter", "show details"),
        ("o", "open in the browser"),
        ("p", "put on hold, or release"),
        ("d", "mark follow-ups done, or undo"),
        ("x", "exclude this repository"),
        ("u", "undo the last exclusion"),
        ("e", "choose repositories to exclude"),
        ("c", "change the spacing: auto, compact, roomy"),
        ("r", "refresh now"),
        ("q", "quit"),
    ],

    detail_branch: "Branch",
    detail_state: "Status",
    detail_reviewers: "Reviews",
    detail_checks: "Failed checks",
    detail_threads: "Comments to answer",
    detail_followups: "Follow-ups",
    detail_hold: "On hold",
    review_approved: "approved",
    review_changes: "changes requested",
    review_pending: "requested",
    bot: "bot",
    detail_footer: &[("jk", "scroll"), ("o", "open"), ("esc", "back")],

    repos_title: "Repositories to exclude",
    repos_empty: "No repositories yet",
    repos_footer: &[
        ("jk", "move"),
        ("space", "exclude or include"),
        ("esc", "close"),
    ],

    excluded: |repo| format!("Excluded {repo}. Press u to undo"),
    included: |repo| format!("Included {repo} again"),
    hold_prompt: "Why is it on hold? (optional)",
    hold_footer: &[("enter", "put on hold"), ("esc", "cancel")],
    hold_off: |pr| format!("Released {pr}"),
    followup_done: |pr| format!("Marked the follow-ups of {pr} as done"),
    followup_undone: |pr| format!("Brought back the follow-ups of {pr}"),
    no_followups: "This pull request has no follow-ups",
    cannot_open: |url| format!("Cannot open the browser: {url}"),
    cannot_save: |why| format!("Cannot save: {why}"),
    refreshing: "Refreshing",

    offline: "cannot reach GitHub",
    no_gh: "GitHub CLI (gh) not found. Install it from https://cli.github.com",
    not_logged_in: |host| format!("not logged in, run: gh auth login --hostname {host}"),
    login_expired: "login expired, run: gh auth login",
    rate_limited: "waiting for the GitHub rate limit",
    server_error: |code| format!("GitHub error ({code})"),
    unreadable: |place| format!("unreadable answer ({place})"),
    refused: |why| format!("GitHub refused: {why}"),
    sso_needed: "Some organizations need single sign-on, so their pull requests are missing",
    some_hidden: "Some pull requests are not visible to you",
    timed_out: "timed out",
    no_terminal: "the board needs a terminal. For plain text, run prlane status",

    config_syntax: |path, why| format!("cannot read the settings ({path}): {why}"),
    config_range: |name, min, max| format!("{name} must be between {min} and {max}"),
    config_repo: |got| format!("write repositories as owner/name, not {got}"),
    config_host: |got| format!("write a bare host name, not {got}"),
    config_lang: |got| format!("unknown language: {got}"),
    config_saved: |path| format!("Saved {path}"),

    cli_about: "Watch your GitHub pull requests on a terminal kanban board",
    cli_examples: "\
Examples:
  prlane                      Open the board
  prlane watch                Keep the data fresh without a screen
  prlane status --json        Print the saved board as JSON, without asking GitHub
  prlane status web-app#142   Show one pull request in detail
  prlane config --exclude owner/name",
    cli_watch: "Keep the data fresh without a screen",
    cli_status: "Print the saved board, without asking GitHub",
    cli_status_after: "\
Exit codes:
  0  printed, up to date
  2  bad arguments, or several pull requests match
  3  printed, but old (for example, no prlane is running)
  4  nothing saved yet
  5  no such pull request on the board",
    cli_status_target: "web-app#142, owner/name#142, 142 or a pull request URL",
    cli_status_json: "Print JSON",
    cli_status_column: "Only this column",
    cli_status_branch: "Find the pull request by its branch",
    cli_status_max_age: "Exit with 3 when the data is older than this",
    cli_status_refresh: "Ask GitHub first",
    cli_config: "Show or change settings",
    cli_config_exclude: "Leave a repository off the board",
    cli_config_include: "Bring an excluded repository back",
    cli_config_animation: "Slide cards to their new place",
    cli_config_mouse: "Clicks and the wheel",
    cli_config_density: "Space between cards",
    cli_config_ascii: "Draw with ASCII only",
    cli_config_lang: "Display language",
    cli_doctor: "Check the login and measure what the queries cost",
    cli_demo: "Try the board with made-up data, without asking GitHub",
    watch_started: |dir| format!("Updating {dir}. Press Ctrl+C to stop"),

    status_none: "Nothing saved yet. Run prlane or prlane watch",
    status_stale: |age| format!("This is {age} old and may differ from GitHub"),
    status_not_running: "Nothing is updating it. Run prlane or prlane watch",
    status_not_found: |target| format!("Not on the board: {target}"),
    status_ambiguous: |target, found| format!("Several pull requests match {target}: {found}"),
    status_summary: |c, month| {
        format!(
            "Needs my work {}  In review {}  Ready {}  Today {}  This month {month}",
            c[0], c[1], c[2], c[3]
        )
    },

    doctor_login: |user, host| format!("Logged in as @{user} ({host})"),
    doctor_header: "Measured per query",
    doctor_list: "list  ",
    doctor_watch: "watch ",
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
    doctor_left: |left, limit, reset| format!("Left now: {left} of {limit} (resets at {reset})"),
    doctor_ok: "Five-second updates fit in the limit",
    doctor_tight: "Little is left, so updates slow down until the reset",
    doctor_data: |dir| format!("Data: {dir}"),
};
