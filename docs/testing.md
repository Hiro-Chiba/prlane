# Testing

Run these commands from the repository root.

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/terminal_e2e.py --binary target/debug/prlane
```

No test talks to GitHub or touches personal settings.

- **Rules.** `src/classify.rs` tries all 245,760 combinations of facts and checks what must always hold: every open or merged pull request has exactly one lane, "Ready to merge" is never said too early, and in review there is always someone or something to wait for.
- **Fetching.** `src/engine.rs` runs against a simulated GitHub and covers paging, failures, rate limits, expired logins, and the points used in an hour.
- **Conflicts.** `src/conflicts.rs` makes real repositories and compares its answers with `git merge`, also in repositories with random changes. `PRLANE_RANDOM_REPOS=60 cargo test it_agrees` tries more of them. Files, index, branches, and objects are compared before and after.
- **Screen.** Drawing is checked at many sizes, in every language, with and without ASCII.
- **Terminal.** `tests/terminal_e2e.py` runs the real binary in a PTY against `tests/fake_github.py`. It covers live updates, a follow-up from the approval to the merge of its pull request, two windows sharing one fetcher, a killed fetcher, a broken connection, exclusions, the way of an agent from the list to the code, settings and notes that reach an open window, conflicts between branches in a clone that stays as it is, `status`, `watch`, hostile titles, missing logins, clicks, windows that change their size, a rainbow that rests in the background, and the restored terminal. It uses only the Python standard library and needs Unix.

## Queries

The queries are checked against the schema that GitHub publishes, which also shows deprecated fields and the calculated cost.

```bash
npm install --no-save graphql@16 @octokit/graphql-schema@16
mkdir -p target/samples
cargo run --example queries | node tools/check-queries.mjs target/samples
PRLANE_SAMPLES=target/samples cargo test --test real_shape -- --ignored
```

The last command reads answers generated from the schema, to catch fields of another type.

The real cost can only be measured with a real account. `prlane doctor` prints it, except for `conflicts --others`, which prints its own as `points` with `--json`.

## Measurements

```bash
cargo build --release --locked
python3 tests/measure.py --binary target/release/prlane
```

Measured on December 26, 2026, on x86-64 Linux with 4 cores, against the fake GitHub over plain HTTP:

| Open pull requests | Memory | Processor | Points an hour |
| --- | --- | --- | --- |
| 10 | 6.0 MB | 0.03% | 714 |
| 60 | 6.1 MB | 0.03% | 715 |
| 60, with the rainbow from 500 merges | 6.2 MB | 0.46% | 713 |
| 90, each with 20 open comments of 2,900 characters | 8.6 MB | 0.13% | 1,192 |

At rest, the board wrote about 250 bytes to the terminal in 30 seconds, and 58 KB with the rainbow. The demo, with a card sliding every few seconds and all colors, used 0.8% of a core. `status --json` with 60 open pull requests took 2.8 ms and printed 12 KB.

The points come from 40 seconds and leave out the ten-minute second look. The simulated hour in `src/engine.rs`, which includes it, gives 984 points for 60 open pull requests and 1,340 when 10 of them have open comments.

The numbers above are from when the rainbow took ten frames a second and a sliding card 60. It is now 30 and 120. In the demo on an Apple silicon Mac, over 14 seconds with a card sliding every few seconds, this changed the processor from 0.9% to 1.6% of a core, and from 1.4% to 3.0% with the rainbow. A board at rest without the rainbow still draws nothing.

These are local observations, not guarantees. Memory on macOS and Windows has not been measured.
