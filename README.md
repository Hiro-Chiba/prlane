# prlane

**Your pull requests, each in its lane.**

A terminal kanban board that watches your GitHub pull requests and slides them from lane to lane.

> Not released yet.

## Install from source

```bash
cargo install --locked --path .
```

Requires Rust 1.93+ and the [GitHub CLI](https://cli.github.com), logged in with `gh auth login`.

## Usage

```bash
prlane                 # Open the board
prlane demo            # Try it with made-up data
prlane doctor          # Check the login and what the queries cost
prlane status --json   # Read the saved board, without asking GitHub
```

[MIT license](LICENSE).
