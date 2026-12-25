# prlane

## Overview

prlane is a terminal kanban board for your own GitHub pull requests, written in Rust. It provides a full-screen board, a headless updater, and a `status` command for scripts and coding agents.

## Docs

- [Architecture](docs/architecture.md)
- [Releasing](docs/releasing.md)
- [Testing](docs/testing.md)
- [User guide](docs/usage.md) and its [Japanese version](docs/usage_ja.md)

## Rules

- Keep the application small and avoid speculative features or abstractions.
- Only read from GitHub. Never add a query that changes anything.
- Never store, log, or print the token.
- Put every word shown to people in `src/ui_labels`. A test fails when one is elsewhere.
- Put every color in the palette at the top of `src/ui/theme.rs`, and name a number or string that is used twice or needs a reason.
- Clean text that others wrote before it reaches the screen or a file.
- Preserve the CLI and the fields of `status --json` whenever possible.
- Add dependencies only when the standard library and current crates are insufficient.
- Use made-up repositories, names, and pull requests in tests, samples, and docs.
- Run formatting, linting, and tests before completing a change.
- Keep both READMEs brief. Put detailed explanations in the user guides under `docs/`.
