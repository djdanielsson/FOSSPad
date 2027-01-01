//! Headless Rune integration tests for the FOSSPad UI.
//!
//! These tests drive the real `App` through Rune's headless runtime, inspecting the
//! accessibility tree and responding to clicks and key events.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fosspad_lib::app::{app_with_state, Overlay, State};
use rune::memo::MemoVerifyMode;
use rune::rune_json::Value;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const DT: f64 = 1.0 / 60.0;
const SIZE: (f32, f32) = (1180.0, 760.0);

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let count = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "fosspad-ui-{tag}-{}-{nanos}-{count}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn find_node<'a>(node: &'a Value, pred: &impl Fn(&Value) -> bool) -> Option<&'a Value> {
    if pred(node) {
        return Some(node);
    }
    node.get("children")?
        .as_array()?
        .iter()
        .find_map(|child| find_node(child, pred))
}

fn by_key<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    find_node(tree, &|n| n.get("key").and_then(Value::as_str) == Some(key))
}

fn boot(state: State) -> Runtime<State> {
    let mut rt = app_with_state(state).headless_runtime(SIZE, Env::new(false, 1.0));
    rt.verify_memos(MemoVerifyMode::STRICT);
    rt.frame(0.0);
    rt
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    for ch in text.chars() {
        rt.key(KeyEvent::from(Key::Text(ch.to_string())));
        rt.frame(DT);
    }
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(DT);
}

fn command(rt: &mut Runtime<State>, ch: char) {
    rt.key(KeyEvent {
        key: Key::Command(ch),
        mods: Mods::CMD,
    });
    rt.frame(DT);
}

#[test]
fn welcome_screen_offers_create_for_missing_folder_and_opens_workspace() {
    let dir = TempDir::new("welcome");
    let recent = TempDir::new("welcome-recent");
    let mut rt = boot(State::with_recent_dir(recent.path()));

    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "welcome").is_some(),
        "welcome screen should render"
    );
    assert!(by_key(&tree, "welcome-path").is_some());

    // Nonexistent path shows an error and a create offer.
    let missing = dir.path().join("nested").join("notes");
    rt.click("welcome-path");
    type_text(&mut rt, &missing.to_string_lossy());
    rt.click("welcome-open");
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "welcome-error").is_some(),
        "missing folder should show error"
    );
    assert!(
        by_key(&tree, "welcome-offer").is_some(),
        "missing folder should offer creation"
    );

    rt.click("welcome-create-confirm");
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "shell").is_some(),
        "creating should open the workspace shell"
    );
    assert!(missing.is_dir(), "workspace folder should be created");
    assert_eq!(rt.state.recent.len(), 1);
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

#[test]
fn workspace_opens_with_sample_page() {
    let dir = TempDir::new("open-work");
    let recent = TempDir::new("open-recent");
    let ws_path = dir.path().join("ws");
    fs::create_dir_all(&ws_path).unwrap();
    let nb_dir = ws_path.join("my-notebook");
    fs::create_dir_all(nb_dir.join("Notes")).unwrap();
    fs::write(
        nb_dir.join(".notebook.json"),
        r##"{"name":"My Notebook","color":"#7B68EE"}"##,
    )
    .unwrap();
    fs::write(nb_dir.join("Notes/Hello.md"), "# Hello\n\nWorld\n").unwrap();

    let mut rt = boot(State::with_recent_dir(recent.path()));
    rt.update(|s, tx| {
        assert!(s.open_workspace_path(&ws_path.to_string_lossy(), tx));
    });
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "shell").is_some());
    assert!(by_key(&tree, "page-select-0").is_some());
    assert!(by_key(&tree, "body-editor").is_some());
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Hello")
    );
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

fn sample_workspace(tag: &str) -> (TempDir, TempDir, PathBuf) {
    let dir = TempDir::new(&format!("{tag}-data"));
    let recent = TempDir::new(&format!("{tag}-recent"));
    let ws = dir.path().join("ws");
    let nb = ws.join("work");
    fs::create_dir_all(nb.join("General")).unwrap();
    fs::write(
        nb.join(".notebook.json"),
        r##"{"name":"Work","color":"#7B68EE"}"##,
    )
    .unwrap();
    fs::write(
        nb.join("General/Alpha.md"),
        "---\r\ntitle: Alpha\r\ntags: [work]\r\n---\r\n# Alpha\r\n\r\nBody line\r\n",
    )
    .unwrap();
    fs::write(nb.join("General/Beta.md"), "# Beta\n\nSecond page\n").unwrap();
    (dir, recent, ws)
}

