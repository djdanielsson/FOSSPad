# FOSSPad — Agent Context

## What Is This?

FOSSPad is a cross-platform desktop note-taking application — an open-source alternative to Microsoft OneNote. It stores notes as plain Markdown files organized in a filesystem hierarchy (Notebooks → Sections → Pages). The UI and backend are a single Rust crate built on the [Rune](https://github.com/anomalyco/rune) framework; there is no webview, JavaScript, or Tauri layer.

### `.agents/skills/` — Agent Skills (MANDATORY)

**At the start of every session, read `.agents/skills/README.md`.** It is the index of all available skills and describes when each one applies. Before performing any action that matches a skill, open and read that skill's `SKILL.md` — do not rely on memory or prior context. Skipping this step will produce work that violates project standards.

## Tech Stack

- **UI:** Rust, [Rune](https://github.com/anomalyco/rune) pinned to `9f9132181eb085734aa2e324b18415daea76f058` (features in root `Cargo.toml`), plus `rune-kit` (`code-editor`, `markdown`, `syntax`, `mermaid`)
- **Backend:** Rust modules in `src/`, serde for serialization, aes-gcm for credential encryption, the `git` CLI for Git operations
- **Build:** Cargo (single crate at the repository root)
- **CI/CD:** GitHub Actions — builds for macOS ARM, Linux x64/arm64, Windows x64; releases upload raw binary archives

## Repository Layout

```text
Cargo.toml                    Sole crate manifest; pins Rune rev and feature set
Cargo.lock                    Locked dependency graph
src/
  main.rs                     Binary entry point (calls fosspad_lib::app::run)
  lib.rs                      Library root and public re-exports
  app/
    mod.rs                    Rune state, actions, dialogs, menus, app spec, entry point
    view.rs                   Rune element tree for the whole UI
    model.rs                  View-model helpers (wiki-links, quick switcher, page lookup)
    theme.rs                  Theme presets, color math, ResolvedTheme
  workspace.rs                Workspace/notebook/section/page filesystem operations
  frontmatter.rs              YAML front-matter parsing/serialization and tags
  search.rs                   Full-text search, tag search, backlinks, page tags
  git.rs                      Git CLI wrappers, status, auth environment injection
  credentials.rs              AES-256-GCM encrypted Git credential storage
  settings.rs                 Persisted theme/git/editor settings
  recent.rs                   Recent workspace list
tests/
  app_ui.rs                   Headless Rune integration tests

docs/                         Documentation (architecture, quickstart, installation, dev)
.github/workflows/            CI (build.yml) and CD (release.yml)
```

## Architecture Highlights

- **One crate, two layers.** `src/workspace.rs`, `search.rs`, `git.rs`, `credentials.rs`,
  `settings.rs`, `frontmatter.rs`, and `recent.rs` are pure filesystem/git logic with no UI
  dependency. `src/app/` owns all UI state and Rune elements.
- **State is centralized in `State`** (`src/app/mod.rs`). Actions mutate `State` and call `tx.instant()`
  or `tx.invalidate()`; the pure `view(&State, &mut Cx<State>) -> El` function rebuilds the element
  tree from state.
- **The editor is Rune's `CodeEditor`** in Edit and Source modes, with YAML front-matter split off
  and re-attached on save. Preview renders Markdown via `rune-kit`'s `Markdown` component with
  wiki-links transformed and front-matter stripped.
- **Theming** resolves persisted `ThemeSettings` (presets `light`/`dark`/`solarized`/`nord` or custom
  colors plus `system`/`light`/`dark` mode) into a `ResolvedTheme` in `src/app/theme.rs` and applies
  Rune styling in `src/app/view.rs`.
- **Git integration** shells out to the `git` CLI from Rust. Credentials are AES-256-GCM encrypted
  with a key derived from the user's environment.
- **No database** — the workspace IS the filesystem. Notebooks are folders, sections are subfolders, pages are `.md` files.
- **Native menus** are defined in `native_menu_items()` (`src/app/mod.rs`) with accelerators such
  as `mod+o`, `mod+n`, `mod+s`, `mod+p`, `mod+f`, `mod+shift+f`, `mod+,`, and `mod+q`.

## Deliberate Gaps vs. the Old Tauri/React UI

- MDXEditor/Lexical WYSIWYG editing is replaced by Rune `CodeEditor` edit/source modes and a
  `rune-kit` Markdown preview.
- The local YouTube embed proxy server is not ported; YouTube URLs remain plain links.
- Right-click context menus are replaced by explicit sidebar/editor buttons.
- CSS custom-property theming is replaced by Rust `ResolvedTheme`/Rune styling.

## Workspace Data Format

```text
workspace-root/
  .notedesk/settings.json          App settings (theme, editor + git config)
  .notedesk/credentials.json       Encrypted git credentials
  <notebook-slug>/
    .notebook.json                  { "name": "Display Name", "color": "#hex" }
    <Section-Name>/
      Page-Name.md                  Standard Markdown, optional YAML front-matter for tags
```

## Common Development Tasks

```bash
cargo run                              # Build and launch the app
cargo build                            # Debug build
cargo build --release                  # Release build
cargo fmt --all -- --check             # Formatting check
cargo check --locked                   # Type-check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked                    # Unit + headless Rune integration tests
```

Linux runtime libraries for keyboard/window support: `libxkbcommon0`, `libwayland-client0`
(optionally `libxkbcommon-x11-0`, `mesa-vulkan-drivers` for X11/software Vulkan).

Headless verification without a display server (debug build includes headless CLI flags):

```bash
cargo run -- --snap out.png --settle       # Render a frame to PNG
cargo run -- --tree tree.json --settle     # Dump element/layout/a11y tree
```

## Things to Know

- Auto-save is debounced (1.5s by default) and configurable in Editor settings.
- Notebook folder names are slugified versions of display names.
- Front-matter parsing handles BOM, `\r\n`, and preserves the document body.
- Release binaries are unsigned; users may need to allow them manually on macOS.
- Version bumping in the release workflow updates the root `Cargo.toml` and `Cargo.lock` only.
- Pre-commit hooks enforce trailing whitespace, EOF newlines, no large files, and gitleaks.
