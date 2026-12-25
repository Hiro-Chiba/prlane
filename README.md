# prlane

[![Latest release](https://img.shields.io/github/v/release/Hiro-Chiba/prlane?label=release)](https://github.com/Hiro-Chiba/prlane/releases/latest)
[![Crates.io](https://img.shields.io/crates/v/prlane)](https://crates.io/crates/prlane)
[![Downloads](https://img.shields.io/crates/d/prlane)](https://crates.io/crates/prlane)
[![CI](https://github.com/Hiro-Chiba/prlane/actions/workflows/ci.yml/badge.svg)](https://github.com/Hiro-Chiba/prlane/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/crates/msrv/prlane)](Cargo.toml)

**Your pull requests, each in its lane.**

![prlane: reading comments, cards that slide to their next lane, hiding a repository, and settling a follow-up](https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/demo.gif)

A terminal kanban board for your own GitHub pull requests. It checks every five seconds, and cards slide to their new lane when something changes.

[日本語](README_ja.md) · [Download](https://github.com/Hiro-Chiba/prlane/releases/latest) · [User guide](docs/usage.md)

## Install

```bash
cargo install --locked prlane
```

Requires Rust 1.93+. No Rust? [Download a binary](https://github.com/Hiro-Chiba/prlane/releases/latest) for macOS, Linux, or Windows. [Installation details](docs/usage.md#get-started).

prlane uses the login of the [GitHub CLI](https://cli.github.com), so run `gh auth login` once if you have not.

## Usage

```bash
prlane                 # Open the board
prlane demo            # Try it with made-up data
prlane watch           # Keep the data fresh without a screen
prlane status --json   # Read the saved board from a script
```

| Lane | What is in it |
| --- | --- |
| Needs action | Review comments, failed CI, conflicts, drafts, no reviewer yet |
| In review | Waiting for a reviewer or for CI |
| Ready to merge | Approved, CI passed, no conflicts |
| Merged today | Today's merges, and older ones with follow-ups left |

| Key | Action |
| --- | --- |
| `h` `j` `k` `l` / arrows / wheel | Move |
| `Enter` | Show details |
| `o` / click on a title | Open in the browser |
| `a` | Only repositories of your organizations, or all |
| `x` / `u` | Exclude the repository, or undo |
| `?` | All keys |
| `q` | Quit |

It also fits a narrow pane beside your editor, one lane at a time. The number of merges changes color as it grows, up to a rainbow at 500.

<img src="https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/narrow.gif" width="420" alt="prlane in a narrow pane, going through the lanes until the 500th merge of the month">

prlane only reads from GitHub. It never merges, comments, or changes a pull request.

## For scripts and coding agents

`prlane status --json` prints the board saved on your machine. It asks GitHub nothing, so it is instant and uses none of your rate limit.

```bash
prlane status --json                       # Everything open, and what to do next
prlane status --json web-app#142           # One pull request, with its comments in full
prlane status --json --column needs_work   # One lane
```

`prlane skill` prints a skill that teaches coding agents to look here before they ask GitHub.

[Fields, exit codes, and how to set up an agent](docs/usage.md#scripts-and-coding-agents).

## Settings

```bash
prlane config --exclude owner/name   # Leave a repository off the board
prlane config --animation off        # No sliding
prlane config --lang ja              # Japanese
```

## Contributing

Feature ideas, behavior improvements, and bug fixes are welcome! Open an [issue](https://github.com/Hiro-Chiba/prlane/issues) or send a [pull request](https://github.com/Hiro-Chiba/prlane/pulls). See the [contributing guide](CONTRIBUTING.md) to get started.

<details>
<summary>More</summary>

[All keys and settings](docs/usage.md) · [Changelog](CHANGELOG.md) · [Architecture](docs/architecture.md) · [Releasing](docs/releasing.md)

</details>

[MIT license](LICENSE).
