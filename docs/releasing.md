# Releasing

Releases are built by GitHub Actions from a version tag. Nobody uploads binaries by hand.

## Steps

1. On a branch, set the version in the root `Cargo.toml` (`[workspace.package]` and the two
   `[workspace.dependencies]` entries for the openactuation crates), then run `cargo check` so
   `Cargo.lock` follows.
2. In `CHANGELOG.md`, rename `## Unreleased` to `## 0.2.0 - 2026-12-31` (the new version and
   today's date) and start a new empty `## Unreleased` above it.
3. Open a pull request, let CI pass, merge it.
4. Tag the merge commit and push the tag:

   ```sh
   git switch main && git pull
   git tag -a v0.2.0 -m "openactuation 0.2.0"
   git push origin v0.2.0
   ```

A version with a suffix, such as `v0.2.0-rc.1`, is published as a pre-release.

## What the pipeline does

`.github/workflows/release.yml`, on a `v*` tag:

1. **Verify**: the tag matches the `Cargo.toml` version and `CHANGELOG.md` has a section for it.
2. **CI**: the full CI workflow runs again on the tagged commit.
3. **Draft**: a draft release is created, with the changelog section as its notes.
4. **Build**: Windows (x86_64), macOS (universal) and Linux (x86_64, built on Ubuntu 22.04 for
   older glibc) archives are built with `--locked`, from scratch, and uploaded with SHA-256
   checksums. The Linux job also builds a .deb with `cargo deb`, which installs the udev rules
   from `packaging/linux`. Once the repository is public, each archive also gets a signed build
   provenance attestation:

   ```sh
   gh attestation verify openactuation-v0.2.0-x86_64-pc-windows-msvc.zip --repo Monkleys/openactuation
   ```

5. **Publish**: the draft becomes the public release, only after every build succeeded.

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