fn open_fixture(dir: &TempDir, recent: &TempDir, ws: &Path) -> Runtime<State> {
    let _ = dir;
    let mut rt = boot(State::with_recent_dir(recent.path()));
    rt.update(|s, tx| {
        assert!(s.open_workspace_path(&ws.to_string_lossy(), tx));
    });
    rt.frame(DT);
    rt
}

#[test]
fn edit_and_save_preserve_byte_exact_frontmatter_prefix() {
    let (dir, recent, ws) = sample_workspace("crlf");
    let path = ws.join("work/General/Alpha.md");
    let original = fs::read(&path).unwrap();
    let mut rt = open_fixture(&dir, &recent, &ws);
    assert_eq!(rt.state.active_page.as_ref().unwrap().name, "Alpha");

    // Focus the editor and place the caret at the end of the body.
    rt.click("body-editor");
    rt.frame(DT);
    rt.update(|s, _| {
        let end = s.body_edit.text.len();
        s.body_edit.set_caret(end);
    });
    rt.frame(DT);
    type_text(&mut rt, " Edited");
    assert!(
        rt.state.dirty,
        "typing in the editor should mark the page dirty"
    );
    assert!(rt.state.body_edit.text.ends_with("Edited"));

    command(&mut rt, 's');
    assert!(!rt.state.dirty, "saving should clear the dirty flag");
    let saved = fs::read(&path).unwrap();
    let prefix_len = original.len() - "# Alpha\r\n\r\nBody line\r\n".len();
    assert_eq!(
        &saved[..prefix_len],
        &original[..prefix_len],
        "front-matter prefix must round-trip byte-for-byte (including CRLF)"
    );
    assert!(
        saved.ends_with(b"# Alpha\r\n\r\nBody line\r\n Edited"),
        "unexpected body: {:?}",
        String::from_utf8_lossy(&saved)
    );
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

#[test]
fn source_mode_edits_full_document_and_preview_toggle() {
    let (dir, recent, ws) = sample_workspace("source");
    let path = ws.join("work/General/Alpha.md");
    let mut rt = open_fixture(&dir, &recent, &ws);

    rt.click("mode-source");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "source-editor").is_some());
    let raw = "---\nnew: true\n---\n# Changed\n";
    rt.update(|s, tx| {
        s.source_edit.replace_text(raw);
        s.source_changed(tx);
    });
    rt.frame(DT);
    command(&mut rt, 's');
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        raw,
        "source mode must save raw bytes"
    );

    rt.click("mode-preview");
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "preview-mode").is_some());
    assert!(by_key(&tree, "preview-markdown").is_some());

    // Switching back to edit re-splits the front matter from the saved raw source.
    rt.click("mode-edit");
    rt.frame(DT);
    assert!(rt.state.fm_prefix.starts_with("---\nnew: true\n---\n"));
    assert_eq!(rt.state.body_edit.text, "# Changed\n");
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

#[test]
fn preview_strips_front_matter_in_edit_and_source_modes() {
    let (dir, recent, ws) = sample_workspace("preview");
    let mut rt = open_fixture(&dir, &recent, &ws);

    assert_eq!(rt.state.preview_markdown(), "# Alpha\r\n\r\nBody line\r\n");
    rt.click("mode-preview");
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "preview-mode").is_some());
    assert!(by_key(&tree, "preview-markdown").is_some());
    let rendered = tree.to_string();
    assert!(
        !rendered.contains("title: Alpha") && !rendered.contains("tags: [work]"),
        "front matter must not render in preview: {rendered}"
    );

    // Source mode updates preview as well, still without YAML front matter.
    rt.click("mode-source");
    rt.frame(DT);
    rt.update(|s, tx| {
        s.source_edit
            .replace_text("---\ntitle: Hidden\n---\n# Visible\n\nBody\n");
        s.source_changed(tx);
    });
    rt.click("mode-preview");
    rt.frame(DT);
    assert_eq!(rt.state.preview_markdown(), "# Visible\n\nBody\n");
    assert!(!rt
        .accessibility_json()
        .to_string()
        .contains("title: Hidden"));
    assert_clean(&rt);
}

