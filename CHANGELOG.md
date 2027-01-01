# Changelog

Notable changes to prlane are recorded here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `f` lists what reviewers left for another pull request, with the oldest first, and whether it is open, has a pull request, or is done. It follows by itself when the description of your pull request links to the comment.
- `prlane followups` prints the same for scripts and coding agents, from the saved board. `followups done ID` and `followups reopen ID` settle single ones, as `d` does in the list and in the details.
- In `status --json`, the comments in `followup_comments` have an `id` and a `state`.
- Follow-ups also have what you promise yourself, such as "I'll do that in a separate PR", or a question about it that got a plain yes. The list says "you" there, and the JSON `mine`.
- Follow-ups and your own promises are also found in Korean, Simplified Chinese, Portuguese, Spanish, French, German, and Russian. No native speaker has checked the phrases yet, so corrections are welcome.
- `prlane conflicts`, and `b` on the board, find branches of yours that will conflict with each other or with their base, before you push them. The local git tries the merges. Your files, index, and branches stay as they are, and GitHub is not asked. `--json` is for coding agents, `HEAD` limits it to the current branch, and `--others` adds the open pull requests of other people for 1 point per 100. It needs git 2.39 or newer.

### Changed

- Many more ways to say "in another pull request" are known, in English and Japanese. A list under such a line counts as one follow-up each, and quotes, code, and phrases such as "no need for a separate PR" no longer count. Phrases of your own in `followup_phrases` stay as they are.
- `followup_phrases` is only saved when you changed it, so a list that you never touched follows each new version.
- A thread that was resolved before the merge still counts as a follow-up.
- A follow-up that is not done no longer disappears 14 days after the merge. Its card leaves the lane then, and the list keeps it. It also comes back with a repository that was excluded, or with an account that was changed for a while.
- Pull requests that were merged on an earlier day are looked at once an hour instead of every ten minutes, and after 14 days once a day.

### Fixed

- Follow-ups in an approval that came shortly before a merge are no longer lost when prlane was closed at that time, or when the pull request had more than 30 threads.

## [0.1.5] - 2026-12-27

prlane 0.1.5 speaks four more languages. Settings and saved files stay as they are. If your terminal is set to one of these languages, the board changes to it after the upgrade, and `prlane config --lang en` brings English back. No native speaker has read the new words yet, so corrections are welcome.

### Added

- Korean, Portuguese, Russian, and Simplified Chinese. The board follows the language of the terminal, or `prlane config --lang` with `ko`, `pt`, `ru`, or `zh-cn`. Spellings such as `zh_CN` and `pt-BR` work too.

### Fixed

- Words with accents, and words in Cyrillic or Korean letters, are no longer broken in the middle when a title or comment wraps.
- `prlane demo` keeps the order of the merged cards in the first hours after midnight.

## [0.1.4] - 2026-12-26

prlane 0.1.4 makes the two big numbers easier to tell apart and lets them roll evenly. Settings and saved files stay as they are. The colors of the monthly count have changed, so a number you know may have another color now.

### Added

- `prlane demo` has a personal repository, so that `a` shows what it does there too.

### Changed

- The number of open pull requests is green, as on GitHub, and says how many of them are drafts. The merges of this month begin in blue, and turn purple at 30 and pink at 100, so that the two numbers never have the same color.
- The big number rolls at an even, quicker beat, 0.36 seconds for each digit instead of 1.4. It has only six steps, and spread over a longer time they were seen one by one.

## [0.1.3] - 2026-12-26

prlane 0.1.3 shortens the way from reading a comment to working on it, and cards move in a calmer way. Settings and saved files stay as they are. In the details, `h`, `l`, and the left and right arrows now go to other cards. They did nothing there before.

### Added

- In the details, `n` and `N` mark the comment or failed check they go to, and `o` opens that one on GitHub. Without a mark `o` opens the pull request, as before.
- Up to three lines of the code stand above each comment that waits for you.
- `h` and `l` go to the other cards of the lane without closing the details.
- The number of open pull requests stands beside the merges of this month.

