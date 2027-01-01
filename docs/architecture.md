# Architecture

prlane is a single binary. Data flows one way, and each part can be tested without the next.

| Part | Files | Role |
| --- | --- | --- |
| Rules | `classify.rs` | Puts a pull request into one lane. Pure, no input or output |
| Follow-ups | `later.rs`, `promise.rs`, `tongues.rs`, `followups.rs` | Finds them in a text and says which are done, and the command that prints them |
| Reading | `query.rs`, `digest.rs` | Queries, and the reduction of answers to facts |
| State | `store.rs`, `model.rs` | Merges answers into the board and notices changes |
| Fetching | `engine.rs`, `pace.rs`, `client.rs` | Picks the next query and how long to wait |
| Sharing | `runner.rs`, `files.rs` | One fetcher per machine, files for everyone else |
| Conflicts | `conflicts.rs`, `conflict_report.rs` | Tries merges with the local git, apart from everything above |
| Showing | `view.rs`, `ui/`, `status.rs`, `ui_labels/` | Order, screen, JSON, words |

`Scope` in `config.rs` decides what is asked of GitHub, and `view.rs` decides what is shown. Review requests or other people would widen the first, filters would narrow the second.

## The rules

The first line that applies decides. Everything else that applies is shown next to it.

| Situation | Lane |
| --- | --- |
| Merged | Merged today |
| Closed | Off the board |
| Draft | Needs action, at the bottom |
| Conflict | Needs action |
| CI failed, required or not | Needs action |
| Changes requested by someone who has not been asked again | Needs action |
| Not approved, and a comment waits for my answer | Needs action |
| In the merge queue | In review |
| Approved, CI running | In review |
| Approved, based on another open pull request of mine | In review |
| Approved, mergeability unknown | In review |
| Approved, behind its base where that is not allowed | Needs action |
| Approved, blocked by a rule | Needs action |
| Approved, nothing in the way | Ready to merge |
| Someone is asked to review | In review |
| Nobody is asked, or not again after a review | Needs action |

"Approved" is GitHub's own decision. Where a repository requires no review, one approval and no open request for changes counts, and in a repository that belongs to me nothing is needed.

Some choices behind this:

- **Asking again hands the ball back.** GitHub keeps saying "changes requested" after a new request. prlane follows the request instead.
- **The last speaker decides a thread.** GitHub does not tell whether a comment was dealt with. Who wrote last is the closest certain fact. A push alone does not settle a thread, since nothing says which comment it answers.
- **An approval outranks leftover comments,** unless GitHub blocks the merge because of them.
- **A short "unknown" does not move a card.** Every merge makes GitHub work out mergeability again. For the same commit, the last answer stays until the new one arrives, and `status` says that it is being checked.
- **New commits after an approval** keep the card where GitHub's decision puts it, with a note.
- **Unknown values** from GitHub count as unfinished or not approved, never as ready.
- **Follow-ups** are found by searching for phrases, because GitHub has no such concept. The wording is shown so that a person can judge. One shown too often costs a key, one that is missed is forgotten, so in doubt it is listed and stays open. My own comments also explain the change, so there only a sentence that says what I will do counts, or a question that got a plain yes. Only a link to the comment itself, or my own answer in its thread, connects it to another pull request. What is not done keeps its merged pull request on the board, up to 200 of them. No list of GitHub would bring one back, so when its repository is excluded or the account changes, it is put aside in `board.json` and not shown, and one that GitHub hides stays as it was read last.

## Fetching

GitHub allows [5,000 points an hour for each user](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api), shared by every tool. A query costs the number of nested lists it opens divided by 100, and at least one point.

| Query | When | Calculated cost |
| --- | --- | --- |
| Watch | Every 5 seconds, all open pull requests, 100 at a time | 1 |
| List | Every 30 seconds: open ones, today's merges, the monthly count, and the same count for organizations once they are known | 1, plus 1 for each further page of 50 |
| Organizations | Once an hour, only while the board is limited to them | 1 |
| Details | When something changed, 10 at a time | 4 |
| Checks | When CI fails, 20 at a time | 1 |

The watch asks for no nested list, so watching everything costs the same as watching one. A fingerprint of the answer tells which pull requests need their details again. Some changes leave no mark there, such as a resolved thread. Those with open comments are therefore read again every 30 seconds, those merged on an earlier day every hour, those merged more than 14 days ago once a day, and the rest every ten minutes, at most ten with each list.

The board holds the pull requests of all repositories that are not excluded, whether or not it is limited to organizations. The screen and `status` leave out the rest, so after the first time, switching asks for nothing and brings everything back at once.

