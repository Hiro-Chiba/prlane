# prlane

## Overview

prlane is a terminal kanban board for your own GitHub pull requests, written in Rust. It provides a full-screen board, a headless updater, and a `status` command for scripts and coding agents.

## Docs

- [Architecture](docs/architecture.md)
- [Contributing](CONTRIBUTING.md)
- [Releasing](docs/releasing.md)
- [Security](SECURITY.md)
- [Testing](docs/testing.md)
- [User guide](docs/usage.md) and its [Japanese version](docs/usage_ja.md)

## Language

Write everything in English: code, comments, test names and messages, commits, pull requests, issues, and docs. The exceptions are:

- `README_ja.md` and `docs/usage_ja.md`
- The languages in `src/ui_labels` other than `en.rs`
- Test data and default search phrases where text in another language is what is tested or searched for

When a change touches the README or the user guide, update the Japanese version as well.

## Rules

- Keep the application small and avoid speculative features or abstractions.
- Keep the rules that sort pull requests in `src/classify.rs`, as pure functions without a clock, files, or network. Extend its exhaustive test with every new rule.
- Only read from GitHub. Never add a query that changes anything.
- Never store, log, or print the token.
- Put every word shown to people in `src/ui_labels`. A test fails when one is elsewhere.
- Put every color in the palette at the top of `src/ui/theme.rs`, and name a number or string that is used twice or needs a reason.
- Clean text that others wrote before it reaches the screen or a file.
- Write down only what was checked. Numbers in the docs come from a measurement, with the date and the machine.
- Preserve the CLI and the fields of `status --json` whenever possible.
- Add dependencies only when the standard library and current crates are insufficient.
- Use made-up repositories, names, and pull requests in tests, samples, and docs.
- Run formatting, linting, and tests before completing a change. Look at the screen in a narrow and a wide window when drawing changed.
- Follow [Conventional Commits](https://www.conventionalcommits.org/) as described in the contributing guide.
- Keep both READMEs brief. Put detailed explanations in the user guides under `docs/`.
