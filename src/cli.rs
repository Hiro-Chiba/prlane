use crate::classify::Column;
use crate::client::Github;
use crate::config::{Config, Density};
use crate::files::Paths;
use crate::followups;
use crate::runner::{self, Runner, Update};
use crate::status::{self, Answer, Ask};
use crate::ui_labels::{self, Labels};
use crate::{conflict_report, conflicts};
use crate::{doctor, text, ui};
use clap::builder::{PossibleValue, PossibleValuesParser};
use clap::{Arg, ArgAction, ArgGroup, ArgMatches, Command, value_parser};
use std::io::{IsTerminal, Write};
use std::process::ExitCode;
use std::sync::mpsc;

fn command(l: &'static Labels) -> Command {
    let on_off = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .value_name("on|off")
            .value_parser(PossibleValuesParser::new(["on", "off"]))
            .hide_possible_values(true)
            .help(help)
    };
    let repo = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .value_name("owner/name")
            .action(ArgAction::Append)
            .help(help)
    };
    let json = Arg::new("json")
        .long("json")
        .action(ArgAction::SetTrue)
        .help(l.cli_status_json);
    let max_age = Arg::new("max-age")
        .long("max-age")
        .value_name("SECONDS")
        .value_parser(value_parser!(i64).range(0..))
        .help(l.cli_status_max_age);
    let refresh = Arg::new("refresh")
        .long("refresh")
        .action(ArgAction::SetTrue)
        .help(l.cli_status_refresh);
    Command::new("prlane")
        .version(env!("CARGO_PKG_VERSION"))
        .about(l.cli_about)
        .after_help(l.cli_examples)
        .subcommand(Command::new("watch").about(l.cli_watch))
        .subcommand(
            Command::new("status")
                .about(l.cli_status)
                .after_help(l.cli_status_after)
                .arg(
                    Arg::new("target")
                        .value_name("PR")
                        .help(l.cli_status_target),
                )
                .arg(
                    Arg::new("branch")
                        .long("branch")
                        .value_name("NAME")
                        .conflicts_with("target")
                        .help(l.cli_status_branch),
                )
                .arg(
                    Arg::new("column")
                        .long("column")
                        .value_name("COLUMN")
                        .value_parser(PossibleValuesParser::new(Column::ALL.map(Column::code)))
                        .help(l.cli_status_column),
                )
                .arg(
                    Arg::new("history")
                        .long("history")
                        .action(ArgAction::SetTrue)
                        .requires("one")
                        .help(l.cli_status_history),
                )
                .group(ArgGroup::new("one").args(["target", "branch"]))
                .args([json.clone(), max_age.clone(), refresh.clone()]),
        )
        .subcommand(followups_command(l, [json, max_age, refresh]))
        .subcommand(
            Command::new("conflicts")
                .about(l.cli_conflicts)
                .after_help(l.cli_conflicts_after)
                .arg(
                    Arg::new("branch")
                        .value_name("BRANCH")
                        .action(ArgAction::Append)
                        .help(l.cli_conflicts_branch),
                )
                .arg(
                    Arg::new("base")
                        .long("base")
                        .value_name("BRANCH")
                        .help(l.cli_conflicts_base),
                )
                .arg(
                    Arg::new("others")
                        .long("others")
                        .action(ArgAction::SetTrue)
                        .help(l.cli_conflicts_others),
                )
                .arg(
                    Arg::new("json")
                        .long("json")
                        .action(ArgAction::SetTrue)
                        .help(l.cli_status_json),
                ),
        )
        .subcommand(
            Command::new("config")
                .about(l.cli_config)
                .arg(repo("exclude", l.cli_config_exclude))
                .arg(repo("include", l.cli_config_include))
                .arg(on_off("organizations-only", l.cli_config_organizations))
                .arg(on_off("animation", l.cli_config_animation))
                .arg(on_off("mouse", l.cli_config_mouse))
                .arg(
                    Arg::new("density")
                        .long("density")
                        .value_name("auto|compact|roomy")
                        .value_parser(PossibleValuesParser::new(Density::ALL.map(Density::code)))
                        .hide_possible_values(true)
                        .help(l.cli_config_density),
                )
                .arg(on_off("ascii", l.cli_config_ascii))
                .arg(
                    Arg::new("lang")
                        .long("lang")
                        .value_name("CODE")
                        .value_parser(PossibleValuesParser::new(
                            ui_labels::codes().into_iter().map(
                                // Spellings of a locale, which --help leaves out.
                                |code| match code {
                                    "zh-cn" => PossibleValue::new(code).aliases(["zh_cn", "zh"]),
                                    "pt" => PossibleValue::new(code).aliases(["pt_br", "pt-br"]),
                                    _ => PossibleValue::new(code),
                                },
                            ),
                        ))
                        .ignore_case(true)
                        .help(l.cli_config_lang),
                ),
        )
        .subcommand(Command::new("skill").about(l.cli_skill))
        .subcommand(Command::new("doctor").about(l.cli_doctor))
        .subcommand(
            Command::new("demo").about(l.cli_demo).arg(
                Arg::new("merged")
                    .long("merged")
                    .value_name("NUMBER")
                    .value_parser(value_parser!(u32).range(..100_000))
                    .help(l.cli_demo_merged),
            ),
        )
}

