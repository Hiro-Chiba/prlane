# Releasing

prlane releases use a Git tag, crates.io Trusted Publishing, and a matching GitHub Release. Each GitHub Release includes prebuilt binaries for macOS on Apple Silicon and Intel, Linux on x86-64, and Windows on x86-64, plus SHA256 checksums.

## One-time setup

1. Create a GitHub environment named `release` and require maintainer approval.
2. crates.io accepts a trusted publisher only for a crate that already exists, so publish the first version by hand. See [First release](#first-release).
3. In the `prlane` settings on crates.io, add a GitHub trusted publisher with these values.
   - Repository owner `Hiro-Chiba`
   - Repository name `prlane`
   - Workflow filename `release.yml`
   - Environment name `release`

This gives the workflow a short-lived publishing token and avoids storing a crates.io token in GitHub Secrets.

## Protection

These settings on GitHub apply to everyone, the maintainer included.

- `main` changes only through a pull request that is up to date, with every conversation resolved and the checks `check` and `Conventional Commits in English` passed. It cannot be deleted or force-pushed, and its history stays linear, so pull requests are squashed or rebased.
- Tags that start with `v` cannot be moved or deleted. After a mistake, release a new version.
- Only such a tag can use the `release` environment, and only after approval.

The workflows keep to these rules.

- Code of dependencies, such as build scripts, never runs in a job that can publish or write. The package is built and checked in `verify`, and `publish-crate` only uploads it.
- Actions are pinned to a commit, because a tag can be moved. Dependabot updates the commit and the version beside it.
- The token of the checkout is not left on disk for later steps.

## Choosing the version

prlane follows [Semantic Versioning](https://semver.org/). While the version starts with `0.`, Cargo treats the middle number as the breaking one, so a change that breaks existing use bumps `0.Y.0` and everything else bumps the patch.

- **Patch** (`x.y.Z`) fixes bugs and updates dependencies.
- **Minor** (`x.Y.0`) adds features or raises the minimum supported Rust version.
- **Major** (`X.0.0`) removes or changes flags, keys, settings, or fields of `status --json` that worked before.

Dependabot proposes crate, GitHub Actions, and toolchain updates each month, at least seven days after their release. Security updates for crates are not delayed.

## Before every release

- `assets/demo.gif` and `assets/narrow.gif` exist. Both READMEs show them, and the workflow stops without them.
- The checks in [Testing](testing.md) pass, including the terminal suite.
- `prlane doctor` on a real account shows costs close to the table in [Architecture](architecture.md#fetching).
- `cargo package --list` shows nothing unexpected.

Update the version in `Cargo.toml` and `Cargo.lock`, then give `CHANGELOG.md` a section with the version and date. It becomes the release notes. Begin with a short paragraph that says what the release brings and what to mind when upgrading, then use `Security`, `Added`, `Changed`, `Fixed`, and `Removed`, and update the links at the end. Merge that into `main` through a pull request, wait for CI, and push an annotated tag on the merged commit.

```bash
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin vX.Y.Z
```

Wait for the checks and all four builds, then approve the `release` environment. The workflow verifies the tag, publishes the crate, and creates the GitHub Release.

## First release

While the repository is private, CI runs on Linux only to save minutes. Run it by hand on every system with `gh workflow run ci.yml`.

1. Record the images again with `assets/record.py` if the screen changed, set the date in `CHANGELOG.md`, and wait for CI on `main`.
2. Publish by hand: `cargo login`, then `cargo publish --locked`. A published version can never be replaced.
3. Make the repository public. The images and links in the READMEs work from then on.
4. Add the trusted publisher and the `release` environment as described above.
5. Push the tag `v0.1.0`. The workflow notices that this version is already on crates.io, skips publishing, and creates the GitHub Release with the binaries.