#[test]
fn rename_flushes_edits_and_sidebar_action_targets_page() {
    let (dir, recent, ws) = sample_workspace("rename");
    let mut rt = open_fixture(&dir, &recent, &ws);
    let alpha = ws.join("work/General/Alpha.md");

    // Dirty the active page, then rename it; edits must land in the renamed file.
    rt.click("body-editor");
    rt.frame(DT);
    rt.update(|s, _| {
        let end = s.body_edit.text.len();
        s.body_edit.set_caret(end);
    });
    rt.frame(DT);
    type_text(&mut rt, "Renamed edit");
    rt.click("rename-page");
    rt.frame(DT);
    rt.click("dialog-input");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "Alpha Renamed");
    rt.click("dialog-submit");
    rt.frame(DT);
    let renamed = ws.join("work/General/Alpha Renamed.md");
    assert!(!alpha.exists());
    let saved = fs::read_to_string(&renamed).unwrap();
    assert!(
        saved.contains("Renamed edit"),
        "unsaved edit should be flushed before rename: {saved}"
    );
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Alpha Renamed")
    );

    // The sidebar rename button on a non-active page selects that page and opens its dialog.
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "page-rename-1").is_some());
    rt.click("page-rename-1");
    rt.frame(DT);
    assert!(
        by_key(&rt.accessibility_json(), "rename-page-dialog").is_some(),
        "sidebar rename should open the dialog for the clicked page"
    );
    match &rt.state.overlay {
        Overlay::RenamePage {
            notebook,
            section,
            filename,
        } => {
            assert_eq!(notebook, "Work");
            assert_eq!(section, "General");
            assert_eq!(filename, "Beta.md");
        }
        other => panic!("unexpected overlay: {other:?}"),
    }
    assert_eq!(rt.state.dialog_text.text, "Beta");
    rt.click("dialog-input");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "Beta2");
    rt.click("dialog-submit");
    rt.frame(DT);
    assert!(ws.join("work/General/Beta2.md").exists());
    assert!(!ws.join("work/General/Beta.md").exists());
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Beta2")
    );
    assert_clean(&rt);
}

#[test]
fn delete_page_only_affects_matching_location() {
    let (dir, recent, ws) = sample_workspace("delete-location");
    let nb = ws.join("work");
    fs::create_dir_all(nb.join("Other")).unwrap();
    fs::write(nb.join("Other/Alpha.md"), "# Other Alpha\n").unwrap();
    let mut rt = open_fixture(&dir, &recent, &ws);
    assert_eq!(rt.state.active_section.as_deref(), Some("General"));
    assert_eq!(rt.state.active_page.as_ref().unwrap().filename, "Alpha.md");

    // Delete the same filename in a different section; the active page must remain active.
    rt.update(|s, _| {
        s.request_delete_page(
            "Work".into(),
            "Other".into(),
            "Alpha.md".into(),
            "Alpha".into(),
        );
    });
    rt.frame(DT);
    rt.click("confirm-delete");
    rt.frame(DT);
    assert!(!nb.join("Other/Alpha.md").exists());
    assert_eq!(rt.state.active_section.as_deref(), Some("General"));
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.filename.as_str()),
        Some("Alpha.md")
    );
    assert!(rt.state.body_edit.text.contains("Body line"));
    assert_clean(&rt);
}

#[test]
fn native_menu_includes_quick_switcher_shortcut() {
    let items = fosspad_lib::app::native_menu_items();
    let item = items
        .iter()
        .find(|item| item.meta.id == "file-quick-switcher")
        .expect("quick switcher menu item");
    assert_eq!(
        item.key_equivalent_shortcut(),
        Some(&"mod+p".parse::<rune::Shortcut>().unwrap())
    );
}