fn followups_command(l: &'static Labels, usual: [Arg; 3]) -> Command {
    let ids = Arg::new("id")
        .value_name("ID")
        .required(true)
        .action(ArgAction::Append)
        .help(l.cli_followups_id);
    let note = |name: &'static str, about| Command::new(name).about(about).arg(ids.clone());
    Command::new("followups")
        .about(l.cli_followups)
        .after_help(l.cli_followups_after)
        .args_conflicts_with_subcommands(true)
        .arg(
            Arg::new("target")
                .value_name("ID|PR")
                .help(l.cli_followups_target),
        )
        .arg(
            Arg::new("all")
                .long("all")
                .action(ArgAction::SetTrue)
                .help(l.cli_followups_all),
        )
        .args(usual)
        .subcommand(note("done", l.cli_followups_done))
        .subcommand(note("reopen", l.cli_followups_reopen))
}

pub fn main() -> ExitCode {
    // Help text needs a language before any setting is known to be valid.
    let m = command(ui_labels::choose(None)).get_matches();
    let paths = match Paths::locate() {
        Ok(p) => p,
        Err(e) => return fail(&e.to_string()),
    };
    let cfg = match Config::load(&paths.config_file()) {
        Ok(c) => c,
        Err(e) => return fail(&e.message(ui_labels::choose(None))),
    };
    let l = cfg.labels();
    let result = match m.subcommand() {
        Some(("status", a)) => return status(&paths, &cfg, a),
        Some(("followups", a)) => return followups(&paths, &cfg, a),
        Some(("conflicts", a)) => match conflicts(&paths, &cfg, a) {
            Ok(r) => return finish(r),
            Err(e) => Err(e),
        },
        Some(("config", a)) => config(&paths, cfg, a),
        Some(("skill", _)) => {
            print(include_str!("../skills/prlane/SKILL.md"));
            Ok(())
        }
        Some(("demo", a)) => ui::demo(cfg, a.get_one("merged").copied()),
        other => match cfg.host() {
            Err(e) => Err(e.message(l)),
            Ok(host) => match other {
                Some(("watch", _)) => watch(paths, cfg, host),
                Some(("doctor", _)) => doctor::run(&cfg, &host, &paths).map(|s| print(&(s + "\n"))),
                _ => ui::run(paths, cfg, host),
            },
        },
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}

fn fail(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "prlane: {}", text::clean_lines(message));
    ExitCode::FAILURE
}

/// A closed pipe, as in `prlane status | head`, is not an error.
fn print(s: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(s.as_bytes()).and_then(|()| out.flush());
}

/// Asks GitHub first when `--refresh` is there.
fn refresh(paths: &Paths, cfg: &Config, a: &ArgMatches) {
    let l = cfg.labels();
    if a.get_flag("refresh") {
        let done = cfg
            .host()
            .map_err(|e| e.message(l))
            .and_then(|h| runner::refresh_once(paths, cfg, &h));
        if let Err(e) = done {
            let _ = writeln!(std::io::stderr(), "prlane: {e}");
        }
    }
}

fn status(paths: &Paths, cfg: &Config, a: &ArgMatches) -> ExitCode {
    refresh(paths, cfg, a);
    let ask = Ask {
        target: a.get_one::<String>("target").cloned(),
        branch: a.get_one::<String>("branch").cloned(),
        column: a
            .get_one::<String>("column")
            .and_then(|c| Column::ALL.into_iter().find(|k| k.code() == c)),
        json: a.get_flag("json"),
        history: a.get_flag("history"),
        max_age: a.get_one::<i64>("max-age").copied(),
    };
    finish(status::answer(paths, cfg, &ask, text::now()))
}

