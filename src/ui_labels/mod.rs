//! Every word this tool shows. No other module contains display text.
//!
//! To add a language, copy `en.rs`, translate it and add one line to `ALL`.
//! `Labels` has no optional fields, so a missing phrase does not compile.
//! Phrases that take values are functions, which leaves word order and plural
//! forms to each language.

mod en;
mod ja;
mod ko;
mod pt;
mod ru;
mod zh_cn;

pub struct Labels {
    // Board
    pub columns: [&'static str; 4],
    /// At most 12 cells each, for narrow lanes.
    pub columns_short: [&'static str; 4],
    /// At most 8 cells each, for the row of names above a single lane.
    pub columns_tab: [&'static str; 4],
    pub merged: &'static str,
    pub month_merged: &'static str,
    pub open: &'static str,
    pub open_count: fn(usize) -> String,
    pub draft_count: fn(usize) -> String,
    pub all_repos: &'static str,
    pub excluded_count: fn(usize) -> String,
    pub organizations_only: &'static str,
    pub finding_organizations: &'static str,
    pub no_organizations: &'static str,
    pub today_merged: fn(usize) -> String,
    pub just_updated: &'static str,
    pub updated_ago: fn(&str) -> String,
    pub loading: &'static str,
    pub loading_left: fn(usize) -> String,
    pub retry_in: fn(&str) -> String,
    pub slowed_down: fn(&str) -> String,
    pub empty_column: &'static str,
    pub more_above: fn(usize) -> String,
    pub more_below: fn(usize) -> String,
    pub density: [&'static str; 3],
    pub too_small: &'static str,

    // Durations
    pub now: &'static str,
    pub seconds: fn(i64) -> String,
    pub minutes: fn(i64) -> String,
    pub hours: fn(i64) -> String,
    pub days: fn(i64) -> String,
    pub ago: fn(&str) -> String,

    // People
    pub person: fn(&str) -> String,
    pub and_others: fn(&str, usize) -> String,
    pub former_user: &'static str,
    pub hidden_team: &'static str,

    // What a card says
    pub conflict: &'static str,
    pub ci_failed: &'static str,
    pub ci_failed_one: fn(&str) -> String,
    pub ci_failed_many: fn(usize) -> String,
    pub changes_requested: &'static str,
    pub changes_requested_by: fn(&str) -> String,
    pub threads: fn(usize) -> String,
    pub threads_or_more: fn(usize) -> String,
    pub comments: fn(usize) -> String,
    pub behind: &'static str,
    pub blocked: &'static str,
    pub no_reviewer: &'static str,
    pub rereview_not_requested: &'static str,
    pub draft: &'static str,
    pub rereview_by: fn(&str) -> String,
    pub details_missing: &'static str,
    pub ci_running: &'static str,
    pub approved_ci_running: &'static str,
    pub checking_merge: &'static str,
    pub parent_first: fn(u32) -> String,
    pub in_merge_queue: &'static str,
    pub approved: &'static str,
    pub approved_no_ci: &'static str,
    pub no_review_needed: &'static str,
    pub pushed_after_approval: &'static str,
    pub also_threads: &'static str,
    pub also_comments: &'static str,
    pub on_hold: &'static str,
    pub on_hold_for: fn(&str) -> String,
    pub followups: fn(usize) -> String,
    /// All that are left have a pull request already.
    pub followups_in_pr: fn(usize) -> String,

    /// The same for the narrowest lane, whose rows have 14 cells. What is left
    /// beside a blank and the widest usual age, such as `23時間` or `260d`, is 7
    /// cells in Japanese and 9 in English. A test checks it.
    pub short: Short,

    /// Titles and comments of the made-up pull requests in `prlane demo`.
    pub sample: Sample,

    // Keys, shown as (key, what it does)
    pub footer: &'static [(&'static str, &'static str)],
    pub footer_quit: (&'static str, &'static str),
    pub help_title: &'static str,
    pub help: &'static [(&'static str, &'static str)],

    // Detail
    pub detail_branch: &'static str,
    pub detail_state: &'static str,
    pub detail_reviewers: &'static str,
    pub detail_checks: &'static str,
    pub detail_threads: &'static str,
    pub detail_followups: &'static str,
    pub review_approved: &'static str,
    pub review_changes: &'static str,
    pub review_pending: &'static str,
    /// What was answered, resolved or only said.
    pub detail_history: &'static str,
    /// Added when there are comments or failed checks.
    pub detail_next: (&'static str, &'static str),
    pub review_dismissed: &'static str,
    pub bot: &'static str,
    /// Whose turn it is in a thread, or what kind of comment it is.
    pub talk_waiting: &'static str,
    pub talk_answered: &'static str,
    pub talk_resolved: &'static str,
    pub talk_not_counted: &'static str,
    pub talk_comment: &'static str,
    /// The rest of a long text, or older comments, are only on GitHub.
    pub text_cut: fn(usize) -> String,
    pub on_github: fn(usize) -> String,
    pub detail_footer: &'static [(&'static str, &'static str)],
    /// Added when there are follow-ups.
    pub detail_done: (&'static str, &'static str),
    pub detail_undo: (&'static str, &'static str),

    // All follow-ups
    pub followups_empty: &'static str,
    pub followups_footer: &'static [(&'static str, &'static str)],
    /// Where one stands. What is done says `done`.
    pub followup_open: &'static str,
    /// Stands where the name of the author would.
    pub followup_mine: &'static str,
    pub followup_in: fn(&str) -> String,
    /// These pull requests name the one it was said on.
    pub followup_maybe: fn(&str) -> String,

    // Repositories to leave out
    pub repos_title: &'static str,
    pub repos_empty: &'static str,
    pub repos_footer: &'static [(&'static str, &'static str)],

    // Messages
    pub excluded: fn(&str) -> String,
    pub included: fn(&str) -> String,
    pub organizations_on: &'static str,
    pub organizations_off: &'static str,
    pub hold_prompt: &'static str,
    pub hold_footer: &'static [(&'static str, &'static str)],
    pub hold_off: fn(&str) -> String,
    pub followup_done: fn(&str) -> String,
    pub followup_undone: fn(&str) -> String,
    pub no_followups: &'static str,
    pub one_followup_done: fn(&str) -> String,
    pub one_followup_undone: fn(&str) -> String,
    /// Behind the heading of follow-ups that were dealt with.
    pub done: &'static str,
    pub cannot_open: fn(&str) -> String,
    pub cannot_save: fn(&str) -> String,
    pub refreshing: &'static str,

    // Problems
    pub offline: &'static str,
    pub no_gh: &'static str,
    pub not_logged_in: fn(&str) -> String,
    pub login_expired: &'static str,
    pub rate_limited: &'static str,
    pub server_error: fn(u16) -> String,
    pub unreadable: fn(&str) -> String,
    pub refused: fn(&str) -> String,
    pub sso_needed: &'static str,
    pub some_hidden: &'static str,
    pub timed_out: &'static str,
    pub no_terminal: &'static str,

    // Settings
    pub config_syntax: fn(&str, &str) -> String,
    pub config_range: fn(&str, u32, u32) -> String,
    pub config_repo: fn(&str) -> String,
    pub config_host: fn(&str) -> String,
    pub config_lang: fn(&str) -> String,
    pub config_saved: fn(&str) -> String,

    // Commands
    pub cli_about: &'static str,
    pub cli_examples: &'static str,
    pub cli_watch: &'static str,
    pub cli_status: &'static str,
    pub cli_status_after: &'static str,
    pub cli_status_target: &'static str,
    pub cli_status_json: &'static str,
    pub cli_status_history: &'static str,
    pub cli_status_column: &'static str,
    pub cli_status_branch: &'static str,
    pub cli_status_max_age: &'static str,
    pub cli_status_refresh: &'static str,
    pub cli_followups: &'static str,
    pub cli_followups_after: &'static str,
    pub cli_followups_target: &'static str,
    pub cli_followups_all: &'static str,
    pub cli_followups_done: &'static str,
    pub cli_followups_reopen: &'static str,
    pub cli_followups_id: &'static str,
    pub cli_config: &'static str,
    pub cli_config_exclude: &'static str,
    pub cli_config_include: &'static str,
    pub cli_config_organizations: &'static str,
    pub cli_config_animation: &'static str,
    pub cli_config_mouse: &'static str,
    pub cli_config_density: &'static str,
    pub cli_config_ascii: &'static str,
    pub cli_config_lang: &'static str,
    pub cli_doctor: &'static str,
    pub cli_skill: &'static str,
    pub cli_demo: &'static str,
    pub cli_demo_merged: &'static str,
    pub watch_started: fn(&str) -> String,

    // status
    pub status_none: &'static str,
    pub status_stale: fn(&str) -> String,
    pub status_not_running: &'static str,
    pub status_not_found: fn(&str) -> String,
    pub status_ambiguous: fn(&str, &str) -> String,
    pub status_history: fn(usize) -> String,

    // doctor
    pub doctor_login: fn(&str, &str) -> String,
    pub doctor_header: &'static str,
    pub doctor_list: &'static str,
    pub doctor_watch: &'static str,
    pub doctor_detail: &'static str,
    pub doctor_row: fn(&str, usize, u32, u64) -> String,
    pub doctor_total: fn(u32, u32, u32) -> String,
    pub doctor_left: fn(u32, u32, &str) -> String,
    pub doctor_ok: &'static str,
    pub doctor_tight: &'static str,
    pub doctor_data: fn(&str) -> String,

    // Conflicts between branches
    pub conflicts_title: &'static str,
    pub conflicts_checking: &'static str,
    /// How many branches, and what they go to.
    pub conflicts_checked: fn(usize, &str) -> String,
    /// How long ago this machine heard from the remote.
    pub conflicts_fetched: fn(&str) -> String,
    pub conflicts_none: &'static str,
    /// Above the names of what was not compared, each with one of these.
    pub conflicts_left_out: &'static str,
    pub left_merged: &'static str,
    pub left_gone: &'static str,
    pub left_old: &'static str,
    pub left_too_many: &'static str,
    pub left_not_fetched: &'static str,
    pub left_cannot_compare: &'static str,
    pub conflicts_no_git: &'static str,
    pub conflicts_old_git: fn(&str) -> String,
    pub conflicts_no_repository: &'static str,
    pub conflicts_no_base: &'static str,
    /// No remote of the clone is on this host.
    pub conflicts_no_remote: fn(&str) -> String,
    /// GitHub does not show this repository.
    pub conflicts_no_access: fn(&str) -> String,
    pub conflicts_unknown: fn(&str) -> String,
    pub conflicts_failed: fn(&str) -> String,
    pub conflicts_footer: &'static [(&'static str, &'static str)],
    pub cli_conflicts: &'static str,
    pub cli_conflicts_after: &'static str,
    pub cli_conflicts_branch: &'static str,
    pub cli_conflicts_base: &'static str,
    pub cli_conflicts_others: &'static str,
}

pub struct Short {
    pub ci_failed: &'static str,
    pub ci_running: &'static str,
    pub merged: &'static str,
    pub conflict: &'static str,
    pub changes_requested: &'static str,
    pub comments: fn(usize) -> String,
    pub behind: &'static str,
    pub blocked: &'static str,
    pub no_reviewer: &'static str,
    pub rereview_not_requested: &'static str,
    pub rereview: &'static str,
    pub details_missing: &'static str,
    pub checking_merge: &'static str,
    pub parent_first: fn(u32) -> String,
    pub in_merge_queue: &'static str,
    pub approved: &'static str,
    pub no_review_needed: &'static str,
    pub no_review_no_ci: &'static str,
    pub followups: fn(usize) -> String,
    pub has_pr: &'static str,
}

pub struct Sample {
    pub search: &'static str,
    pub csv: &'static str,
    pub guide: &'static str,
    pub steps: &'static str,
    pub retry: &'static str,
    pub invite: &'static str,
    pub colors: &'static str,
    pub load: &'static str,
    pub terms: &'static str,
    pub empty_query: &'static str,
    pub reuse: &'static str,
    pub asked: &'static str,
    pub answered: &'static str,
    pub name: &'static str,
    pub renamed: &'static str,
    pub summary: &'static str,
    pub split: &'static str,
    pub later: &'static str,
}

impl std::fmt::Debug for Labels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Labels")
    }
}

/// The first one is used when the locale matches none.
pub static ALL: &[(&str, &Labels)] = &[
    ("en", &en::LABELS),
    ("ja", &ja::LABELS),
    ("ko", &ko::LABELS),
    ("pt", &pt::LABELS),
    ("ru", &ru::LABELS),
    ("zh-cn", &zh_cn::LABELS),
];

pub fn codes() -> Vec<&'static str> {
    ALL.iter().map(|(code, _)| *code).collect()
}

/// An explicit setting wins, then the locale of the terminal.
pub fn choose(setting: Option<&str>) -> &'static Labels {
    pick(
        ALL,
        setting.map(str::to_owned).or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|k| std::env::var(k).ok())
                .find(|v| !v.is_empty())
        }),
    )
}