#[test]
fn tags_add_and_remove_persist_to_frontmatter() {
    let (dir, recent, ws) = sample_workspace("tags");
    let path = ws.join("work/General/Alpha.md");
    let mut rt = open_fixture(&dir, &recent, &ws);
    assert_eq!(rt.state.page_tags, vec!["work".to_string()]);

    rt.click("tag-add");
    rt.frame(DT);
    rt.click("tag-input");
    type_text(&mut rt, "draft, #ideas");
    key(&mut rt, Key::Enter);
    rt.frame(DT);
    let tags = rt.state.page_tags.clone();
    assert_eq!(
        tags,
        vec!["work".to_string(), "draft".to_string(), "ideas".to_string()]
    );
    let saved = fs::read_to_string(&path).unwrap();
    assert!(
        saved.contains("tags:"),
        "front matter should be updated: {saved}"
    );
    assert!(saved.contains("draft"), "saved tags missing: {saved}");
    assert!(saved.contains("ideas"), "saved tags missing: {saved}");
    assert!(
        saved.contains("\r\n"),
        "CRLF prefix should remain: {saved:?}"
    );

    rt.click("tag-remove-0");
    rt.frame(DT);
    assert_eq!(
        rt.state.page_tags,
        vec!["draft".to_string(), "ideas".to_string()]
    );
    let saved = fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("work"),
        "removed tag should disappear from file: {saved}"
    );
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

fn shortcut(rt: &mut Runtime<State>, ch: char, mods: Mods) {
    rt.key(KeyEvent {
        key: Key::Command(ch),
        mods,
    });
    rt.frame(DT);
}

fn assert_clean(rt: &Runtime<State>) {
    assert!(
        rt.duplicate_keys().is_empty(),
        "duplicate keys: {:?}",
        rt.duplicate_keys()
    );
    assert!(
        rt.stale_memo_reuses().is_empty(),
        "stale memos: {:?}",
        rt.stale_memo_reuses()
    );
}

#[test]
fn wiki_autocomplete_and_link_navigation() {
    let (dir, recent, ws) = sample_workspace("wiki");
    let mut rt = open_fixture(&dir, &recent, &ws);

    rt.click("body-editor");
    rt.frame(DT);
    rt.update(|s, _| {
        let end = s.body_edit.text.len();
        s.body_edit.set_caret(end);
    });
    rt.frame(DT);
    type_text(&mut rt, "\n[[Be");
    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "wiki-suggestions").is_some(),
        "typing [[ should show suggestions"
    );
    assert!(by_key(&tree, "wiki-item-0").is_some());
    assert_eq!(rt.state.wiki_suggestions, vec!["Beta".to_string()]);

    key(&mut rt, Key::Escape);
    assert!(
        rt.state.wiki_suggestions.is_empty(),
        "Escape should dismiss suggestions"
    );
    type_text(&mut rt, "t");
    assert_eq!(
        rt.state.wiki_suggestions,
        vec!["Beta".to_string()],
        "query changes re-open suggestions"
    );
    key(&mut rt, Key::Enter);
    assert!(
        rt.state.body_edit.text.contains("[[Beta]]"),
        "body: {:?}",
        rt.state.body_edit.text
    );
    assert!(rt.state.wiki_suggestions.is_empty());

    // Navigate through wiki URL decoding.
    rt.update(|s, tx| s.handle_link("wiki://42657461", tx));
    rt.frame(DT);
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Beta")
    );

    // Missing targets surface a toast rather than navigating.
    rt.update(|s, tx| s.handle_link("wiki://4e6f7065", tx));
    rt.frame(DT);
    assert!(matches!(rt.state.overlay, Overlay::None));
    assert_eq!(rt.state.toasts.last().map(|t| t.ok), Some(false));
    assert_clean(&rt);
}

#[test]
fn content_and_tag_search_navigate() {
    let (dir, recent, ws) = sample_workspace("search");
    let mut rt = open_fixture(&dir, &recent, &ws);

    shortcut(&mut rt, 'f', Mods::CMD);
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "search-dialog").is_some());
    assert!(by_key(&tree, "search-input").is_some());

    rt.click("search-input");
    type_text(&mut rt, "Second");
    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "search-line-0-0-0-0").is_some(),
        "content search line missing"
    );
    rt.click("search-line-0-0-0-0");
    rt.frame(DT);
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Beta")
    );
    assert!(matches!(rt.state.overlay, Overlay::None));

    // Tag search via Cmd+Shift+F.
    shortcut(&mut rt, 'f', Mods::CMD | Mods::SHIFT);
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "search-dialog").is_some());
    rt.click("search-input");
    type_text(&mut rt, "work");
    let tree = rt.accessibility_json();
    assert!(
        by_key(&tree, "tag-result-0-0-0").is_some(),
        "tag search result missing"
    );
    rt.click("tag-result-0-0-0");
    rt.frame(DT);
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Alpha")
    );
    assert_clean(&rt);
}