A list takes the place of a watch, so there are 720 checks an hour.

The details also bring the full texts of the conversation. They come from lists that were opened anyway, so they cost no points, only a larger answer. Read are the last 30 threads (100 when there are more) with their last 20 comments, the last 50 reviews, and the last 30 comments below. What is older is counted, and the details and `status` say so.

- Queries go out one at a time, as GitHub asks. The pause is at least three times as long as the last answers took.
- When the points left would not last until the reset, all intervals stretch by the same factor. A tenth of the limit is left to other tools.
- `retry-after` and the reset time are obeyed, and a manual refresh does not skip them. Other failures wait 5, 10, 20, 40, then 60 seconds.
- When GitHub gives up on a large query, the next one asks for half as much. A single pull request that cannot be read is set aside for five minutes and marked, and the others go on.
- After a refused login, `gh auth token` is asked once more, so logging in again is enough.

REST with conditional requests would not use the main limit, but needs several requests for each pull request, and mergeability and review threads are not covered by one of them.

## Sharing

The fetcher holds a file lock. The system releases it when the process ends in any way, and the next `prlane` takes over within half a second. Others read the files.

- `board.json` is replaced only when the board changed.
- `talks/` has one file for each pull request on the board, with its description and the whole conversation. It is about ten times as large as the board and seldom needed, so it stays out of memory. It is read when someone opens the details or asks `status` for that pull request, and deleted when the pull request leaves the board.
- `pulse.json` is small and replaced after every check. It says how fresh the board is.
- `local.json` holds what was noted here: holds and finished follow-ups. A follow-up is known by a hash of the address and the words of its comment, so one that was reworded is open again.

Every window also watches `local.json` and the settings, so a change in one shows in the others. A window saves the one setting that was changed, never its whole copy.

Files are written next to the target and renamed, so nobody reads half a file, and only their owner can read them. The conversations are written before the board, and the board before the pulse. Readers go the other way, so nothing is older than claimed.

## Conflicts between branches

`conflicts.rs` starts the git of the machine, because no library knows all of its rules, and a report that differs from the real merge is worse than none. `git merge-tree --write-tree` merges without a work tree.

- **Nothing changes.** Trees and files of a merge are written to a folder of prlane's own (`GIT_OBJECT_DIRECTORY`), with the real objects next to it. Those are only read, though git may renew the time of one that it would have written again. Filters and merge programs from the settings are not started, and no protocol is allowed, so a clone that lacks files does not fetch them.
- **Each branch is first merged into its base,** and then the other one into that, in both orders. That is what happens to two pull requests, and one order alone can miss a conflict when the base took over a change of a branch.
- **A conflict with the base is told once.** It would come back in every pair with that branch. Whether the two also conflict with each other shows when the changes of both are put on the same start, without what the base got since.
- **Few merges are tried.** Two branches cannot conflict when their commits touch no common path, no folder that is a file on the other side, and no folder that was moved. Every commit counts, because a change that was taken back can conflict too. Only the rest go to git, all in one process.
- **A squashed branch counts as merged,** though no commit says so. When a branch conflicts with its base, prlane looks at up to 20 commits of the base that changed the same files since the branch began, and whether merging the branch there gives just what the base had. That needs no answer from GitHub.
- **A pull request is what GitHub has of it.** Where the local branch is behind, the commit of the pull request is taken. Where it is ahead or was rebased, the local one is, because it is what gets pushed next.
- **What is left out is named,** so that "no conflicts" is never said about something nobody looked at. The same goes for a repository that GitHub does not show, which is an error.
- **The rules of the base** for merging certain files (`.gitattributes`) apply. Before git 2.43 they are copied to an empty folder that stands for the work tree, because git reads them only from there.

`--others` is the only part that asks GitHub, and only when it is given: one query of 1 point for 100 pull requests, for at most three remotes on the host in use.

## Screen

The loop sleeps until a key, news, or the next thing that changes by itself, such as an age. It draws frames only while something is moving.

`ui/motion.rs` remembers where each card is drawn. When the data changes, a card sets off from there on the curve `cubic-bezier(.4, 0, .4, 1)`. If the target changes on the way, it turns without a jump. Positions are whole cells, so making room for one card is only four steps, and what looks smooth is an even rhythm. The time therefore grows with the way, from 0.24 to 0.6 seconds. A slant would look like a staircase, because a row is as high as two columns. A card that also changes its row therefore goes straight across first, which tells the news at once, and then to its row, where the others have made a gap by then. That takes up to 0.9 seconds. The next frame is drawn when a card reaches another cell, at most every 8 milliseconds. Cards that stay in their lanes move together and take the same time, and one that changes lanes has its own. When one gets a new target, the others on their way start again from where they are, and when one is put in its place, all are, since cards at different points of the curve would run into each other. Scrolling, choosing, resizing, and switching to organizations never animate.

