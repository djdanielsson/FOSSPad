<p align="center">
  <img src="app-icon.png" alt="FOSSPad" width="128" height="128">
</p>

<h1 align="center">FOSSPad</h1>

<p align="center">
  A free, open-source alternative to OneNote — built with the <a href="https://github.com/anomalyco/rune">Rune</a> framework in Rust.<br>
  Your notes live as <strong>plain Markdown files</strong> in a folder you own, sync, and version with Git.
</p>

<p align="center">
  <a href="https://github.com/djdanielsson/FOSSPad/actions"><img src="https://img.shields.io/github/actions/workflow/status/djdanielsson/FOSSPad/build.yml?branch=main&style=flat-square" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/djdanielsson/FOSSPad?style=flat-square" alt="License"></a>
  <a href="https://github.com/djdanielsson/FOSSPad/releases"><img src="https://img.shields.io/github/v/release/djdanielsson/FOSSPad?style=flat-square" alt="Latest Release"></a>
</p>

---

## Why FOSSPad?

Most note-taking apps lock your content in proprietary databases, require subscriptions, or send your data through third-party servers. FOSSPad takes a different approach:

- **You own your data.** Every page is a `.md` file. Every section is a folder. You can read, edit, and move them with any tool.
- **No cloud required.** Notes stay on your machine. Sync them however you want — Git, Syncthing, Dropbox, or nothing at all.
- **Lightweight by design.** A single Rust binary built on the Rune UI framework — no webview, no JavaScript runtime.
- **Cross-platform.** Runs natively on macOS, Linux, and Windows.

## Features

- **OneNote-style organization** — Notebooks, Sections, and Pages with colored tabs
- **Markdown editing and preview** — Edit or source modes with line numbers, syntax highlighting, and a rendered Markdown preview
- **Wiki-links and backlinks** — Type `[[` to autocomplete page names and navigate between pages; backlinks are computed by scanning the workspace
- **Syntax-highlighted code blocks** — Fenced code blocks are highlighted by `rune-kit`
- **Mermaid diagrams** — Write `mermaid` fenced blocks and see them rendered in preview
- **Markdown extras** — Tables, task lists, strikethrough, blockquotes, images, and links
- **YAML front-matter tags** — Tag pages and search/filter by tag, with front-matter preserved across edit, preview, and source modes
- **Full-text search** — Search across every page in the workspace, plus a fuzzy Quick Switcher
- **Built-in Git integration** — Init, clone, commit, push, pull, and remote configuration from the Git settings panel or menu
- **Encrypted credential storage** — Git tokens are AES-256-GCM encrypted at rest
- **Auto-save** — Configurable debounced saving (1.5 seconds by default)
- **Customizable themes** — Light, Dark, Solarized, and Nord presets, plus a system/light/dark mode and custom colors
- **Markdown import** — Import existing `.md` files into any section
- **Native menus and shortcuts** — File, Edit, View, and Git menus with keyboard accelerators

### Deliberate differences from the previous web UI

The previous Tauri/React implementation has been replaced by a native Rust UI on Rune. A few features that depended on the web stack are intentionally not reproduced:

- **No WYSIWYG block editor.** The MDXEditor/Lexical rich-text editor is replaced by Rune's `CodeEditor`-based Markdown edit/source modes and a rendered preview powered by `rune-kit`.
- **No inline YouTube embed proxy.** The old local `tiny_http` embed server (`getEmbedPort`) was webview-specific and is not ported; bare YouTube URLs remain plain Markdown links.
- **No right-click context menus.** Rename, delete, and import actions are exposed as explicit buttons in the sidebar and editor.
- **Theming is native Rust.** CSS custom properties and JS color math are replaced by `ResolvedTheme` values applied through Rune styling; existing saved theme settings still load.

## Workspace Structure

FOSSPad stores everything as plain files and folders:

```text
my-notes/                   ← workspace root (you choose this)
├── .notedesk/              ← app settings & encrypted credentials
│   ├── settings.json
│   └── credentials.json
├── my-notebook/            ← notebook (folder)
│   ├── .notebook.json      ← metadata (display name, tab color)
│   ├── General/            ← section (folder)
│   │   ├── Welcome.md      ← page (Markdown file)
│   │   └── Todo.md
│   └── Research/
│       └── Links.md
└── work/
    ├── .notebook.json
    └── Meetings/
        └── 2024-01-15.md
```

## Installation

Pre-built binaries are attached to [GitHub Releases](https://github.com/djdanielsson/FOSSPad/releases) as platform archives; CI build artifacts are available from the [Actions tab](https://github.com/djdanielsson/FOSSPad/actions).

| Platform | Archive |
| --- | --- |
| **macOS** (Apple Silicon) | `FOSSPad-<version>-macOS-arm64.tar.gz` |
| **Linux** (x64) | `FOSSPad-<version>-Linux-x64.tar.gz` |
| **Linux** (arm64) | `FOSSPad-<version>-Linux-arm64.tar.gz` |
| **Windows** (x64) | `FOSSPad-<version>-Windows-x64.zip` |

Extract the archive and run the `fosspad` binary. On Linux, install the runtime libraries Rune loads for keyboard and windowing support:

```bash
sudo apt-get install libxkbcommon0 libwayland-client0
```

> **macOS note:** Release binaries are not signed or notarized with an Apple Developer certificate. You may need to allow the binary in System Settings or remove the quarantine attribute.
>
> **Raw binary note:** These archives do not include OS installers (`.dmg`, `.deb`, `.msi`). Move the extracted binary to your preferred location or install it from source with `cargo install --path .`.

For detailed setup instructions per platform, see [docs/installation.md](docs/installation.md).

## Quick Start

1. Download and extract FOSSPad for your platform (see above), or build it from source.
2. Launch the app. You'll be prompted to open an existing workspace folder or create a new one.
3. Create your first notebook — pick a name and tab color.
4. Start writing in Edit or Source mode, then switch to Preview to see the rendered Markdown.

For more detail, see the [Quick Start guide](docs/quickstart.md).

## Development

```bash
git clone https://github.com/djdanielsson/FOSSPad.git
cd FOSSPad
cargo run
```

Rust 1.99 or newer is required (Rune's minimum supported Rust version). See [docs/development.md](docs/development.md) for prerequisites, headless verification, build commands, and project structure.

## Contributing

Contributions are welcome! Please:

1. Fork the repository and create a feature branch.
2. Make your changes and ensure the checks pass:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked
   ```
3. Submit a pull request with a clear description of what changed and why.

For architecture details and where to find things in the codebase, see [docs/architecture.md](docs/architecture.md).

## License

[MIT](LICENSE) — Copyright (c) 2026 David Danielsson