#[test]
fn quick_switcher_keyboard_navigation() {
    let (dir, recent, ws) = sample_workspace("quick");
    let mut rt = open_fixture(&dir, &recent, &ws);
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Alpha")
    );

    shortcut(&mut rt, 'p', Mods::CMD);
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "quick-dialog").is_some());
    rt.click("quick-input");
    type_text(&mut rt, "Beta");
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.quick_results_now().len(), 1);
    let selected = match &rt.state.overlay {
        fosspad_lib::app::Overlay::QuickSwitcher(st) => st.selected,
        other => panic!("unexpected overlay: {other:?}"),
    };
    assert_eq!(selected, 0, "selection clamps at the last result");
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Enter);
    rt.frame(DT);
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Beta")
    );
    assert!(matches!(rt.state.overlay, Overlay::None));

    // Cmd+P toggles the overlay closed, and Escape dismisses it.
    shortcut(&mut rt, 'p', Mods::CMD);
    shortcut(&mut rt, 'p', Mods::CMD);
    assert!(matches!(rt.state.overlay, Overlay::None));
    shortcut(&mut rt, 'p', Mods::CMD);
    key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.overlay, Overlay::None));
    assert_clean(&rt);
}

#[test]
fn crud_dialogs_create_rename_delete_and_cancel() {
    let (dir, recent, ws) = sample_workspace("crud");
    let mut rt = open_fixture(&dir, &recent, &ws);

    // Empty submit shows an inline error.
    rt.click("new-notebook");
    rt.frame(DT);
    rt.click("dialog-submit");
    assert!(by_key(&rt.accessibility_json(), "dialog-error").is_some());

    rt.click("dialog-input");
    type_text(&mut rt, "Ideas");
    rt.click("notebook-color-2");
    rt.click("dialog-submit");
    rt.frame(DT);
    assert!(matches!(rt.state.overlay, Overlay::None));
    assert!(rt
        .state
        .workspace
        .as_ref()
        .unwrap()
        .notebooks
        .iter()
        .any(|n| n.name == "Ideas"));
    assert!(ws.join("ideas/.notebook.json").exists());

    // New notebook starts with a default General section.
    rt.click("new-section");
    rt.frame(DT);
    rt.click("dialog-input");
    type_text(&mut rt, "Inbox");
    rt.click("dialog-submit");
    rt.frame(DT);
    assert!(ws.join("ideas/Inbox").is_dir());
    assert_eq!(rt.state.active_section.as_deref(), Some("Inbox"));

    rt.click("new-page");
    rt.frame(DT);
    rt.click("dialog-input");
    type_text(&mut rt, "Scratch");
    rt.click("dialog-submit");
    rt.frame(DT);
    assert!(ws.join("ideas/Inbox/Scratch.md").exists());
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Scratch")
    );

    // Rename via the page header action (pre-filled input is replaced with Cmd+A).
    rt.click("rename-page");
    rt.frame(DT);
    rt.click("dialog-input");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "Scratch2");
    rt.click("dialog-submit");
    rt.frame(DT);
    assert!(ws.join("ideas/Inbox/Scratch2.md").exists());
    assert!(!ws.join("ideas/Inbox/Scratch.md").exists());
    assert_eq!(
        rt.state.active_page.as_ref().map(|p| p.name.as_str()),
        Some("Scratch2")
    );

    // Delete confirm with cancel leaves the page.
    rt.click("delete-page");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "confirm-delete-dialog").is_some());
    rt.click("confirm-delete-cancel");
    rt.frame(DT);
    assert!(ws.join("ideas/Inbox/Scratch2.md").exists());
    assert!(matches!(rt.state.overlay, Overlay::None));

    // Delete confirm accepts.
    rt.click("delete-page");
    rt.frame(DT);
    rt.click("confirm-delete");
    rt.frame(DT);
    assert!(!ws.join("ideas/Inbox/Scratch2.md").exists());
    assert!(matches!(rt.state.overlay, Overlay::None));

    // Escape closes a modal dialog without changes.
    rt.click("new-page");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "new-page-dialog").is_some());
    key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.overlay, Overlay::None));
    assert_clean(&rt);
}

