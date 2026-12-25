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
- **Screen.** Drawing is checked at many sizes, in every language, with and without ASCII.
- **Terminal.** `tests/terminal_e2e.py` runs the real binary in a PTY against `tests/fake_github.py`. It covers live updates, two windows sharing one fetcher, a killed fetcher, a broken connection, exclusions, `status`, `watch`, hostile titles, missing logins, and the restored terminal. It uses only the Python standard library and needs Unix.

## Queries

The queries are checked against the schema that GitHub publishes, which also shows deprecated fields and the calculated cost.

```bash
npm install --no-save graphql@16 @octokit/graphql-schema@16
mkdir -p target/samples
cargo run --example queries | node tools/check-queries.mjs target/samples
PRLANE_SAMPLES=target/samples cargo test --test real_shape -- --ignored
```

The last command reads answers generated from the schema, to catch fields of another type.

The real cost can only be measured with a real account. `prlane doctor` prints it.

## Measurements

```bash
cargo build --release --locked
python3 tests/measure.py --binary target/release/prlane
```

Measured on December 26, 2026, on x86-64 Linux with 4 cores, against the fake GitHub over plain HTTP:

| Open pull requests | Memory | Processor | Points an hour |
| --- | --- | --- | --- |
| 10 | 6.1 MB | 0.02% | 716 |
| 60 | 6.2 MB | 0.02% | 716 |
| 90, each with 20 open comments of 2,900 characters | 8.7 MB | 0.07% | 1,074 |

At rest, the board wrote about 330 bytes to the terminal in 40 seconds. With a card sliding every few seconds, it used 0.6% of a core. `status --json` with 60 open pull requests took 2.5 ms and printed 12 KB.

The points come from 40 seconds and leave out the ten-minute second look. The simulated hour in `src/engine.rs`, which includes it, gives 984 points for 60 open pull requests and 1,340 when 10 of them have open comments.

These are local observations, not guarantees. Memory on macOS and Windows has not been measured.
