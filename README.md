# prlane

[![Latest release](https://img.shields.io/github/v/release/Hiro-Chiba/prlane?label=release)](https://github.com/Hiro-Chiba/prlane/releases/latest)
[![Crates.io](https://img.shields.io/crates/v/prlane)](https://crates.io/crates/prlane)
[![Downloads](https://img.shields.io/crates/d/prlane)](https://crates.io/crates/prlane)
[![CI](https://github.com/Hiro-Chiba/prlane/actions/workflows/ci.yml/badge.svg)](https://github.com/Hiro-Chiba/prlane/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/crates/msrv/prlane)](Cargo.toml)

**Your pull requests, each in its lane.**

![prlane: reading review comments beside their code, a failed check, cards that slide to their next lane, a follow-up, filters, a pull request on hold, and the colors of the month up to the rainbow](https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/demo.gif)

A terminal kanban board for your own GitHub pull requests. It shows what waits for you, what waits for others, and what you can merge now.

[日本語](README_ja.md) · [Download](https://github.com/Hiro-Chiba/prlane/releases/latest) · [User guide](docs/usage.md)

## Highlights

- **Every card says what to do next.** Answer two comments, fix a check, ask for a review, or merge.
- **It stays up to date.** prlane checks every five seconds, and cards slide to their new lane.
- **Comments come with their code.** Read whole threads in the terminal, and press `o` to open the one you are at on GitHub.
- **Scripts and coding agents can read it too.** `prlane status --json` answers at once and asks GitHub nothing.
- **It only reads.** prlane never merges, comments, or changes a pull request.

## Install

```bash
cargo install --locked prlane
```

Requires Rust 1.93+. No Rust? [Download a binary](https://github.com/Hiro-Chiba/prlane/releases/latest) for macOS, Linux, or Windows. [Installation details](docs/usage.md#get-started).

prlane uses the login of the [GitHub CLI](https://cli.github.com), so run `gh auth login` once if you have not.

## Usage

```bash
prlane demo            # Try it with made-up data, no login needed
prlane                 # Open the board
prlane watch           # Keep the data fresh without a screen
prlane status --json   # Read the saved board from a script
prlane conflicts       # Find branches that will conflict, before you push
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
| `Enter` | Show details, `Esc` to go back |
| `n` / `N` | In the details, next or previous comment or failed check |
| `o` / click on a title | Open in the browser |
| `a` | Only repositories of your organizations, or all |
| `x` / `u` | Exclude the repository, or undo |
| `p` / `d` | Put on hold, or mark follow-ups done |
| `f` | What reviewers left for another pull request |
| `b` | Conflicts between your branches |
| `?` | All keys |
| `q` | Quit |

### Beside your editor

In a narrow pane it shows one lane at a time. The number of merges changes color as it grows, up to a rainbow at 500.

<img src="https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/narrow.gif" width="420" alt="prlane in a narrow pane, going through the lanes until the 500th merge of the month">

## For scripts and coding agents

`prlane status --json` prints the board saved on your machine, so it uses none of your rate limit.

```bash
prlane status --json                       # Everything open, and what to do next
prlane status --json web-app#142           # One pull request, with its comments in full
prlane status --json --column needs_work   # One lane
prlane followups --json                    # What reviewers left for another pull request
```

`prlane conflicts --json HEAD` tells whether the current branch will conflict with its base or with another one of yours. Only the local git is asked, and nothing in the repository changes. [More about it](docs/usage.md#conflicts-between-branches).

`prlane skill` prints a skill that teaches coding agents to look here before they ask GitHub.

[Fields, exit codes, and how to set up an agent](docs/usage.md#scripts-and-coding-agents).

## Settings

```bash
prlane config --exclude owner/name   # Leave a repository off the board
prlane config --animation off        # No sliding
prlane config --lang ja              # Another language
```

The screen speaks English, Japanese, Korean, Portuguese, Russian, and Simplified Chinese, and follows the language of your terminal. The last four were translated without a native speaker, so [corrections](CONTRIBUTING.md#adding-a-language) are very welcome.

## Contributing

Feature ideas, behavior improvements, and bug fixes are welcome! Open an [issue](https://github.com/Hiro-Chiba/prlane/issues) or send a [pull request](https://github.com/Hiro-Chiba/prlane/pulls). See the [contributing guide](CONTRIBUTING.md) to get started.

<details>
<summary>More</summary>

[All keys and settings](docs/usage.md) · [Changelog](CHANGELOG.md) · [Architecture](docs/architecture.md) · [Releasing](docs/releasing.md)

</details>

[MIT license](LICENSE).