#[test]
fn settings_theme_editor_and_persistence() {
    let (dir, recent, ws) = sample_workspace("settings");
    let ws_path = ws.to_string_lossy().to_string();
    let mut rt = open_fixture(&dir, &recent, &ws);
    rt.click("open-settings");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_some());

    rt.click("preset-nord");
    rt.frame(DT);
    assert_eq!(rt.state.settings.theme.preset.as_deref(), Some("nord"));
    assert!(rt.state.resolved_theme().dark);
    assert!(by_key(&rt.accessibility_json(), "mode-dark").is_some());

    // Custom colour field accepts a 6-digit hex value.
    rt.click("theme-field-5");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "#123456");
    assert_eq!(rt.state.settings.theme.accent.as_deref(), Some("#123456"));
    assert_eq!(rt.state.resolved_theme().hex.accent, "#123456");

    rt.click("mode-light");
    rt.frame(DT);
    assert!(!rt.state.resolved_theme().dark);
    assert_eq!(rt.state.settings.theme.preset.as_deref(), Some("light"));

    rt.click("settings-tab-editor");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "settings-editor-tab").is_some());
    rt.click("editor-font-size");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "99");
    assert_eq!(
        rt.state.settings.editor.font_size, 48.0,
        "font size clamps at 48"
    );
    rt.click("editor-tab-size");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "20");
    assert_eq!(rt.state.settings.editor.tab_size, 8, "tab size clamps at 8");
    rt.click("editor-autosave-delay");
    shortcut(&mut rt, 'a', Mods::CMD);
    type_text(&mut rt, "50");
    assert_eq!(
        rt.state.settings.editor.auto_save_delay_ms, 100,
        "delay clamps at 100ms"
    );
    rt.click("editor-font-family");
    type_text(&mut rt, "IBM Plex Sans");
    assert_eq!(
        rt.state.settings.editor.font_family.as_deref(),
        Some("IBM Plex Sans")
    );
    rt.click("toggle-line-wrap");
    assert!(!rt.state.settings.editor.line_wrap);

    // Persisted to .notedesk/settings.json and reloaded by a fresh runtime.
    let saved = fs::read_to_string(ws.join(".notedesk/settings.json")).unwrap();
    assert!(saved.contains("IBM Plex Sans"), "settings json: {saved}");
    assert!(
        saved.contains("\"nord\"") || saved.contains("light"),
        "settings json: {saved}"
    );
    let reloaded = fs::read_to_string(fosspad_lib::settings::settings_path(&ws_path)).unwrap();
    assert!(
        reloaded.contains("48") || reloaded.contains("48.0"),
        "settings json: {reloaded}"
    );

    rt.click("settings-close");
    rt.frame(DT);
    assert!(matches!(rt.state.overlay, Overlay::None));

    let rt2 = open_fixture(&dir, &recent, &ws);
    assert_eq!(
        rt2.state.settings.editor.font_family.as_deref(),
        Some("IBM Plex Sans")
    );
    assert_eq!(rt2.state.settings.editor.font_size, 48.0);
    assert!(!rt2.state.settings.editor.line_wrap);
    assert_clean(&rt);
    assert_clean(&rt2);
}

fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .expect("git should run");
    assert!(
        out.status.success(),
        "git {:?} failed: {}{}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn git_init_remote_commit_push_and_pull() {
    let (dir, recent, ws) = sample_workspace("git");
    let ws_path = ws.to_string_lossy().to_string();
    let remote = TempDir::new("git-remote");
    let bare = remote.path().join("bare.git");
    let bare_str = bare.to_string_lossy().to_string();
    std::process::Command::new("git")
        .args(["init", "--bare", &bare_str])
        .output()
        .unwrap();

    let mut rt = open_fixture(&dir, &recent, &ws);
    rt.click("open-settings");
    rt.frame(DT);
    rt.click("settings-tab-git");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "settings-git-tab").is_some());

    rt.click("git-init");
    rt.frame(DT);
    assert!(ws.join(".git").is_dir(), "init should create .git");
    run_git(&ws, &["config", "user.name", "Test"]);
    run_git(&ws, &["config", "user.email", "test@example.com"]);
    run_git(&ws, &["config", "push.autoSetupRemote", "true"]);

    rt.click("git-remote");
    type_text(&mut rt, &bare_str);
    rt.click("git-apply-remote");
    rt.frame(DT);
    assert_eq!(run_git(&ws, &["remote", "get-url", "origin"]), bare_str);
    assert_eq!(
        rt.state.settings.git.remote_url.as_deref(),
        Some(bare_str.as_str())
    );

    rt.click("git-commit-push");
    rt.frame(DT);
    let log = run_git(&bare, &["log", "--all", "--oneline"]);
    assert!(log.contains("Update notes"), "bare repository log: {log}");
    let msg = match &rt.state.overlay {
        fosspad_lib::app::Overlay::Settings(st) => st.git_message.clone(),
        other => panic!("unexpected overlay: {other:?}"),
    };
    assert!(matches!(msg, Some((true, _))), "git message: {msg:?}");
    let status = &rt.state.workspace.as_ref().unwrap();
    assert!(status.path == ws_path);

    // Clone the remote and push a change from the clone, then pull it in the UI.
    let clone = TempDir::new("git-clone");
    let clone_ws = clone.path().join("copy");
    std::process::Command::new("git")
        .args(["clone", &bare_str, &clone_ws.to_string_lossy()])
        .output()
        .unwrap();
    run_git(&clone_ws, &["config", "user.name", "Other"]);
    run_git(&clone_ws, &["config", "user.email", "other@example.com"]);
    let alpha = clone_ws.join("work/General/Alpha.md");
    let original = fs::read_to_string(&alpha).unwrap();
    fs::write(&alpha, format!("{original}Remote change\n")).unwrap();
    run_git(&clone_ws, &["add", "-A"]);
    run_git(&clone_ws, &["commit", "-m", "Remote edit"]);
    run_git(&clone_ws, &["push"]);

    rt.click("git-pull-btn");
    rt.frame(DT);
    assert!(
        rt.state.body_edit.text.contains("Remote change"),
        "pull should reload active page body: {:?}",
        rt.state.body_edit.text
    );
    assert!(fs::read_to_string(ws.join("work/General/Alpha.md"))
        .unwrap()
        .contains("Remote change"));
    assert_clean(&rt);
}

#[test]
fn git_auto_push_polls_on_interval() {
    let (dir, recent, ws) = sample_workspace("autopush");
    let remote = TempDir::new("autopush-remote");
    let bare = remote.path().join("bare.git");
    let bare_str = bare.to_string_lossy().to_string();
    std::process::Command::new("git")
        .args(["init", "--bare", &bare_str])
        .output()
        .unwrap();

    let mut rt = open_fixture(&dir, &recent, &ws);
    rt.click("open-settings");
    rt.frame(DT);
    rt.click("settings-tab-git");
    rt.frame(DT);
    rt.click("git-init");
    rt.frame(DT);
    run_git(&ws, &["config", "user.name", "Test"]);
    run_git(&ws, &["config", "user.email", "test@example.com"]);
    run_git(&ws, &["config", "push.autoSetupRemote", "true"]);
    rt.click("git-remote");
    type_text(&mut rt, &bare_str);
    rt.click("git-apply-remote");
    rt.frame(DT);

    rt.click("git-interval-5");
    rt.frame(DT);
    assert_eq!(rt.state.settings.git.auto_push_interval_minutes, 5);
    rt.click("git-auto-push");
    rt.frame(DT);
    assert!(rt.state.settings.git.auto_push_enabled);
    assert!(rt.state.auto_push_due.is_some());

    // Make an edit so the auto-push has something to commit.
    rt.click("settings-close");
    rt.frame(DT);
    rt.click("body-editor");
    rt.update(|s, _| {
        let end = s.body_edit.text.len();
        s.body_edit.set_caret(end);
    });
    rt.frame(DT);
    type_text(&mut rt, "\nAuto push note\n");
    shortcut(&mut rt, 's', Mods::CMD);
    rt.frame(DT);
    assert_eq!(run_git(&bare, &["log", "--all", "--oneline"]), "");

    rt.frame(301.0);
    let log = run_git(&bare, &["log", "--all", "--oneline"]);
    assert!(
        log.contains("auto-save"),
        "auto-push should push commit: {log}"
    );
    assert!(rt
        .state
        .toasts
        .iter()
        .any(|t| t.ok && t.text.contains("Auto-pushed")));
    assert_clean(&rt);
}

