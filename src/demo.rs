//! Made-up data for `prlane demo`, the documentation and the tests.

use crate::classify::{Ci, Decision, Mergeability, PrState};
use crate::config::Scope;
use crate::conflicts::{Clash, File, Left, Report, Side, Why};
use crate::model::{Board, Check, Detail, FILE_VERSION, Followup, Note, Pr, Pulse, Who};
use crate::store::Store;
use crate::talk::{Item, Kind, Said, State, Talk, Text, Verdict};
use crate::text::{HOUR, Ts, day_start};
use crate::ui_labels::{Labels, Sample};

fn who(name: &str, at: Ts) -> Who {
    Who {
        name: name.into(),
        team: false,
        at: Some(at),
    }
}

/// One repository is personal, so that limiting the board has an effect.
const ORGANIZATION: &str = "example";
const PERSONAL: (&str, &str) = ("you", "cli-tool");
/// Merges of this month in personal repositories.
const PERSONAL_MERGES: u32 = 4;

fn pr(repo: &str, number: u32, title: &str, branch: &str, now: Ts) -> Pr {
    let owner = if repo == PERSONAL.1 {
        PERSONAL.0
    } else {
        ORGANIZATION
    };
    Pr {
        id: format!("demo-{repo}-{number}"),
        repo: format!("{owner}/{repo}"),
        number,
        title: title.into(),
        url: format!("https://github.com/{owner}/{repo}/pull/{number}"),
        branch: branch.into(),
        base: "main".into(),
        head: "0000000".into(),
        state: PrState::Open,
        draft: false,
        created_at: now - 50 * HOUR,
        updated_at: now - HOUR,
        merged_at: None,
        ci: Ci::Passed,
        merge: Mergeability::Ok,
        merge_checking: false,
        decision: Decision::ReviewRequired,
        queued: false,
        comments_total: 0,
        light_key: 1,
        detail: Some(Detail::default()),
        detail_key: 1,
        detail_at: now,
        failed_checks: vec![],
        checks_at: now,
        parent: None,
        column: None,
        reason: None,
        also: vec![],
        since: now,
        entered_at: now,
        moved_at: 0,
    }
}

fn edit(p: &mut Pr, f: impl FnOnce(&mut Detail)) {
    f(p.detail.get_or_insert_default());
}

fn approve(p: &mut Pr, name: &str, at: Ts) {
    p.decision = Decision::Approved;
    edit(p, |d| {
        d.reviewed = true;
        d.pending.clear();
        d.threads.clear();
        d.approvals = vec![who(name, at)];
    });
}

fn merge(p: &mut Pr, at: Ts) {
    p.state = PrState::Merged;
    p.merged_at = Some(at);
}

/// Today's merges stay today even when the demo runs just after midnight.
/// Moving them all to midnight would lose their order, so the times shrink.
fn earlier_today(now: Ts, ago: i64) -> Ts {
    let today = (now - day_start(now)).min(4 * HOUR);
    now - ago * today / (4 * HOUR)
}

