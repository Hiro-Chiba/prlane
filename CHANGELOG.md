# Changelog

Notable changes to prlane are recorded here.

## [Unreleased]

### Fixed

- `Ctrl+Z` and `fg` bring the board back instead of ending it with an error.
- Settings, holds, and finished follow-ups changed in one window show in the others, and a board no longer overwrites settings changed elsewhere.
- A lasting notice no longer hides the names of the lanes in small windows.
- Scrolling past the end of the details no longer has to be undone key by key.
- After a failed write, the saved board is written again before it counts as fresh.

## [0.1.0] - 2026-12-26

First release.

### Added

- A board with four lanes for your own open pull requests and today's merges, with this month's merges as a big number.
- Checks every five seconds, and slows down by itself when the GitHub rate limit runs low.
- Cards slide to their new lane.
- The big number rolls when it changes, and its color tells how many merges there are.
- A click on a title opens the pull request, and the wheel scrolls.
- The layout follows the size of the window.
- `prlane status --json` for scripts and coding agents, without asking GitHub.
- `prlane watch` keeps the data fresh without a screen, and any number of windows share one fetcher.
- Repositories can be excluded, and pull requests put on hold.
- English and Japanese.