#[test]
fn credentials_save_clear_and_cancel() {
    let (dir, recent, ws) = sample_workspace("creds");
    let mut rt = open_fixture(&dir, &recent, &ws);
    rt.click("open-settings");
    rt.frame(DT);
    rt.click("settings-tab-git");
    rt.frame(DT);

    rt.click("auth-token");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "cred-user").is_some());
    assert!(by_key(&rt.accessibility_json(), "cred-token").is_some());
    rt.update(|_, tx| tx.scroll_to_instant("settings-body", 0.0, 600.0));
    rt.frame(DT);
    rt.click("cred-user");
    type_text(&mut rt, "alice");
    rt.click("cred-token");
    type_text(&mut rt, "super-secret-token");
    rt.update(|_, tx| tx.scroll_to_instant("settings-body", 0.0, 600.0));
    rt.frame(DT);
    rt.click("cred-save");
    rt.frame(DT);

    assert_eq!(rt.state.settings.git.auth_method.as_deref(), Some("token"));
    let summary = fosspad_lib::credentials::load_git_credentials(&ws.to_string_lossy()).unwrap();
    assert!(summary.has_username && summary.has_token);
    let raw = fs::read_to_string(ws.join(".notedesk/credentials.json")).unwrap();
    assert!(
        !raw.contains("super-secret-token"),
        "token must be encrypted: {raw}"
    );
    assert!(!raw.contains("alice"), "username must be encrypted: {raw}");
    let (user, token) = fosspad_lib::credentials::decrypted_credentials(&ws.to_string_lossy());
    assert_eq!(user.as_deref(), Some("alice"));
    assert_eq!(token.as_deref(), Some("super-secret-token"));

    // Clear asks for confirmation; cancel returns to the settings overlay.
    rt.update(|_, tx| tx.scroll_to_instant("settings-body", 0.0, 600.0));
    rt.frame(DT);
    rt.click("cred-clear");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "confirm-clear-dialog").is_some());
    rt.click("confirm-clear-cancel");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_some());
    assert!(
        fosspad_lib::credentials::load_git_credentials(&ws.to_string_lossy())
            .unwrap()
            .has_token
    );

    // Escape on the confirm dialog also returns to settings.
    rt.update(|_, tx| tx.scroll_to_instant("settings-body", 0.0, 600.0));
    rt.frame(DT);
    rt.click("cred-clear");
    rt.frame(DT);
    key(&mut rt, Key::Escape);
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_some());

    rt.update(|_, tx| tx.scroll_to_instant("settings-body", 0.0, 600.0));
    rt.frame(DT);
    rt.click("cred-clear");
    rt.frame(DT);
    rt.click("confirm-clear");
    rt.frame(DT);
    assert!(by_key(&rt.accessibility_json(), "settings-dialog").is_some());
    assert!(rt.state.settings.git.auth_method.is_none());
    let summary = fosspad_lib::credentials::load_git_credentials(&ws.to_string_lossy()).unwrap();
    assert!(!summary.has_username && !summary.has_token);
    assert_clean(&rt);
}

#[test]
fn autosave_toasts_and_close_banner() {
    let (dir, recent, ws) = sample_workspace("autosave");
    let mut rt = open_fixture(&dir, &recent, &ws);
    let path = ws.join("work/General/Alpha.md");
    let original = fs::read_to_string(&path).unwrap();

    // Edit and wait past the default 1500 ms auto-save delay.
    rt.click("body-editor");
    rt.update(|s, _| {
        let end = s.body_edit.text.len();
        s.body_edit.set_caret(end);
    });
    rt.frame(DT);
    type_text(&mut rt, "AUTO");
    assert!(rt.state.dirty);
    rt.frame(0.5);
    assert!(rt.state.dirty, "autosave should not fire before the delay");
    rt.frame(1.1);
    assert!(!rt.state.dirty, "autosave should fire after the delay");
    assert!(fs::read_to_string(&path).unwrap().starts_with(&original));

    // Save toast and manual dismissal.
    shortcut(&mut rt, 's', Mods::CMD);
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "toasts").is_some());
    assert!(by_key(&tree, "toast-1").is_some());
    rt.click("toast-dismiss-1");
    rt.frame(DT);
    assert!(rt.state.toasts.is_empty());
    assert!(by_key(&rt.accessibility_json(), "toasts-empty").is_some());

    // Close banner renders and dismisses.
    rt.update(|s, _| s.close_banner = Some("Auto-push failed: test".into()));
    rt.frame(DT);
    let tree = rt.accessibility_json();
    assert!(by_key(&tree, "close-banner").is_some());
    rt.click("close-banner-dismiss");
    rt.frame(DT);
    assert!(rt.state.close_banner.is_none());
    assert!(by_key(&rt.accessibility_json(), "close-banner").is_none());
    assert_clean(&rt);
}
