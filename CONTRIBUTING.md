# Contributing to prlane

Thanks for considering a contribution! Please write issues, pull requests, commits, code, and comments in English, so that everyone can follow them.

## Setup

You need Git, Rust, and for the terminal tests Python 3 on Linux or macOS. `rust-toolchain.toml` pins the Rust version that CI uses, and `rustup` installs it by itself.

```bash
git clone https://github.com/Hiro-Chiba/prlane.git
cd prlane
cargo run -- demo   # Made-up data, no login needed
```

[Architecture](docs/architecture.md) explains how the parts fit together and why.

## Tests

Run these before opening a pull request. CI runs the same.

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/terminal_e2e.py --binary target/debug/prlane
```

[Testing](docs/testing.md) says what they cover, and how to check the queries and measure memory.

Test a limit from both sides: the last value before it and the first one after it, and for a list none, one, as many as fit, and one more. To see that a test works, shift the limit by one and watch it fail. A bug fix comes with a test that fails without it.

Use made-up repositories, names, and pull requests in tests and screenshots.

## Commits and pull requests

Commit messages and pull request titles follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<optional scope>): <what changes>

feat: scroll with the mouse wheel
fix(status): keep the exit code when the board is old
feat!: rename the column field
```

| Type | For |
| --- | --- |
| `feat` | Something new for people who use prlane |
| `fix` | A bug |
| `perf` | Less memory, time, or requests |
| `refactor` | Code that behaves the same |
| `docs`, `test`, `build`, `ci`, `chore` | Everything else, by what it touches |

Start in lower case, use the imperative, leave out the period at the end, and stay within 72 characters. Put the reason in the body when it is not obvious. An `!` marks a change that breaks the CLI, the settings, or the fields of `status --json`.

Only the title of a pull request is checked by CI. Commits are merged as they are, so tidy them up first.

Keep a pull request to one subject. For anything large, open an issue first, so that nobody works in vain. When the screen changes, show how it looks, with data from `prlane demo`. Add a line under `Unreleased` in [CHANGELOG.md](CHANGELOG.md) when people who use prlane would notice.

## Adding a language

Every word on the screen is in `src/ui_labels`, one file per language.

1. Copy `src/ui_labels/en.rs` and name it after the language code, such as `fr.rs`.
2. Translate it. Phrases with values are functions, so word order and plurals are up to you.
3. Add the `mod` line and one line to `ALL` in `src/ui_labels/mod.rs`.
4. Run `cargo test`. The tests draw every size in every language, and say which reasons do not fit into a narrow lane.
5. Look at `LANG=fr_FR.UTF-8 cargo run -- demo` in a narrow and a wide window.

Look words up instead of guessing them. The translations follow the GitHub documentation in each language, the time units and plural rules of Unicode CLDR, and the localization style guides of Microsoft, and leave them only where developers clearly say something else.

Korean, Portuguese, Russian, and Simplified Chinese were translated without a native speaker. When a phrase sounds wrong or unnatural, a pull request that changes only that phrase is just as welcome, and so is an issue with a better wording.

A translation of the README or the user guide is welcome, but not needed.
