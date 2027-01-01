# Quick Start

This guide gets you from zero to taking notes in under five minutes.

## 1. Install FOSSPad

Download the latest release archive for your platform from the [Releases page](https://github.com/djdanielsson/FOSSPad/releases), extract it, and run the `fosspad` binary. On Linux you may need `libxkbcommon0` and `libwayland-client0` installed.

- **macOS**: Download `FOSSPad-<version>-macOS-arm64.tar.gz` and extract `fosspad`.
- **Linux**: Download `FOSSPad-<version>-Linux-x64.tar.gz` (or `Linux-arm64`) and extract `fosspad`.
- **Windows**: Download `FOSSPad-<version>-Windows-x64.zip` and extract `fosspad.exe`.

For platform-specific details (like macOS quarantine removal), see [installation.md](installation.md).

## 2. Choose a Workspace

When you first launch FOSSPad, you'll see the Welcome screen. Either:

- **Create a new workspace** — Pick a folder (or new path) where your notes will be stored.
- **Open an existing workspace** — Point to a folder that already contains notebook directories with `.md` files.

To clone a remote repository into a new workspace folder, use **Settings → Git → Clone**, or initialize the current workspace with **Settings → Git → Initialize**.

The workspace is just a regular folder. You can browse it in your file manager, edit files with another editor, or put it under Git version control.

## 3. Create a Notebook

Use the **+** button on the notebook tab bar. Give it a name and choose a tab color. FOSSPad will create:

- A folder named after your notebook (lowercased, special characters replaced with dashes)
- A `.notebook.json` metadata file inside it
- A default "General" section with an "Untitled" page

## 4. Start Writing

Click any page in the sidebar to open it. The editor opens in Edit mode:

- **Edit** shows the Markdown body with syntax highlighting and line numbers.
- **Source** shows the raw Markdown including YAML front-matter.
- **Preview** renders the Markdown, including code highlighting and Mermaid diagrams.

Use the toolbar or **View** menu to switch modes. **Tab** inserts spaces (size configurable in Settings → Editor). Changes **auto-save** after 1.5 seconds of inactivity, and **Ctrl/Cmd+S** saves immediately.

Type `[[` in the editor to autocomplete a link to another page. Wiki-links render as clickable links in Preview, and the **Backlinks** view lists pages that reference the active page.

## 5. Organize Your Notes

- **Notebooks** are top-level categories (shown as colored tabs at the top).
- **Sections** are sub-categories within a notebook (tab bar below notebooks).
- **Pages** are individual Markdown files (sidebar list).

Use the explicit rename and delete buttons in the sidebar for sections and pages, and the **+**
buttons to create notebooks, sections, and pages. Deleting asks for confirmation. Markdown files
can be imported into a section from the sidebar. Use **File → Quick Switcher** (`Ctrl/Cmd+P`) to
fuzzy-find a page across the whole workspace.

## 6. Tag Your Pages

Use the tag editor in the page toolbar to add or remove tags. Tags are stored as YAML front-matter in the Markdown file:

```yaml
---
tags:
  - meeting
  - project-alpha
---
```

Use **File → Tag Search** (`Ctrl/Cmd+Shift+F`) to filter pages by tag, or **Search** (`Ctrl/Cmd+F`) for full-text search.

## 7. Set Up Git Sync (Optional)

Open **Settings → Git** (or the **Git** menu) to:

1. Initialize a Git repository in your workspace or clone a remote repository.
2. Set a remote URL (GitHub, GitLab, etc.). Clearing the field removes the configured remote.
3. Configure authentication (SSH key or encrypted HTTPS token) and save credentials securely.
4. Enable **auto-push** to sync on a schedule (5 min, 15 min, 30 min, or 1 hour).
5. Manually **Commit & Push** or **Pull** at any time from the panel or Git menu.

## 8. Customize the Theme

Open **Settings → Theme** to pick a preset (Light, Dark, Solarized, Nord), choose a system/light/dark appearance mode, or define your own colors. Changes apply instantly and are saved per-workspace.

## 9. Configure the Editor

Open **Settings → Editor** to adjust font family and size, mono font, line wrap, line numbers, tab
size, and auto-save behavior.

## Next Steps

- [Installation details](installation.md) — Platform-specific notes and troubleshooting
- [Architecture](architecture.md) — How the codebase is structured
- [Development](development.md) — Building from source and contributing
