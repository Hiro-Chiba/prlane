# Changelog

Notable changes to prlane are recorded here.

## [Unreleased]

### Added

- The details show every comment in full, and below them what was answered, resolved, or only said. `n` and `N` go from comment to comment, and `Space`, `b`, `g`, and `G` scroll further.
- `prlane status --json` with one pull request brings everything needed to work on it: the description, every open comment in full with its thread and code, and links to failed checks. `--history` adds what was answered or resolved. The list has the address of each pull request.
- `prlane skill` prints a skill that teaches coding agents to look here before they ask GitHub.
- `d` settles follow-ups in the details as well, where they can be read.
- The details name the lane, and not only by color.

### Changed

- The details begin with the state and the reviews, and end with the address.
- Excerpts of comments begin and end with a sentence, and words are no longer broken at the end of a line.
- Excerpts leave out the signature of a coding agent.
- The big number stands still while something other than the board is open.
- The footer of the board says that `j` and `k` choose a card.

### Fixed

- `Ctrl+Z` and `fg` bring the board back instead of ending it with an error.
- Settings, holds, and finished follow-ups changed in one window show in the others, and a board no longer overwrites settings changed elsewhere.
- A lasting notice no longer hides the names of the lanes in small windows.
- After a failed write, such as on a full disk, the saved board is written again before it counts as fresh.
- Scrolling past the end of the details no longer has to be taken back.
- The details no longer count hidden lines as if they were comments.
- The repository of a card that just moved is easier to read.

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