A slide shows that something changed. Details arrive ten at a time, so while the board catches up, slides would only show the order of the answers. Each part is then put in its place at once, and lanes in which nobody chose a card show their top. The board catches up until the first full round since the window opened, whenever its news is late, such as after a sleep, and while more is missing than one answer brings. A card that comes in later has no place to set off from. It appears as soon as no other card is on its way across its place. Only a card on its way to another lane passes over others.

### The big number

`ui/number.rs` holds the count of the month. A digit that changes rolls in steps of half a row, which is the least a terminal can show, so there are only six. Spread over 1.4 seconds on a curve, as they were until 0.1.3, some took 0.2 seconds and looked like dropped frames. Now all digits move at one beat of 0.06 seconds. One digit takes 0.36 seconds, and each one to the left starts two beats later. Room for one more digit is made before it comes, and closed after the old one has gone, as at the turn of a month. News during a roll waits for its end. The first number after the start does not roll.

The steps of the colors are in one table, `LEVELS`. Green is not among them, because it stands for the open pull requests beside the number, as on GitHub. A digit on its way keeps the color of the number it belongs to, and one that stays changes little by little. Where there are only 256 colors the closest one is used, and with `NO_COLOR` the number is plain.

A rainbow never stands still, which breaks the rule that a resting board draws nothing. So it takes at most 30 frames a second, writes only the cells of the number, and rests while the terminal reports that another window is in use (mode 1004). What that costs is in the [measurements](testing.md).

### Details

The details answer "what do I do now?", so the state and the reviews come first and the address, which `o` opens unless a comment or failed check is marked, comes last. The lane is named in the frame, because its color alone does not reach people who see red, yellow, and green alike. Headings are bold and not colored, since each color stands for a lane.

Excerpts begin and end with a sentence where one is near, leave out the signature of a coding agent, and are at most 80 cells wide, so that the eye finds the next line. Nothing moves while they are read.

### Size

`plan` in `ui/draw.rs` fits the lanes to the window. The numbers come from looking at real boards.

| Window | Layout | Why |
| --- | --- | --- |
| 100 columns or more | Four lanes | |
| 79 to 99 columns | Four lanes, or two by two from 36 rows | A lane of 19 cells is the narrowest where every reason and its age fit uncut, which a test checks for all reasons and languages |
| 44 to 78 columns, 30 rows or more | Two by two | Each lane still shows about four cards |
| Smaller | One lane under the names of all four | Two by two would show one or two cards per lane |
| Under 24 by 9 | A short notice | |

The big number needs 22 rows and 44 columns, and is one line otherwise. Cards touch each other when a lane would not fit all of them with a blank line between. A lane that goes on shows part of the next card, a count on the frame, and a brighter, thicker part of the frame where the view is. It never covers more than the frame, so nothing moves when a lane starts to scroll.

Text that does not fit is chosen, not cut. `Line::fitted` tries the full reason, then without side notes, then the short wording. It leaves room for the longest usual age, so that cards of one lane use the same words and keep them as they get older. Reasons start on the left and ages end on the right, with one blank before the frame in every lane. Titles lose a prefix such as `fix(search):` before they lose their end.

With one lane, a card that leaves cannot be followed with the eye. The name of the lane it went to lights up for as long as a moved card does.

### Mouse

The board asks the terminal for clicks and the wheel (modes 1000 and 1006), not for movement. Links that the terminal itself opens (OSC 8) would keep text selection as it is, but Terminal on a Mac does not know them, most others want a modifier key, and the wheel would still be missing. The price is that selecting text needs a key held down, so `mouse` can be turned off.

Only `https://` addresses of a pull request on the host in use are handed to the system.

Colors are 24-bit where the terminal says so and the closest of 256 otherwise.

## Words

All words are in `ui_labels`, one file per language. `Labels` has no optional fields, so a missing phrase does not compile. Phrases with values are functions, which leaves word order to each language. `status --json` uses fixed English names.

## Considered and left out

- **[Rattle](https://github.com/anthropics/rattle)** for the rules, to prove what the exhaustive test checks. It is a research preview, advises against production use, runs only on x86-64 Linux, and has no package registry. `classify.rs` uses only enums and integers, so it could be rewritten there.
- **An MCP server.** Agents can already run `prlane status --json`. Worth adding only if that turns out not to be enough.
- **Notifications.** The board shows changes by moving cards.
- **Changing anything on GitHub.** Reading only keeps mistakes harmless.