/// The code of a language in any usual spelling, such as `zh_CN` or `pt-BR`.
pub fn code(wanted: &str) -> Option<&'static str> {
    find(ALL, wanted).map(|(code, _)| *code)
}

fn pick(all: &[(&'static str, &'static Labels)], wanted: Option<String>) -> &'static Labels {
    find(all, &wanted.unwrap_or_default()).unwrap_or(&all[0]).1
}

fn find<'a, T>(all: &'a [(&'static str, T)], wanted: &str) -> Option<&'a (&'static str, T)> {
    let wanted = wanted.to_lowercase().replace('_', "-");
    let full = wanted.split(['.', '@']).next().unwrap_or_default();
    let language = full.split('-').next().unwrap_or_default();
    // Not for places that write traditional characters. English is closer to
    // them than words in the other script.
    let traditional = |part| ["tw", "hk", "mo", "hant"].contains(&part);
    let language = match language {
        "zh" if !full.split('-').any(traditional) => "zh-cn",
        other => other,
    };
    // The region comes first, so that zh-tw and zh-cn can both exist.
    [full, language]
        .iter()
        .find_map(|w| all.iter().find(|(code, _)| code == w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_and_setting_choose() {
        let now = |s: Option<&str>| pick(ALL, s.map(str::to_owned)).now;
        assert_eq!(now(Some("ja_JP.UTF-8")), "今");
        assert_eq!(now(Some("ja")), "今");
        assert_eq!(now(Some("en_US.UTF-8")), "now");
        assert_eq!(now(Some("xx_XX.UTF-8")), "now");
        assert_eq!(now(Some("C")), "now");
        assert_eq!(now(None), "now");
        let codes = |all: &[&str]| all.iter().map(|s| code(s)).collect::<Vec<_>>();
        assert_eq!(
            codes(&["zh_CN.UTF-8", "zh-Hans_CN.UTF-8", "zh_SG", "zh", "zh-cn"]),
            [Some("zh-cn"); 5]
        );
        assert_eq!(
            codes(&["zh_TW", "zh_HK", "zh-Hant_MO", "xx", ""]),
            [None; 5]
        );
        assert_eq!(codes(&["pt_BR.UTF-8", "pt_PT@euro", "PT"]), [Some("pt"); 3]);
        assert_eq!(
            codes(&["ko_KR.UTF-8", "ru_RU.UTF-8"]),
            [Some("ko"), Some("ru")]
        );
    }

    #[test]
    fn a_region_wins_over_its_language() {
        let all = [
            ("en", &en::LABELS),
            ("ja-jp", &ja::LABELS),
            ("ja", &en::LABELS),
        ];
        let now = |s: &str| pick(&all, Some(s.to_owned())).now;
        assert_eq!(now("ja_JP.UTF-8"), "今");
        assert_eq!(now("ja_XX.UTF-8"), "now");
    }

    #[test]
    fn numbers_choose_the_form_of_a_word() {
        let drafts = |lang: &str, n| (choose(Some(lang)).draft_count)(n);
        for (n, want) in [
            (0, "черновиков"),
            (1, "черновик"),
            (2, "черновика"),
            (4, "черновика"),
            (5, "черновиков"),
            (11, "черновиков"),
            (12, "черновиков"),
            (21, "черновик"),
            (22, "черновика"),
            (111, "черновиков"),
            (121, "черновик"),
        ] {
            assert_eq!(drafts("ru", n), format!("{n} {want}"));
        }
        assert_eq!(drafts("pt", 1), "1 rascunho");
        assert_eq!(drafts("pt", 2), "2 rascunhos");
    }

    #[test]
    fn lane_names_fit_their_cells() {
        for (lang, l) in ALL {
            for (names, max) in [(l.columns_short, 12), (l.columns_tab, 8)] {
                for name in names {
                    assert!(crate::text::width(name) <= max, "{lang} {name}");
                }
            }
        }
    }

    /// Display text belongs in this folder. Tests and comments are exempt.
    #[test]
    fn no_display_text_elsewhere() {
        fn visit(dir: &std::path::Path, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("ui_labels") {
                        visit(&path, bad);
                    }
                    continue;
                }
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                // Sample data and default search phrases are data, not labels.
                let data = [
                    "demo.rs",
                    "config.rs",
                    "later.rs",
                    "promise.rs",
                    "tongues.rs",
                ];
                if data.contains(&name.as_str()) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap();
                for (n, line) in code.lines().enumerate() {
                    let line = line.split("//").next().unwrap();
                    if line.chars().any(|c| c.is_alphabetic() && !c.is_ascii()) {
                        bad.push(format!("{name}:{}", n + 1));
                    }
                }
            }
        }
        let mut bad = Vec::new();
        visit(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut bad,
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