### Changed

- Cards slide in an even rhythm, and the time depends on how far they go, from 0.24 to 0.9 seconds instead of always 0.9. A card that changes lanes goes straight across first and then to its row, instead of down a staircase. Making room for one card used to stop for up to 0.19 seconds before the last step.
- While cards move or the big number rolls, prlane draws only when something on the screen changes. In the demo it takes about half of the processor time, 1.0% of a core of an Apple M4 instead of 1.8%.

### Fixed

- `prlane doctor` works again. In 0.1.2 GitHub rejected its first query.

## [0.1.2] - 2026-12-26

prlane 0.1.2 can limit the board to your organizations, shows whole conversations in the details, lets coding agents work on review comments from the local copy, and moves more smoothly. It also closes several low severity issues from a security review. The first start fetches the board once more, because the saved files have a new format. Close every window of 0.1.0 before you start it. Version 0.1.1 was tagged but never published.

### Security

- Names of repositories and accounts, commit ids, and error messages are cleaned before they are saved or printed. A hostile GitHub Enterprise server, a copied config file, or the name of a branch could send control characters to the terminal, for example to change its title. GitHub does not allow such names for repositories and accounts.
- A GitHub Enterprise server can no longer keep prlane loading pages without an end, or make it wait for longer than two hours.
- `PRLANE_FAKE_API`, which is for tests, accepts only addresses on this computer. The login was never sent there.
- The release workflow no longer runs code of dependencies with the right to publish.

### Added

- `a`, or a click on "all repositories", limits the board and the monthly count to repositories of organizations you belong to, and brings everything back. `prlane config --organizations-only on` does the same.
- The details show every comment in full, and below them what was answered, resolved, or only said. `n` and `N` go from comment to comment, and `Space`, `b`, `g`, and `G` scroll further.
- `prlane status --json REPO#NUMBER` gives everything needed to work on a pull request, namely the description, every open comment in full with its thread and code, and links to failed checks. `--history` adds what was answered or resolved. The list now has the address of each pull request.
- `prlane skill` prints a skill that teaches coding agents to look here before they ask GitHub.
- `d` marks follow-ups as done in the details too, where you read them.
- The details name the lane in words, not only by color.

### Changed

- The details begin with the state and the reviews, and end with the address.
- Excerpts of comments begin and end with a whole sentence where possible, leave out the signature of a coding agent, and no longer break a word at the end of a line.
- Cards slide at up to 120 frames a second instead of 60, the big number rolls at 60 instead of 30, and the rainbow flows at 30 instead of 10. While something moves, this takes more of the processor, in the demo with the rainbow 3.0% of a core of an Apple M4 instead of 1.4%.
- The big number stands still while the details, the help, or the list of repositories is open.
- The footer of the board says that `j` and `k` choose a card.

### Fixed

- `Ctrl+Z` and `fg` bring the board back. It used to end with an error.
- Settings, holds, and finished follow-ups changed in one window show up in the others, and a window no longer overwrites settings that were changed elsewhere.
- A notice that stays, such as one about the network, no longer hides the names of the lanes in small windows.
- After a failed save, such as on a full disk, the board is saved again before it counts as fresh.
- Scrolling stops at the end of the details. Extra key presses used to be counted, and you had to scroll back through them.
- The details no longer show the number of hidden lines as if they were comments.
- The repository name on a card that just moved has enough contrast.
- Cards no longer cover each other while a long list loads or when something else changes during a slide, and the top of each lane is in view when it is done. A new card shows up as soon as its place is free.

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

[Unreleased]: https://github.com/Hiro-Chiba/prlane/compare/v0.1.5...HEAD
[0.1.5]: https://github.com/Hiro-Chiba/prlane/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/Hiro-Chiba/prlane/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/Hiro-Chiba/prlane/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/Hiro-Chiba/prlane/compare/v0.1.0...v0.1.2
[0.1.0]: https://github.com/Hiro-Chiba/prlane/releases/tag/v0.1.0