fn followups(paths: &Paths, cfg: &Config, a: &ArgMatches) -> ExitCode {
    if let Some((what, a)) = a.subcommand() {
        let ids: Vec<String> = a.get_many("id").into_iter().flatten().cloned().collect();
        let done = what == "done";
        return finish(followups::note(paths, cfg, &ids, done, text::now()));
    }
    refresh(paths, cfg, a);
    let ask = followups::Ask {
        target: a.get_one::<String>("target").cloned(),
        all: a.get_flag("all"),
        json: a.get_flag("json"),
        max_age: a.get_one::<i64>("max-age").copied(),
    };
    finish(followups::answer(paths, cfg, &ask, text::now()))
}

fn conflicts(paths: &Paths, cfg: &Config, a: &ArgMatches) -> Result<Answer, String> {
    let l = cfg.labels();
    paths
        .prepare()
        .map_err(|e| (l.cannot_save)(&e.to_string()))?;
    let mut ask = conflicts::Ask {
        dir: std::env::current_dir().map_err(|e| e.to_string())?,
        scratch: paths.data_dir().to_owned(),
        base: a.get_one::<String>("base").cloned(),
        only: a
            .get_many("branch")
            .into_iter()
            .flatten()
            .cloned()
            .collect(),
        mine: paths.load_board().map_or(vec![], |b| conflicts::mine(&b)),
        others: vec![],
        now: text::now(),
    };
    let mut asked = None;
    if a.get_flag("others") {
        let host = cfg.host().map_err(|e| e.message(l))?;
        let repos = conflicts::repositories(&ask.dir, &ask.scratch, &host);
        let repos = repos.map_err(|p| conflict_report::problem(&p, l))?;
        if repos.is_empty() {
            return Err((l.conflicts_no_remote)(&host));
        }
        let mut net = Github::connect(&host).map_err(|e| e.message(l))?;
        let (pulls, about) = conflict_report::others(&mut net, &repos, l)?;
        ask.add(pulls);
        asked = Some(about);
    }
    let json = a.get_flag("json");
    Ok(conflict_report::answer(&ask, json, asked.as_ref(), l))
}

fn finish(r: Answer) -> ExitCode {
    print(&r.out);
    // Repeats what was asked for, such as the name of a branch by others.
    if !r.err.is_empty() {
        let _ = writeln!(std::io::stderr(), "{}", text::clean_lines(&r.err));
    }
    ExitCode::from(r.code)
}

fn config(paths: &Paths, mut cfg: Config, a: &ArgMatches) -> Result<(), String> {
    let path = paths.config_file();
    let before = cfg.clone();
    for r in a.get_many::<String>("exclude").into_iter().flatten() {
        cfg.exclude(r);
    }
    for r in a.get_many::<String>("include").into_iter().flatten() {
        cfg.include(r);
    }
    let on = |name: &str| a.get_one::<String>(name).map(|v| v == "on");
    cfg.organizations_only = on("organizations-only").unwrap_or(cfg.organizations_only);
    cfg.animation = on("animation").unwrap_or(cfg.animation);
    cfg.mouse = on("mouse").unwrap_or(cfg.mouse);
    if let Some(d) = a.get_one::<String>("density") {
        cfg.density = Density::ALL
            .into_iter()
            .find(|k| k.code() == d)
            .unwrap_or_default();
    }
    cfg.ascii = on("ascii").unwrap_or(cfg.ascii);
    if let Some(c) = a.get_one::<String>("lang") {
        cfg.lang = ui_labels::code(c).map(str::to_owned);
    }
    let l = cfg.labels();
    if cfg != before {
        cfg.save(&path).map_err(|e| e.message(l))?;
        // A running board picks the change up at once.
        let _ = paths.poke();
        print(&((l.config_saved)(&path.display().to_string()) + "\n"));
    } else {
        let json = serde_json::to_string_pretty(&cfg.shown()).map_err(|e| e.to_string())?;
        print(&format!("{}\n{json}\n", path.display()));
    }
    Ok(())
}

fn watch(paths: Paths, cfg: Config, host: String) -> Result<(), String> {
    let l = cfg.labels();
    let quiet = !std::io::stderr().is_terminal();
    let say = move |s: &str| {
        let _ = writeln!(std::io::stderr(), "{} {s}", text::hms(text::now()));
    };
    if !quiet {
        say(&(l.watch_started)(&paths.data_dir().display().to_string()));
    }
    // Held open for as long as the program runs.
    let (_keep, commands) = mpsc::channel();
    let mut last: Option<String> = None;
    Runner {
        paths,
        cfg,
        host,
        commands,
        publish: move |u| {
            if let Update::Pulse(p) = u {
                let problem = p.error.or(p.warning);
                if problem != last {
                    say(problem.as_deref().unwrap_or(l.just_updated));
                    last = problem;
                }
            }
            true
        },
    }
    .run()
    .map_err(|e| (l.cannot_save)(&e.to_string()))
}