fn prs(now: Ts, t: &Sample) -> Vec<Pr> {
    let mut v = Vec::new();

    let mut p = pr("web-app", 142, t.search, "search-filter", now);
    p.decision = Decision::ChangesRequested;
    edit(&mut p, |d| {
        d.reviewed = true;
        d.blockers = vec![who("mika", now - 5 * HOUR)];
        let note = |line, hours: i64, excerpt: &str| Note {
            author: "mika".into(),
            bot: false,
            path: Some("src/search/filter.ts".into()),
            line: Some(line),
            at: now - hours * HOUR,
            url: "https://github.com/example/web-app/pull/142#discussion_r1".into(),
            excerpt: excerpt.into(),
        };
        d.threads = vec![note(24, 5, t.empty_query), note(58, 4, t.reuse)];
    });
    v.push(p);

    let mut p = pr("api-server", 87, t.csv, "csv-export", now);
    p.ci = Ci::Failed;
    p.failed_checks = vec![Check {
        name: "unit-test".into(),
        url: Some("https://github.com/example/api-server/actions/runs/1".into()),
    }];
    p.entered_at = now - 2 * HOUR;
    edit(&mut p, |d| d.pending = vec![who("ken", now - 3 * HOUR)]);
    v.push(p);

    let mut p = pr("docs", 33, t.guide, "getting-started", now);
    p.draft = true;
    p.created_at = now - 30 * HOUR;
    v.push(p);

    let mut p = pr("docs", 31, t.steps, "update-steps", now);
    edit(&mut p, |d| d.pending = vec![who("mika", now - 26 * HOUR)]);
    v.push(p);

    let mut p = pr("api-server", 90, t.retry, "retry-notify", now);
    edit(&mut p, |d| d.pending = vec![who("ken", now - 4 * HOUR)]);
    v.push(p);

    let mut p = pr("web-app", 139, t.invite, "invite-form", now);
    approve(&mut p, "ken", now - 3 * HOUR);
    v.push(p);

    let mut p = pr("cli-tool", 14, t.colors, "color-setting", now);
    approve(&mut p, "mika", now - HOUR);
    v.push(p);

    let mut p = pr("cli-tool", 12, t.load, "load-config", now);
    approve(&mut p, "ken", now - 6 * HOUR);
    merge(&mut p, earlier_today(now, 2 * HOUR));
    edit(&mut p, |d| {
        d.followups = vec![Followup {
            author: "ken".into(),
            mine: false,
            url: "https://github.com/you/cli-tool/pull/12#pullrequestreview-1".into(),
            excerpt: t.later.into(),
            id: "3f0c2a91be".into(),
            at: now - 6 * HOUR,
            path: None,
            line: None,
            about: None,
            resolved: None,
            open_after_merge: false,
            answers: vec![],
            pr: None,
            several: false,
            done_at: None,
        }]
    });
    v.push(p);

    let mut p = pr("docs", 29, t.terms, "glossary", now);
    approve(&mut p, "mika", now - 7 * HOUR);
    merge(&mut p, earlier_today(now, 3 * HOUR));
    v.push(p);
    v
}

fn file(prs: Vec<Pr>, month_merged: u32, now: Ts, previous: Option<Board>) -> Board {
    let had_one = previous.is_some();
    let mut store = Store::new("github.com", previous, &Scope::default());
    store.set_viewer("you");
    if had_one {
        store.prime();
    }
    for p in prs {
        match store.board.prs.iter_mut().find(|o| o.id == p.id) {
            Some(old) => {
                *old = Pr {
                    column: old.column,
                    reason: old.reason,
                    moved_at: old.moved_at,
                    entered_at: old.entered_at,
                    ..p
                }
            }
            None => store.board.prs.push(p),
        }
    }
    store.board.month_merged = month_merged;
    store.refile(now);
    store.board
}

pub fn board(now: Ts, l: &Labels) -> (Board, Pulse) {
    (
        file(prs(now, &l.sample), 48, now, None),
        Pulse {
            version: FILE_VERSION,
            fetched_at: now,
            interval: 5,
            remaining: Some(4_700),
            limit: Some(5_000),
            ..Pulse::default()
        },
    )
}

/// Code that the comments of the demo are about, by the number of the line.
const DIFFS: [(u32, &str); 2] = [
    (
        24,
        "@@ -20,4 +20,5 @@\n   const words = text.trim().split(\" \");\n+  const found = items.filter((i) => matches(i, words));",
    ),
    (
        58,
        "@@ -55,2 +55,4 @@\n+function matches(item: Item, words: string[]) {\n+  return words.every((w) => item.title.includes(w));",
    ),
];

