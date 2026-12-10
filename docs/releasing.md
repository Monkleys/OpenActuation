# Releasing

openactuation follows [Semantic Versioning](https://semver.org). Versions are worked out from
commit messages, and releases are built by GitHub Actions from a version tag. Nobody edits
version numbers or uploads binaries by hand.

## Versioning

Pull requests are squash-merged, and the PR title becomes the commit message on `main`. Titles
must be [Conventional Commits](https://www.conventionalcommits.org) (the *PR title* check
enforces it):

| Title | Version bump | Changelog section |
| --- | --- | --- |
| `feat: per-key release gap` | minor | Added |
| `fix(macos): key repeat stops after unlock` | patch | Fixed |
| `perf: …` | patch | Performance |
| `deps: bump wry to 0.58` | patch | Dependencies |
| `docs: …` | patch | Documentation |
| `refactor:`, `test:`, `ci:`, `build:`, `chore:`, `style:` | patch | not listed |
| `feat!: …` or a `BREAKING CHANGE:` footer | major (minor while below 1.0) | as its type |

What counts as breaking for an app: a settings file that older versions can't read, a removed or
renamed command or flag, or a supported keyboard dropped. The optional scope names the area:
`windows`, `macos`, `linux`, `devices`, `gui`, `core`.

All three crates share one version and one tag, `vX.Y.Z`, and one `CHANGELOG.md`.

## How a release happens

1. Merge pull requests into `main` as usual.
2. The *Release PR* workflow ([release-plz](https://release-plz.dev), configured in
   `release-plz.toml`) keeps one pull request open, titled `chore: release vX.Y.Z`. It bumps the
   version in `Cargo.toml` and `Cargo.lock` and adds the changelog entries for every commit since
   the last tag. It updates itself as more pull requests are merged. Edit its changelog text
   freely before merging.
3. When you want to ship, merge the release PR. The workflow tags the merge commit `vX.Y.Z` and
   starts the release pipeline below.

To release by hand instead (for example a pre-release such as `v0.3.0-rc.1`, which is published
as a pre-release): set the version in `Cargo.toml`, add a `## [X.Y.Z] - date` section to
`CHANGELOG.md`, merge that, then tag the merge commit and push the tag:

```sh
git switch main && git pull
git tag -a v0.3.0-rc.1 -m "openactuation 0.3.0-rc.1"
git push origin v0.3.0-rc.1
```

Tags pushed with the default GitHub token don't start other workflows, so the Release PR workflow
starts CI on its pull request and the release pipeline on its tag with `workflow_dispatch`.

## What the pipeline does

`.github/workflows/release.yml`, on a `v*` tag:

1. **Verify**: the tag matches the `Cargo.toml` version and `CHANGELOG.md` has a section for it.
2. **CI**: the full CI workflow runs again on the tagged commit.
3. **Draft**: a draft release is created, with the changelog section as its notes.
4. **Build**: Windows (x86_64), macOS (universal) and Linux (x86_64, built on Ubuntu 22.04 for
   older glibc) archives are built with `--locked`, from scratch, with SHA-256 checksums. The
   Linux job also builds a .deb with `cargo deb`, which installs the udev rules from
   `packaging/linux`. Once the repository is public, each file also gets a signed build
   provenance attestation (in the upload step):

   ```sh
   gh attestation verify openactuation-v0.2.0-x86_64-pc-windows-msvc.zip --repo Monkleys/openactuation
   ```

   The build jobs have read-only permissions: dependency build scripts run there, so they get no
   token and can't change the release.
5. **Upload**: a separate job, which builds nothing, checks the checksums, attests the files and
   uploads them to the draft.
6. **Publish**: the draft becomes the public release, only after every build succeeded.

If a step fails, the release stays a draft. Fix the cause on `main`, delete the draft and the
tag (before the repository is public; afterwards tags are protected, so release the next patch
version instead), and tag again.

## Checks on every pull request

`.github/workflows/ci.yml`, summarised by the single required check `CI ok`:

| Job | What it checks |
| --- | --- |
| Format | `cargo fmt --check` |
| Lint and test | clippy and tests on Windows, macOS and Linux, plus `cargo doc`, all with warnings as errors |
| Minimum Rust version | the workspace builds with the `rust-version` in `Cargo.toml` |
| Dependencies | `cargo deny`: licenses, security advisories, crate sources (`deny.toml`) |
| Workflows | `actionlint` on the GitHub Actions files |

Run the same locally before pushing:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check   # cargo install cargo-deny
```

Actions are pinned to commit SHAs; Dependabot keeps them and the crates up to date.

## Not set up yet

- **Code signing.** Windows SmartScreen and macOS Gatekeeper warn about unsigned binaries.
  Signing needs a Windows code-signing certificate and an Apple Developer ID; once they exist,
  add a signing step before the upload in `release.yml` and store the credentials as repository
  secrets.
