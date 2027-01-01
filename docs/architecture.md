# Architecture

FOSSPad is a native Rust desktop application built on the [Rune](https://github.com/anomalyco/rune) UI framework. It is a single Cargo crate: the UI, workspace logic, search, Git integration, settings, and credential storage all live in `src/`, with no webview, JavaScript, or IPC boundary.

## High-Level Diagram

```text
┌──────────────────────────────────────────────────────┐
│                    FOSSPad binary                    │
│  ┌─────────────────────┐   ┌──────────────────────┐  │
│  │   Rune UI (src/app) │   │  Backend (src/*.rs)  │  │
│  │                     │   │                      │  │
│  │  mod.rs             │──►│  workspace.rs        │  │
│  │  ├─ State, actions  │   │  frontmatter.rs      │  │
│  │  ├─ overlays/dialogs│   │  search.rs           │  │
│  │  ├─ native menus    │   │  git.rs              │  │
│  │  └─ App spec/entry  │   │  credentials.rs      │  │
│  │  view.rs            │   │  settings.rs         │  │
│  │  ├─ element tree    │   │  recent.rs           │  │
│  │  model.rs           │   │                      │  │
│  │  theme.rs           │   │                      │  │
│  └─────────────────────┘   └──────────────────────┘  │
└──────────────────────────────┬───────────────────────┘
                               │
                               ▼
                    ┌─────────────────────┐
                    │    Filesystem       │
                    │  (Markdown files,   │
                    │   .notedesk/, git)  │
                    └─────────────────────┘
```

## Directory Layout

```text
FOSSPad/
├── Cargo.toml                  # Sole crate manifest; pins Rune and feature flags
├── Cargo.lock                  # Locked dependency graph
├── src/
│   ├── main.rs                 # Binary entry point — calls fosspad_lib::app::run()
│   ├── lib.rs                  # Library root and public re-exports
│   ├── app/
│   │   ├── mod.rs              # State, actions, dialogs, menus, spec, run()
│   │   ├── view.rs             # Rune element tree for every screen and overlay
│   │   ├── model.rs            # Page lookup, wiki-link trigger, quick-switch fuzzy scoring
│   │   └── theme.rs            # Presets, color math, ResolvedTheme
│   ├── workspace.rs            # Workspace/notebook/section/page CRUD and slugify
│   ├── frontmatter.rs          # YAML front-matter split/join and tag helpers
│   ├── search.rs               # Full-text search, tag search, backlinks, page tags
│   ├── git.rs                  # Git CLI wrappers (status, init, clone, commit/push, pull)
│   ├── credentials.rs          # AES-256-GCM encrypted Git credential storage
│   ├── settings.rs             # Persisted theme/git/editor settings
│   └── recent.rs               # Recent workspace list
├── tests/
│   └── app_ui.rs               # Headless Rune integration tests
├── docs/                       # Project documentation
├── .github/
│   ├── workflows/
│   │   ├── build.yml           # CI: fmt, check, clippy, test, platform builds
│   │   └── release.yml         # CD: build binaries + GitHub Release on tag push
│   └── dependabot.yml
├── claude.md                   # Agent context for AI assistants
└── app-icon.png                # Source app icon
```

## UI Architecture

### State and Actions

All UI state lives in `State` (`src/app/mod.rs`): the loaded workspace, active
notebook/section/page selection, editor content/mode, tag draft, search and quick-switcher state,
overlay stack (dialogs, settings, about), toasts, and persisted settings. Actions are methods on
`State` that mutate it and call `tx.instant()` / `tx.invalidate()` so Rune repaints. Overlays and
modal dialogs are values of `Overlay`; confirmations for destructive actions flow through the same
stack.

`view(&State, &mut Cx<State>) -> El` (`src/app/view.rs`) is a pure rendering function: it reads
state and builds Rune elements with callbacks that invoke the corresponding `State` actions.
There is no retained component tree or hidden mutable view state.

### Editor

The editor is Rune's `CodeEditor` (from `rune-kit`):

1. **Edit mode** — Markdown editing with syntax highlighting, line numbers, line wrap, and
   configurable font/tab size. Formatting actions (bold, italic, code, link, heading, lists,
   quote) operate on the selection.
2. **Source mode** — Raw Markdown source including YAML front-matter.
3. **Preview mode** — Rendered Markdown via `rune-kit`'s `Markdown` component. YAML front-matter
   is stripped from preview output, and `[[wiki-links]]` are transformed into links that navigate
   within the workspace.
4. **Wiki-links and backlinks** — Typing `[[` opens page-name autocomplete. Backlinks are
   computed in `search.rs` by scanning all pages for references to the active page.
5. **Front-matter sidecar** — YAML front-matter is split from the Markdown body by
   `frontmatter.rs`, edited through the tag UI, and re-attached on save so tags and unknown
   front-matter keys round-trip.
6. **Auto-save** — Edits mark the page dirty; a debounced timer (`poll`) saves after the
   configured delay. Explicit save flushes immediately.

### Theming

Theme settings are stored in `.notedesk/settings.json` and loaded into `ThemeSettings`. Presets
are built-in (`light`, `dark`, `solarized`, `nord`), with an appearance mode
(`system`/`light`/`dark`) and optional custom colors for backgrounds, text, and accent.
`ResolvedTheme` derives hover/border/muted values and is consumed directly by Rune styling in
`view.rs` — there are no CSS custom properties.

### Menus and Shortcuts

Native menu items are declared in `native_menu_items()` (`src/app/mod.rs`) grouped into File, Edit,
View, and Git menus. Accelerators include `mod+o` (Open Workspace), `mod+n` (New Page), `mod+s`
(Save), `mod+p` (Quick Switcher), `mod+f` (Search), `mod+shift+f` (Tag Search), `mod+,` (Settings),
and `mod+q` (Quit). The same actions are reachable from in-app buttons.

## Backend Modules

### Workspace I/O (`workspace.rs`)

`load_workspace` reads the filesystem tree into `Workspace` / `NotebookInfo` / `SectionInfo` /
`PageInfo` structs. Notebooks are folders with a `.notebook.json` metadata file (`name`, `color`);
sections are subfolders; pages are `.md` files. CRUD helpers (`create_workspace`,
`create_notebook`, `create_section`, `create_page`, `delete_*`, `rename_page`, `read_page`,
`save_page`, `import_markdown_files`) perform direct filesystem operations.

### Front-matter and Tags (`frontmatter.rs`, `search.rs`)

`split_document` / `join_frontmatter` separate YAML front-matter from the body while preserving
unknown keys and line endings; `set_yaml_tags_in_frontmatter` updates only the `tags` field.
`get_page_tags` / `set_page_tags` expose tag read/write, and `search_by_tag` scans every page's
front-matter for matching tags.

### Search (`search.rs`)

`search_workspace` walks all `.md` files and performs case-insensitive line-by-line text search
with page/section/notebook locations. `get_backlinks` finds pages referencing a given page name.
Quick Switcher fuzzy matching lives in `app/model.rs`.

### Git (`git.rs`)

Git operations shell out to the `git` CLI:

- `git_init`, `git_clone`, `git_set_remote` — repository setup.
- `git_status` — branch, changed file count, ahead/behind.
- `git_commit_and_push` — stages all, commits, and pushes, supporting SSH keys and HTTPS tokens
  via injected auth environment/URLs.
- `git_pull` — pulls from upstream with configured auth.

Operations run off the UI thread through the app's background task handling; results are surfaced
as toasts, status text, and workspace refreshes.

### Settings and Credentials (`settings.rs`, `credentials.rs`, `recent.rs`)

`load_settings` / `save_settings` persist theme, git, and editor preferences to
`.notedesk/settings.json` with defaults for missing fields. `save_git_credentials` /
`load_git_credentials` / `clear_git_credentials` store AES-256-GCM encrypted credentials, deriving
the key from a salt and the local user's environment (username + home directory). `recent.rs`
maintains the recent-workspace list on the welcome screen.

## Testing

- Unit tests live beside backend modules (`#[cfg(test)]`) covering workspace CRUD, front-matter,
  search, settings, credentials, Git helpers, and theme math.
- `tests/app_ui.rs` drives the app with Rune's headless runtime (`App::headless_runtime`): it
  creates temporary workspaces and asserts on state, accessibility trees, dialogs, editor modes,
  tags, search, menus, and the rendered view without opening a window.

## CI/CD

Two GitHub Actions workflows power the build pipeline:

- **`build.yml`** — Runs on pushes to `main`, pull requests, and manual dispatch. Runs `cargo fmt
  --all -- --check`, `cargo check --locked`, `cargo clippy --locked --all-targets -- -D warnings`,
  and `cargo test --locked` on Ubuntu, then builds release binaries for macOS ARM, Linux x64, Linux
  ARM64, and Windows x64 and uploads them as artifacts.
- **`release.yml`** — Triggered by pushing a `v*` tag. Bumps the version in `Cargo.toml` and
  `Cargo.lock`, builds all platform binaries, creates the GitHub Release if needed, and uploads
  `.tar.gz` (Unix) / `.zip` (Windows) binary archives.

## Key Dependencies

| Layer | Dependency | Purpose |
| --- | --- | --- |
| UI | `rune` (pinned git rev) | Native UI runtime, layout, text, renderer, accessibility, headless tooling |
| UI | `rune-kit` (`code-editor`, `markdown`, `syntax`, `mermaid`) | Editor, Markdown preview, code highlighting, Mermaid diagrams |
| Data | `serde`, `serde_json`, `serde_yaml` | Serialization and YAML front-matter |
| Security | `aes-gcm`, `getrandom`, `sha2`, `base64` | Credential encryption and encoding |
| External tool | `git` CLI | Version control operations |