/// The conversation of a made-up pull request. What waits comes from the board,
/// and the one with a review also has a past.
pub fn talk(pr: &Pr, now: Ts, l: &Labels) -> Option<Talk> {
    let t = &l.sample;
    let said = |who: &str, ago: i64, text: &str| Said {
        author: who.into(),
        bot: false,
        at: now - ago * HOUR,
        url: format!("{}#discussion_r{ago}", pr.url),
        text: Text {
            text: text.into(),
            cut: 0,
        },
    };
    let item = |state, line, said| Item {
        kind: Kind::Thread,
        state,
        verdict: None,
        path: Some("src/search/filter.ts".into()),
        line,
        diff: line
            .and_then(|n| DIFFS.iter().find(|d| d.0 == n))
            .map(|d| d.1.into()),
        said,
        left_out: 0,
    };
    let d = pr.detail.as_ref()?;
    let mut items: Vec<Item> = d
        .threads
        .iter()
        .map(|n| {
            let ago = (now - n.at) / HOUR;
            item(
                State::Waiting,
                n.line,
                vec![said(&n.author, ago, &n.excerpt)],
            )
        })
        .collect();
    if d.blockers.iter().any(|b| b.name == "mika") {
        let own = |kind, verdict, said| Item {
            kind,
            verdict,
            path: None,
            ..item(State::Said, None, vec![said])
        };
        let review = Some(Verdict::Commented);
        items.extend([
            own(Kind::Review, review, said("mika", 6, t.summary)),
            item(
                State::Answered,
                Some(31),
                vec![said("ken", 26, t.asked), said("you", 25, t.answered)],
            ),
            own(Kind::Comment, None, said("you", 27, t.split)),
            item(
                State::Resolved,
                Some(12),
                vec![said("mika", 30, t.name), said("you", 29, t.renamed)],
            ),
        ]);
    }
    Some(Talk {
        version: FILE_VERSION,
        id: pr.id.clone(),
        items,
        ..Talk::default()
    })
}

/// What `b` shows, as if the branches of `web-app` were here.
pub fn conflicts(now: Ts) -> Report {
    let side = |branch: &str, pr| Side {
        branch: branch.into(),
        pr,
        ..Side::default()
    };
    let file = |path: &str, kind: &str| File {
        path: path.into(),
        kind: kind.into(),
    };
    Report {
        base: "origin/main".into(),
        fetched_at: Some(now - 2 * HOUR),
        branches: vec![
            side("search-filter", Some(142)),
            side("invite-form", Some(139)),
            side("faster-list", None),
        ],
        pairs: 3,
        conflicts: vec![Clash {
            a: side("search-filter", Some(142)),
            b: Some(side("faster-list", None)),
            base: "origin/main".into(),
            files: vec![
                file("src/list/filter.ts", "content"),
                file("src/list/old.ts", "modify/delete"),
            ],
        }],
        left_out: vec![Left {
            side: side("color-settings", None),
            why: Why::Merged,
            named: false,
        }],
    }
}

/// How many different boards `scene` has.
pub const SCENES: usize = 4;

/// This month's merges after `n` updates. Every merge steps over the start of
/// another color, unless the count to begin with is given.
pub fn month(n: usize, merged: Option<u32>) -> u32 {
    let before = merged.unwrap_or([29, 99, 299, 499, 735][n / SCENES % 5]);
    before + u32::from(n % SCENES == 3)
}

/// Puts the count of the month on the board, and what limiting it needs.
pub fn count(board: &mut Board, merged: u32) {
    board.month_merged = merged;
    board.organizations = Some(vec![ORGANIZATION.into()]);
    board.month_merged_organizations = Some(merged.saturating_sub(PERSONAL_MERGES));
}

/// The board after `n` updates: a review is answered, one gets approved, one
/// is merged. Then it starts over.
pub fn scene(n: usize, now: Ts, previous: Board, l: &Labels) -> Board {
    let mut v = prs(now, &l.sample);
    let n = n % SCENES;
    let mut get = |repo: &str, number: u32, f: &dyn Fn(&mut Pr)| {
        let id = format!("demo-{repo}-{number}");
        if let Some(p) = v.iter_mut().find(|p| p.id == id) {
            f(p);
        }
    };
    if n >= 1 {
        get("web-app", 142, &|p| {
            edit(p, |d| {
                d.blockers.clear();
                d.threads.clear();
                d.pending = vec![who("mika", now)];
            })
        });
    }
    if n >= 2 {
        get("docs", 31, &|p| approve(p, "mika", now));
    }
    if n >= 3 {
        get("web-app", 139, &|p| merge(p, now));
    }
    file(v, if n >= 3 { 49 } else { 48 }, now, Some(previous))
}
