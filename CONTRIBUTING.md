# Contributing

## Bugs

Include your OS, keyboard model, what happened, and the log:
`%LOCALAPPDATA%\openactuation\data\openactuation.log` on Windows,
`~/Library/Application Support/openactuation/openactuation.log` on macOS,
`~/.local/share/openactuation/openactuation.log` on Linux.
Run with `--verbose` for more detail.

## New keyboards

See [docs/adding-a-keyboard.md](docs/adding-a-keyboard.md). If you can't write the driver, open an issue
with the output of `openactuation probe <vid:pid>`.

## Building

On Linux, install the GUI libraries first: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev`.

```sh
cargo build
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

When testing on real hardware, keep a second keyboard or a mouse nearby. Unplugging the keyboard always
returns it to normal typing, and `openactuation stop` does the same without unplugging.

## Standards

**Tests.** Logic and parsers get unit tests next to the code, using captured reports where there are
any. The main loop is tested in `crates/openactuation/tests` against the fakes in `tests/common`
(keyboard, device source, OS layer); add a test there for any change to when the keyboard is taken over
or handed back. A bug fix comes with a test that fails without it. Tests must not depend on timing
beyond waiting for an event.

**Errors.** Library crates return `openactuation_core::Error`, and the main loop acts on the kind
(`NotFound`, `Disconnected`, ...). The app adds context with `anyhow` at its edges. Don't `unwrap`
results from devices, files or the OS; use `app::lock`/`read`/`write` for shared state so one panicking
thread doesn't take down the rest.

**Logging.**

| Level | For |
| --- | --- |
| error | A failure the user will notice |
| warn | A problem that was recovered from |
| info | State changes, once each (keyboard found, active, paused, stopped) |
| debug | Detail for diagnosing (`--verbose`) |
| trace | Key events. This records what is typed, so it's only enabled with `OA_LOG=trace` |

Messages are lowercase and say what happened, including the error.

**Comments.** Explain why, not what. No comments that restate the code.

## Art

The interface images in `crates/openactuation/ui/assets` were rendered in Blender: the keyboard, keycaps,
lamps and switches with cel shading and ink outlines, and the panels, number fields, buttons and dividers
with hand-painted brush strokes and ink spatter. The page doesn't draw its own boxes or lines; it stretches
these images. `art.json` in the same folder describes their layout (frame sizes, label positions, the edges
of the key area, where each image may be stretched). The icon drawing is `assets/icon-line.png`. If a
keyboard needs a keycap size that isn't there, open an issue.

**Commits and pull requests.** PRs are squash-merged, so the PR title becomes the commit on `main` and
must follow [Conventional Commits](https://www.conventionalcommits.org): `type(scope): summary`, for
example `fix(linux): release the keyboard on Ctrl+C`. A check blocks titles that don't match.

| Type | Version bump | Changelog section |
| --- | --- | --- |
| `feat` | minor | Added |
| `fix`, `perf` | patch | Fixed, Performance |
| `deps` | patch | Dependencies |
| `docs` | patch | Documentation |
| `refactor`, `test`, `ci`, `build`, `chore`, `style` | none | not listed |
| `!` after the type, or a `BREAKING CHANGE:` footer | major (minor before 1.0) | |

Scopes are optional: `windows`, `macos`, `linux`, `devices`, `gui`, `core`. Write the summary for users;
it goes into the changelog as written. Don't edit `CHANGELOG.md` or the version by hand.

## Releases

Releases follow [semantic versioning](https://semver.org) and are automated. After changes reach `main`,
a release PR opens with the next version and changelog. Merging it tags the release, and the release
workflow builds and publishes the binaries. Details are in [docs/releasing.md](docs/releasing.md).
