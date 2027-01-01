# Development

This guide covers how to build FOSSPad from source and work on the codebase.

## Prerequisites

| Tool | Version | Install |
| --- | --- | --- |
| **Rust** | 1.99+ (Rune's minimum supported Rust version) | [rustup.rs](https://rustup.rs) |
| **Git** | any recent version | Used by the app's Git integration |
| **System libraries** | (see below) | Platform package manager |

### System Libraries by Platform

Rune loads keyboard and windowing libraries at runtime on Linux (via `dlopen`); install the runtime
packages before launching or running keyboard tests.

**Linux (Ubuntu / Debian):**

```bash
sudo apt-get install libxkbcommon0 libwayland-client0
# Optional for X11 / software Vulkan:
sudo apt-get install libxkbcommon-x11-0 mesa-vulkan-drivers
```

**Linux (Fedora):**

```bash
sudo dnf install libxkbcommon wayland-client
```

**Linux (Arch):**

```bash
sudo pacman -S libxkbcommon wayland
```

**macOS:**

```bash
xcode-select --install
```

**Windows:**

- Visual Studio Build Tools with the "Desktop development with C++" workload (MSVC linker).

## Running in Development

```bash
# Build and launch the app (debug build includes headless CLI flags)
cargo run
```

All UI and backend code is Rust in one crate. Changes require a rebuild; use `cargo run` again to
relaunch. Rune is pinned to a specific git revision in `Cargo.toml` — bump the `rev` in both `rune`
and `rune-kit` together.

## Building for Production

```bash
cargo build --release
```

The binary is written to `target/release/fosspad` (`fosspad.exe` on Windows). Release builds are
raw executables; package them as an archive or install with `cargo install --path .`. The source
icon `app-icon.png` is embedded at compile time via `rune::set_app_icon`.

Rune supports including full headless tooling in release builds with its
[`release-cli` feature](https://github.com/anomalyco/rune/blob/main/crates/rune/README.md); the
default debug build is used for headless verification below.

## Checks and Tests

Run these from the repository root:

```bash
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

`cargo test` runs backend unit tests plus the headless Rune integration tests in
`tests/app_ui.rs`. Those tests use Rune's `App::headless_runtime` and do not open a window or need
a display server.

## Headless Verification

Debug builds accept Rune's headless CLI flags. No X11 or Wayland display is required for `--snap`
or `--tree`:

```bash
cargo run -- --snap /tmp/fosspad.png --settle
cargo run -- --tree /tmp/fosspad-tree.json --settle
cargo run -- --size 1180x760 --snap /tmp/fosspad-light.png --scene light --settle
```

`--snap` renders a PNG frame with the real layout/text pipeline; `--tree` writes elements, layout
and drawn rects, styles, and the accessibility tree as JSON. See
[Rune's README](https://github.com/anomalyco/rune/blob/main/crates/rune/README.md) for headless
input scripts (`--script`) and capture options.

## Project Structure

See [architecture.md](architecture.md) for a full breakdown. The short version:

- `src/app/` — Rune UI: state/actions/menus (`mod.rs`), element tree (`view.rs`), helpers
  (`model.rs`), themes (`theme.rs`)
- `src/workspace.rs`, `frontmatter.rs`, `search.rs`, `git.rs`, `credentials.rs`, `settings.rs`,
  `recent.rs` — backend modules
- `tests/app_ui.rs` — headless UI integration tests
- `docs/` — Documentation

## App Icon

The source icon is `app-icon.png` in the repository root. It is embedded into the binary at
compile time via `rune::set_app_icon(include_bytes!("../../app-icon.png"))` in `src/app/mod.rs`.
There is no icon-generation build step.

## CI/CD

- **`build.yml`** runs on pushes to `main`, pull requests, and manual dispatch. It runs formatting,
  check, clippy, and tests on Ubuntu, then builds release binaries for macOS ARM, Linux x64, Linux
  ARM64, and Windows x64 and uploads artifacts.
- **`release.yml`** runs on `v*` tags. Bumps the version in `Cargo.toml` and `Cargo.lock`, builds
  all platforms, and uploads raw binary archives to the GitHub Release.

See the workflow files in `.github/workflows/` for details.

## Code Style

- Rust follows standard `cargo fmt` formatting; clippy must pass with `-D warnings`.
- UI state changes go through `State` actions; keep `view()` a pure function of state.
- Pre-commit hooks (via `.pre-commit-config.yaml`) check trailing whitespace, EOF newlines, large
  files, Markdown lint, and secret leaks (gitleaks).
