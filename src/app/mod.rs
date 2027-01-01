//! Native Rune application for FOSSPad.
//!
//! All filesystem, search, settings, credential, and git work happens in-process through
//! [`fosspad_lib`].  UI state, overlays, and event handlers live here; rendering lives in
//! [`view`].

pub mod model;
pub mod theme;
pub mod view;

use std::path::{Path, PathBuf};

use fosspad_lib::{
    credentials::{load_git_credentials, save_git_credentials, CredentialsSummary},
    frontmatter::{join_frontmatter, split_document},
    git::{
        git_clone, git_commit_and_push, git_init, git_pull, git_set_remote, git_status, GitStatus,
    },
    recent::{
        add_recent_entry, load_recent, load_recent_from, save_recent, save_recent_to, MAX_RECENT,
    },
    search::{get_backlinks, get_page_tags, search_by_tag, search_workspace, set_page_tags},
    settings::{load_settings, save_settings, EditorSettings, Settings},
    workspace::{
        create_notebook, create_page, create_section, create_workspace, delete_notebook,
        delete_page, delete_section, import_markdown_files, load_workspace, read_page, rename_page,
        save_page, slugify, PageInfo, Workspace,
    },
};
use rune::{
    App, AppSpec, ColorScheme, El, FileDialogOptions, Key, KeyEvent, LiveRegion, MenuItem,
    Shortcut, TextEdit, Tx,
};
use rune_kit::code_editor::CodeEditor;

use model::{
    accept_wiki_suggestion, apply_format, collect_page_names, decode_wiki_url,
    find_page_by_location, find_page_by_name, find_wiki_trigger, quick_pages, quick_results,
    wiki_suggestions, FormatKind, PageTarget, QuickPage, NOTEBOOK_COLORS,
};
use theme::{
    apply_mode, apply_preset, normalize_color_input, reset_theme, set_custom_field, ColorField,
    ResolvedTheme,
};

pub use view::view;

// ---------------------------------------------------------------------------------------------
// Overlay / dialog state
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMode {
    Edit,
    Preview,
    Source,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteTarget {
    Notebook {
        name: String,
    },
    Section {
        notebook: String,
        section: String,
    },
    Page {
        notebook: String,
        section: String,
        filename: String,
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Theme,
    Editor,
    Git,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsField {
    Theme(ColorField),
    GitRemote,
    GitCloneUrl,
    GitCommitMessage,
    GitSshKey,
    GitGpgKey,
    CredUser,
    CredToken,
    EditorFontFamily,
    EditorFontSize,
    EditorMonoFamily,
    EditorAutoSaveDelay,
    EditorTabSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredAuthKind {
    Ssh,
    Token,
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub tab: SettingsTab,
    pub theme_fields: [TextEdit; 6],
    pub git_remote: TextEdit,
    pub git_clone_url: TextEdit,
    pub git_commit_message: TextEdit,
    pub git_ssh_key: TextEdit,
    pub git_gpg_key: TextEdit,
    pub cred_user: TextEdit,
    pub cred_token: TextEdit,
    pub editor_font_family: TextEdit,
    pub editor_font_size: TextEdit,
    pub editor_mono_family: TextEdit,
    pub editor_auto_save_delay: TextEdit,
    pub editor_tab_size: TextEdit,
    pub git_status: GitStatus,
    pub git_message: Option<(bool, String)>,
    pub git_busy: bool,
    pub has_stored_user: bool,
    pub has_stored_token: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMode {
    Content,
    Tags,
}

#[derive(Clone, Debug)]
pub struct SearchState {
    pub mode: SearchMode,
    pub query: TextEdit,
    pub content_results: Vec<fosspad_lib::SearchResult>,
    pub tag_results: Vec<fosspad_lib::TagSearchResult>,
    pub error: Option<String>,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            mode: SearchMode::Content,
            query: TextEdit::default(),
            content_results: Vec::new(),
            tag_results: Vec::new(),
            error: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct QuickState {
    pub query: TextEdit,
    pub selected: usize,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    None,
    NewNotebook,
    NewSection,
    NewPage,
    RenamePage {
        notebook: String,
        section: String,
        filename: String,
    },
    ConfirmDelete(DeleteTarget),
    Settings(Box<SettingsState>),
    Search(SearchState),
    QuickSwitcher(QuickState),
    ConfirmClearCredentials(Box<SettingsState>),
    About,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub ok: bool,
}

// ---------------------------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------------------------

pub struct State {
    pub workspace: Option<Workspace>,
    pub recent: Vec<String>,
    pub recent_dir: Option<PathBuf>,
    pub settings: Settings,

    pub active_notebook: Option<String>,
    pub active_section: Option<String>,
    pub active_page: Option<PageInfo>,

    pub page_filter: TextEdit,
    pub welcome_path: TextEdit,
    pub welcome_error: Option<String>,
    pub welcome_offer_create: bool,

    pub editor_mode: EditorMode,
    pub body_edit: TextEdit,
    pub source_edit: TextEdit,
    pub fm_prefix: String,
    pub page_raw: String,
    pub dirty: bool,
    pub loading_page: bool,
    pub last_edit: Option<f64>,

    pub page_tags: Vec<String>,
    pub tag_draft: TextEdit,
    pub tag_add_open: bool,
    pub backlinks: Vec<fosspad_lib::SearchResult>,
    pub backlinks_open: bool,

    pub wiki_suggestions: Vec<String>,
    pub wiki_index: usize,
    pub wiki_trigger_start: Option<usize>,
    pub wiki_sig: Option<String>,
    pub wiki_dismissed: Option<String>,

    pub overlay: Overlay,
    pub dialog_text: TextEdit,
    pub dialog_error: Option<String>,
    pub dialog_notebook_color: String,
    pub fallback_edit: TextEdit,

    pub toasts: Vec<Toast>,
    pub next_toast_id: u64,
    pub clock: f64,
    pub auto_push_due: Option<f64>,
    pub close_banner: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let recent = load_recent();
        Self {
            workspace: None,
            recent,
            recent_dir: None,
            settings: fosspad_lib::settings::default_settings(),
            active_notebook: None,
            active_section: None,
            active_page: None,
            page_filter: TextEdit::default(),
            welcome_path: TextEdit::default(),
            welcome_error: None,
            welcome_offer_create: false,
            editor_mode: EditorMode::Edit,
            body_edit: TextEdit::default(),
            source_edit: TextEdit::default(),
            fm_prefix: String::new(),
            page_raw: String::new(),
            dirty: false,
            loading_page: false,
            last_edit: None,
            page_tags: Vec::new(),
            tag_draft: TextEdit::default(),
            tag_add_open: false,
            backlinks: Vec::new(),
            backlinks_open: true,
            wiki_suggestions: Vec::new(),
            wiki_index: 0,
            wiki_trigger_start: None,
            wiki_sig: None,
            wiki_dismissed: None,
            overlay: Overlay::None,
            dialog_text: TextEdit::default(),
            dialog_error: None,
            dialog_notebook_color: NOTEBOOK_COLORS[0].to_string(),
            fallback_edit: TextEdit::default(),
            toasts: Vec::new(),
            next_toast_id: 1,
            clock: 0.0,
            auto_push_due: None,
            close_banner: None,
        }
    }
}

impl State {
    pub fn with_recent_dir(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let recent = load_recent_from(&dir);
        Self {
            recent,
            recent_dir: Some(dir),
            ..Self::default()
        }
    }

    /// Reload the recent list from the configured source.
    pub fn reload_recent(&mut self) {
        self.recent = match &self.recent_dir {
            Some(dir) => load_recent_from(dir),
            None => load_recent(),
        };
    }

    fn record_recent(&mut self, path: &str) {
        self.recent = add_recent_entry(&self.recent, path, MAX_RECENT);
        let result = match &self.recent_dir {
            Some(dir) => save_recent_to(dir, &self.recent),
            None => save_recent(&self.recent),
        };
        let _ = result;
    }

    pub fn resolved_theme(&self) -> ResolvedTheme {
        ResolvedTheme::from_settings(&self.settings.theme)
    }

    pub fn toast(&mut self, text: impl Into<String>, ok: bool) {
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toasts.push(Toast {
            id,
            text: text.into(),
            ok,
        });
        if self.toasts.len() > 4 {
            let drop = self.toasts.len() - 4;
            self.toasts.drain(0..drop);
        }
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|t| t.id != id);
    }

    /// Apply editor font families and the resolved appearance to the window.
    pub fn apply_presentation(&self, tx: &mut Tx) {
        let quote = |name: &str, tail: &str| {
            let escapes = name.bytes().filter(|&b| matches!(b, b'\\' | b'"')).count();
            let mut out = String::with_capacity(name.len() + escapes + 2 + tail.len());
            out.push('"');
            for ch in name.chars() {
                if matches!(ch, '\\' | '"') {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('"');
            out.push_str(tail);
            out
        };
        let sans = match self.settings.editor.font_family.as_deref() {
            Some(name) if !name.trim().is_empty() => quote(name.trim(), ", Inter"),
            _ => "Inter".into(),
        };
        let mono = match self.settings.editor.mono_font_family.as_deref() {
            Some(name) if !name.trim().is_empty() => quote(name.trim(), ", ui-monospace"),
            _ => "ui-monospace".into(),
        };
        tx.set_font_families(sans, mono);
        let resolved = self.resolved_theme();
        tx.set_color_scheme(if resolved.dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        });
    }

    // -----------------------------------------------------------------------------------------
    // Workspace lifecycle
    // -----------------------------------------------------------------------------------------

    pub fn welcome_submit(&mut self, tx: &mut Tx) {
        let raw = self.welcome_path.text.trim().to_string();
        if raw.is_empty() {
            self.welcome_error = Some("Please enter a workspace path.".into());
            self.welcome_offer_create = false;
            return;
        }
        match load_workspace(&raw) {
            Ok(ws) => self.install_workspace(ws, tx),
            Err(err) => {
                self.welcome_offer_create = err.contains("does not exist");
                self.welcome_error = Some(err);
            }
        }
    }

    pub fn welcome_create(&mut self, tx: &mut Tx) {
        let raw = self.welcome_path.text.trim().to_string();
        if raw.is_empty() {
            self.welcome_error = Some("Please enter a workspace path.".into());
            return;
        }
        match create_workspace(&raw) {
            Ok(ws) => self.install_workspace(ws, tx),
            Err(err) => {
                self.welcome_error = Some(err);
                self.welcome_offer_create = false;
            }
        }
    }

    pub fn open_workspace_path(&mut self, raw: &str, tx: &mut Tx) -> bool {
        match load_workspace(raw) {
            Ok(ws) => {
                self.install_workspace(ws, tx);
                true
            }
            Err(err) => {
                if self.workspace.is_none() {
                    self.welcome_error = Some(err);
                } else {
                    self.toast(err, false);
                }
                false
            }
        }
    }

    pub fn create_workspace_path(&mut self, raw: &str, tx: &mut Tx) -> bool {
        match create_workspace(raw) {
            Ok(ws) => {
                self.install_workspace(ws, tx);
                true
            }
            Err(err) => {
                self.welcome_error = Some(err);
                false
            }
        }
    }

    fn install_workspace(&mut self, ws: Workspace, tx: &mut Tx) {
        self.workspace = Some(ws);
        self.settings = load_settings(&self.workspace.as_ref().unwrap().path)
            .unwrap_or_else(|_| fosspad_lib::settings::default_settings());
        self.welcome_error = None;
        self.welcome_offer_create = false;
        self.welcome_path.replace_text("");
        self.overlay = Overlay::None;
        self.toasts.clear();
        self.active_notebook = None;
        self.active_section = None;
        self.active_page = None;
        self.page_filter.replace_text("");
        let path = self.workspace.as_ref().unwrap().path.clone();
        self.record_recent(&path);
        self.auto_push_due = if self.settings.git.auto_push_enabled {
            Some(self.clock + f64::from(self.settings.git.auto_push_interval_minutes.max(1)) * 60.0)
        } else {
            None
        };
        self.apply_presentation(tx);
        self.select_first_available(tx);
    }

    pub fn close_workspace(&mut self, tx: &mut Tx) {
        self.flush_save(tx);
        self.workspace = None;
        self.overlay = Overlay::None;
        self.active_notebook = None;
        self.active_section = None;
        self.active_page = None;
        self.body_edit.replace_text("");
        self.source_edit.replace_text("");
        self.fm_prefix.clear();
        self.page_raw.clear();
        self.page_tags.clear();
        self.backlinks.clear();
        self.dirty = false;
        self.last_edit = None;
        self.wiki_suggestions.clear();
        tx.set_document_edited(false);
        tx.set_represented_file(None);
    }

    pub fn workspace_path(&self) -> Option<String> {
        self.workspace.as_ref().map(|w| w.path.clone())
    }

    fn select_first_available(&mut self, tx: &mut Tx) {
        let selection = self.workspace.as_ref().and_then(|ws| {
            let nb = ws.notebooks.first()?;
            let sec = nb.sections.first()?;
            let page = sec.pages.first().cloned();
            Some((nb.name.clone(), sec.name.clone(), page))
        });
        match selection {
            Some((nb, sec, page)) => {
                self.active_notebook = Some(nb);
                self.active_section = Some(sec);
                self.active_page = page;
                self.load_active_page(tx);
            }
            None => {
                self.active_notebook = None;
                self.active_section = None;
                self.active_page = None;
                self.clear_loaded_page(tx);
            }
        }
    }

    fn clear_loaded_page(&mut self, tx: &mut Tx) {
        self.body_edit.replace_text("");
        self.source_edit.replace_text("");
        self.fm_prefix.clear();
        self.page_raw.clear();
        self.page_tags.clear();
        self.backlinks.clear();
        self.dirty = false;
        self.last_edit = None;
        self.wiki_suggestions.clear();
        tx.set_document_edited(false);
        tx.set_represented_file(None);
    }

    pub fn refresh_workspace(&mut self) -> bool {
        let Some(path) = self.workspace.as_ref().map(|w| w.path.clone()) else {
            return false;
        };
        match load_workspace(&path) {
            Ok(ws) => {
                self.workspace = Some(ws);
                true
            }
            Err(err) => {
                self.toast(err, false);
                false
            }
        }
    }

    /// Keep active selections valid after a workspace mutation.
    pub fn normalize_selection(&mut self, tx: &mut Tx) {
        let Some(ws) = self.workspace.as_ref() else {
            self.active_notebook = None;
            self.active_section = None;
            self.active_page = None;
            return;
        };
        if self
            .active_notebook
            .as_ref()
            .is_none_or(|n| !ws.notebooks.iter().any(|nb| &nb.name == n))
        {
            self.active_notebook = ws.notebooks.first().map(|n| n.name.clone());
            self.active_section = None;
            self.active_page = None;
        }
        let Some(nb) = self
            .active_notebook
            .as_ref()
            .and_then(|n| ws.notebooks.iter().find(|nb| &nb.name == n))
        else {
            self.active_section = None;
            self.active_page = None;
            self.clear_loaded_page(tx);
            return;
        };
        if self
            .active_section
            .as_ref()
            .is_none_or(|s| !nb.sections.iter().any(|sec| &sec.name == s))
        {
            self.active_section = nb.sections.first().map(|sec| sec.name.clone());
            self.active_page = None;
        }
        let Some(sec) = self
            .active_section
            .as_ref()
            .and_then(|s| nb.sections.iter().find(|sec| &sec.name == s))
        else {
            self.active_page = None;
            self.clear_loaded_page(tx);
            return;
        };
        let current_valid = self
            .active_page
            .as_ref()
            .is_some_and(|p| sec.pages.iter().any(|p2| p2.filename == p.filename));
        if !current_valid {
            let previous = self.active_page.as_ref().map(|p| p.filename.clone());
            self.active_page = sec.pages.first().cloned();
            if self.active_page.as_ref().map(|p| &p.filename) != previous.as_ref() {
                self.load_active_page(tx);
            }
        }
    }

    /// Re-resolve active page after refresh; if the location changed, reload its content.
    fn reload_if_active_page_changed(
        &mut self,
        old: Option<(String, String, String)>,
        tx: &mut Tx,
    ) {
        let now = self.active_location();
        if old != now {
            self.normalize_selection(tx);
            self.load_active_page(tx);
        } else {
            self.normalize_selection(tx);
        }
    }

    fn active_location(&self) -> Option<(String, String, String)> {
        Some((
            self.active_notebook.clone()?,
            self.active_section.clone()?,
            self.active_page.as_ref()?.filename.clone(),
        ))
    }

    pub fn notebook_folder(&self) -> Option<String> {
        self.active_notebook.as_ref().map(|n| slugify(n))
    }

    pub fn select_notebook(&mut self, name: &str, tx: &mut Tx) {
        self.flush_save(tx);
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let Some(nb) = ws.notebooks.iter().find(|nb| nb.name == name) else {
            return;
        };
        self.active_notebook = Some(nb.name.clone());
        self.active_section = nb.sections.first().map(|s| s.name.clone());
        self.active_page = nb.sections.first().and_then(|s| s.pages.first().cloned());
        self.load_active_page(tx);
    }

    pub fn select_section(&mut self, notebook: &str, section: &str, tx: &mut Tx) {
        self.flush_save(tx);
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let Some(nb) = ws.notebooks.iter().find(|nb| nb.name == notebook) else {
            return;
        };
        let Some(sec) = nb.sections.iter().find(|s| s.name == section) else {
            return;
        };
        self.active_notebook = Some(nb.name.clone());
        self.active_section = Some(sec.name.clone());
        self.active_page = sec.pages.first().cloned();
        self.load_active_page(tx);
    }

    pub fn select_page(&mut self, notebook: &str, section: &str, filename: &str, tx: &mut Tx) {
        self.flush_save(tx);
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let Some(nb) = ws.notebooks.iter().find(|nb| nb.name == notebook) else {
            return;
        };
        let Some(sec) = nb.sections.iter().find(|s| s.name == section) else {
            return;
        };
        let Some(page) = sec.pages.iter().find(|p| p.filename == filename) else {
            return;
        };
        self.active_notebook = Some(nb.name.clone());
        self.active_section = Some(sec.name.clone());
        self.active_page = Some(page.clone());
        self.load_active_page(tx);
    }

    pub fn navigate_target(&mut self, target: &PageTarget, tx: &mut Tx) {
        self.overlay = Overlay::None;
        self.select_page(&target.notebook_name, &target.section, &target.filename, tx);
    }

    pub fn navigate_quick(&mut self, page: &QuickPage, tx: &mut Tx) {
        self.overlay = Overlay::None;
        self.select_page(&page.notebook, &page.section, &page.filename, tx);
    }

    pub fn navigate_location(
        &mut self,
        notebook_folder: &str,
        section: &str,
        filename: &str,
        tx: &mut Tx,
    ) {
        let target = self
            .workspace
            .as_ref()
            .and_then(|ws| find_page_by_location(ws, notebook_folder, section, filename));
        match target {
            Some(target) => self.navigate_target(&target, tx),
            None => self.toast("Page no longer exists", false),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Pages, editor, autosave
    // -----------------------------------------------------------------------------------------

    pub fn load_active_page(&mut self, tx: &mut Tx) {
        let Some(page) = self.active_page.clone() else {
            self.clear_loaded_page(tx);
            return;
        };
        let (Some(ws_path), Some(nb), Some(sec)) = (
            self.workspace.as_ref().map(|ws| ws.path.clone()),
            self.active_notebook.clone(),
            self.active_section.clone(),
        ) else {
            return;
        };
        let folder = slugify(&nb);
        self.loading_page = true;
        match read_page(&ws_path, &folder, &sec, &page.filename) {
            Ok(raw) => {
                let doc = split_document(&raw);
                self.fm_prefix = doc.prefix;
                self.body_edit.replace_text(doc.body);
                self.body_edit.anchor = 0;
                self.body_edit.focus = 0;
                self.source_edit.replace_text(&raw);
                self.page_raw = raw;
                self.dirty = false;
                self.last_edit = None;
                self.page_tags =
                    get_page_tags(&ws_path, &folder, &sec, &page.filename).unwrap_or_default();
                self.backlinks = get_backlinks(&ws_path, &page.name).unwrap_or_default();
                self.clear_wiki_state();
                self.tag_draft.replace_text("");
                self.tag_add_open = false;
                let path = Path::new(&ws_path)
                    .join(&folder)
                    .join(&sec)
                    .join(&page.filename);
                tx.set_represented_file(Some(path));
                tx.set_document_edited(false);
            }
            Err(err) => {
                self.toast(format!("Failed to open page: {err}"), false);
            }
        }
        self.loading_page = false;
        let _ = tx;
    }

    /// Content currently shown in the editor/preview.
    pub fn current_markdown(&self) -> String {
        match self.editor_mode {
            EditorMode::Source => self.source_edit.text.clone(),
            EditorMode::Edit | EditorMode::Preview => {
                join_frontmatter(&self.fm_prefix, &self.body_edit.text)
            }
        }
    }

    /// Editable Markdown body with front matter stripped, for rendered preview.
    pub fn preview_markdown(&self) -> String {
        match self.editor_mode {
            EditorMode::Source => split_document(&self.source_edit.text).body,
            EditorMode::Edit | EditorMode::Preview => self.body_edit.text.clone(),
        }
    }

    pub fn body_changed(&mut self, tx: &mut Tx) {
        self.mark_dirty(tx);
        self.update_wiki_state();
    }

    pub fn source_changed(&mut self, tx: &mut Tx) {
        self.mark_dirty(tx);
    }

    fn mark_dirty(&mut self, tx: &mut Tx) {
        self.dirty = true;
        self.last_edit = Some(self.clock);
        tx.set_document_edited(true);
    }

    pub fn save_active(&mut self, tx: &mut Tx) -> bool {
        let (Some(ws), Some(nb), Some(sec), Some(page)) = (
            self.workspace.as_ref(),
            self.active_notebook.clone(),
            self.active_section.clone(),
            self.active_page.clone(),
        ) else {
            return false;
        };
        let folder = slugify(&nb);
        let content = match self.editor_mode {
            EditorMode::Source => self.source_edit.text.clone(),
            EditorMode::Edit | EditorMode::Preview => {
                join_frontmatter(&self.fm_prefix, &self.body_edit.text)
            }
        };
        match save_page(&ws.path, &folder, &sec, &page.filename, &content) {
            Ok(()) => {
                self.page_raw = content.clone();
                if self.editor_mode == EditorMode::Source {
                    let doc = split_document(&content);
                    self.fm_prefix = doc.prefix;
                    self.body_edit.replace_text(doc.body);
                    self.body_edit.anchor = 0;
                    self.body_edit.focus = 0;
                } else {
                    self.source_edit.replace_text(&content);
                }
                self.dirty = false;
                self.last_edit = None;
                tx.set_document_edited(false);
                true
            }
            Err(err) => {
                self.toast(format!("Failed to save page: {err}"), false);
                false
            }
        }
    }

    /// Save without showing a toast, used before navigation and mutations.
    pub fn flush_save(&mut self, tx: &mut Tx) {
        if self.dirty && self.workspace.is_some() && self.active_page.is_some() {
            self.save_active(tx);
        }
    }

    pub fn save_command(&mut self, tx: &mut Tx) {
        if self.save_active(tx) {
            self.toast("Saved", true);
            tx.announce("Page saved", LiveRegion::Polite);
        }
    }

    pub fn set_editor_mode(&mut self, mode: EditorMode, tx: &mut Tx) {
        if self.editor_mode == mode {
            return;
        }
        match mode {
            EditorMode::Source => {
                // Snapshot current body + prefix into the raw source buffer.
                self.source_edit
                    .replace_text(join_frontmatter(&self.fm_prefix, &self.body_edit.text));
                self.source_edit.anchor = 0;
                self.source_edit.focus = 0;
                self.clear_wiki_state();
            }
            EditorMode::Edit | EditorMode::Preview => {
                if self.editor_mode == EditorMode::Source {
                    let raw = self.source_edit.text.clone();
                    let doc = split_document(&raw);
                    self.fm_prefix = doc.prefix;
                    self.body_edit.replace_text(doc.body);
                    self.body_edit.anchor = 0;
                    self.body_edit.focus = 0;
                    self.page_raw = raw;
                    self.clear_wiki_state();
                }
            }
        }
        self.editor_mode = mode;
        tx.set_document_edited(self.dirty);
    }

    pub fn format_selection(&mut self, kind: FormatKind, tx: &mut Tx) {
        if self.editor_mode != EditorMode::Edit || self.active_page.is_none() {
            return;
        }
        let text = self.body_edit.text.clone();
        let (next, anchor, focus) =
            apply_format(&text, self.body_edit.anchor, self.body_edit.focus, kind);
        self.body_edit.replace_text(next);
        self.body_edit.set_selection(anchor, focus);
        self.body_edit.focused = true;
        self.body_changed(tx);
    }

    // -----------------------------------------------------------------------------------------
    // Wiki-links / autocomplete
    // -----------------------------------------------------------------------------------------

    fn clear_wiki_state(&mut self) {
        self.wiki_suggestions.clear();
        self.wiki_index = 0;
        self.wiki_trigger_start = None;
        self.wiki_sig = None;
        self.wiki_dismissed = None;
    }

    pub fn update_wiki_state(&mut self) {
        if self.editor_mode != EditorMode::Edit {
            self.wiki_suggestions.clear();
            self.wiki_trigger_start = None;
            self.wiki_sig = None;
            return;
        }
        let Some((start, _query_start, query)) =
            find_wiki_trigger(&self.body_edit.text, self.body_edit.focus)
        else {
            self.wiki_suggestions.clear();
            self.wiki_trigger_start = None;
            self.wiki_sig = None;
            return;
        };
        let sig = format!("{start}:{query}");
        if self.wiki_dismissed.as_deref() == Some(sig.as_str()) {
            self.wiki_suggestions.clear();
            self.wiki_trigger_start = Some(start);
            self.wiki_sig = Some(sig);
            return;
        }
        if self.wiki_sig.as_deref() != Some(sig.as_str()) {
            self.wiki_index = 0;
            self.wiki_sig = Some(sig.clone());
        }
        if self.wiki_dismissed.is_some() && self.wiki_dismissed.as_deref() != Some(sig.as_str()) {
            self.wiki_dismissed = None;
        }
        let names = self
            .workspace
            .as_ref()
            .map(collect_page_names)
            .unwrap_or_default();
        self.wiki_suggestions = wiki_suggestions(&names, &query);
        self.wiki_trigger_start = Some(start);
        if self.wiki_index >= self.wiki_suggestions.len() {
            self.wiki_index = 0;
        }
    }

    pub fn accept_wiki_index(&mut self, index: usize, tx: &mut Tx) -> bool {
        let Some(name) = self.wiki_suggestions.get(index).cloned() else {
            return false;
        };
        let Some(start) = self.wiki_trigger_start else {
            return false;
        };
        let mut text = self.body_edit.text.clone();
        let caret = accept_wiki_suggestion(&mut text, self.body_edit.focus, start, &name);
        self.body_edit.replace_text(text);
        self.body_edit.set_caret(caret);
        self.clear_wiki_state();
        self.mark_dirty(tx);
        true
    }

    pub fn editor_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if self.wiki_suggestions.is_empty() {
            return false;
        }
        match ev.key {
            Key::Down if ev.mods.is_empty() => {
                self.wiki_index = (self.wiki_index + 1) % self.wiki_suggestions.len();
                true
            }
            Key::Up if ev.mods.is_empty() => {
                self.wiki_index = (self.wiki_index + self.wiki_suggestions.len() - 1)
                    % self.wiki_suggestions.len();
                true
            }
            Key::Enter | Key::Tab if ev.mods.is_empty() => {
                let index = self.wiki_index;
                self.accept_wiki_index(index, tx)
            }
            Key::Escape if ev.mods.is_empty() => {
                if let Some(sig) = self.wiki_sig.clone() {
                    self.wiki_dismissed = Some(sig);
                }
                self.wiki_suggestions.clear();
                true
            }
            _ => false,
        }
    }

    pub fn handle_link(&mut self, url: &str, tx: &mut Tx) {
        if let Some(target_name) = decode_wiki_url(url) {
            let target = self
                .workspace
                .as_ref()
                .and_then(|ws| find_page_by_name(ws, &target_name));
            match target {
                Some(target) => {
                    self.navigate_target(&target, tx);
                }
                None => self.toast(format!("Page not found: {target_name}"), false),
            }
            return;
        }
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
            let _ = tx.open_url(url);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Tags
    // -----------------------------------------------------------------------------------------

    pub fn toggle_tag_add(&mut self) {
        self.tag_add_open = !self.tag_add_open;
        if !self.tag_add_open {
            self.tag_draft.replace_text("");
        }
    }

    pub fn commit_tag_draft(&mut self, tx: &mut Tx) {
        let raw = self.tag_draft.text.trim().to_string();
        if raw.is_empty() {
            self.tag_add_open = false;
            return;
        }
        let mut changed = false;
        for part in raw.split(',') {
            let tag = part.trim().trim_start_matches('#').to_string();
            if !tag.is_empty() && !self.page_tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                self.page_tags.push(tag);
                changed = true;
            }
        }
        self.tag_draft.replace_text("");
        self.tag_add_open = false;
        if changed {
            self.persist_tags(tx);
        }
    }

    pub fn remove_tag(&mut self, tag: &str, tx: &mut Tx) {
        let before = self.page_tags.len();
        self.page_tags.retain(|t| !t.eq_ignore_ascii_case(tag));
        if self.page_tags.len() != before {
            self.persist_tags(tx);
        }
    }

    pub fn persist_tags(&mut self, tx: &mut Tx) {
        let (Some(ws_path), Some(nb), Some(sec), Some(page)) = (
            self.workspace.as_ref().map(|ws| ws.path.clone()),
            self.active_notebook.clone(),
            self.active_section.clone(),
            self.active_page.clone(),
        ) else {
            return;
        };
        let folder = slugify(&nb);
        self.flush_save(tx);
        if let Err(err) = set_page_tags(&ws_path, &folder, &sec, &page.filename, &self.page_tags) {
            self.toast(format!("Failed to save tags: {err}"), false);
            return;
        }
        match read_page(&ws_path, &folder, &sec, &page.filename) {
            Ok(raw) => {
                let doc = split_document(&raw);
                self.fm_prefix = doc.prefix;
                self.body_edit.replace_text(doc.body);
                self.source_edit.replace_text(&raw);
                self.page_raw = raw;
                self.dirty = false;
                tx.set_document_edited(false);
            }
            Err(err) => {
                self.toast(format!("Failed to reload page: {err}"), false);
                return;
            }
        }
        self.page_tags = get_page_tags(&ws_path, &folder, &sec, &page.filename).unwrap_or_default();
        self.update_wiki_state();
        self.toast("Tags updated", true);
    }

    // -----------------------------------------------------------------------------------------
    // Dialogs / CRUD
    // -----------------------------------------------------------------------------------------

    pub fn selected_overlay_edit(&mut self) -> &mut TextEdit {
        &mut self.dialog_text
    }

    fn open_dialog(&mut self, overlay: Overlay, initial: &str) {
        self.dialog_text.replace_text(initial);
        self.dialog_error = None;
        self.overlay = overlay;
    }

    pub fn open_new_notebook(&mut self) {
        self.dialog_notebook_color = NOTEBOOK_COLORS[0].to_string();
        self.open_dialog(Overlay::NewNotebook, "");
    }

    pub fn open_new_section(&mut self) {
        if self.active_notebook.is_none() {
            self.toast("Open a notebook first", false);
            return;
        }
        self.open_dialog(Overlay::NewSection, "");
    }

    pub fn open_new_page(&mut self) {
        if self.active_notebook.is_none() || self.active_section.is_none() {
            self.toast("Select a notebook and section first", false);
            return;
        }
        self.open_dialog(Overlay::NewPage, "");
    }

    pub fn open_rename_page(&mut self) {
        let (Some(nb), Some(sec), Some(page)) = (
            self.active_notebook.clone(),
            self.active_section.clone(),
            self.active_page.clone(),
        ) else {
            return;
        };
        let name = page.name.clone();
        self.open_dialog(
            Overlay::RenamePage {
                notebook: nb,
                section: sec,
                filename: page.filename,
            },
            &name,
        );
    }

    /// Select a specific page and immediately open its rename dialog.
    pub fn open_rename_page_at(
        &mut self,
        notebook: &str,
        section: &str,
        filename: &str,
        tx: &mut Tx,
    ) {
        self.select_page(notebook, section, filename, tx);
        self.open_rename_page();
    }

    pub fn request_delete_notebook(&mut self, name: String) {
        self.overlay = Overlay::ConfirmDelete(DeleteTarget::Notebook { name });
    }

    pub fn request_delete_section(&mut self, notebook: String, section: String) {
        self.overlay = Overlay::ConfirmDelete(DeleteTarget::Section { notebook, section });
    }

    pub fn request_delete_page(
        &mut self,
        notebook: String,
        section: String,
        filename: String,
        name: String,
    ) {
        self.overlay = Overlay::ConfirmDelete(DeleteTarget::Page {
            notebook,
            section,
            filename,
            name,
        });
    }

    pub fn close_overlay(&mut self, tx: &mut Tx) {
        self.overlay = Overlay::None;
        tx.instant();
    }

    pub fn submit_dialog(&mut self, tx: &mut Tx) {
        let overlay = std::mem::replace(&mut self.overlay, Overlay::None);
        match overlay {
            Overlay::NewNotebook => {
                let name = self.dialog_text.text.trim().to_string();
                if name.is_empty() {
                    self.dialog_error = Some("Notebook name is required".into());
                    self.overlay = Overlay::NewNotebook;
                    return;
                }
                let Some(path) = self.workspace_path() else {
                    self.overlay = Overlay::NewNotebook;
                    self.dialog_error = Some("No workspace open".into());
                    return;
                };
                let color = self.dialog_notebook_color.clone();
                match create_notebook(&path, &name, &color) {
                    Ok(_) => {
                        let old = self.active_location();
                        self.refresh_workspace();
                        self.active_notebook = Some(name.clone());
                        self.normalize_selection(tx);
                        self.reload_if_active_page_changed(old, tx);
                        self.toast(format!("Created notebook {name}"), true);
                    }
                    Err(err) => {
                        self.overlay = Overlay::NewNotebook;
                        self.dialog_error = Some(err);
                    }
                }
            }
            Overlay::NewSection => {
                let name = self.dialog_text.text.trim().to_string();
                if name.is_empty() {
                    self.dialog_error = Some("Section name is required".into());
                    self.overlay = Overlay::NewSection;
                    return;
                }
                let (Some(path), Some(nb)) = (self.workspace_path(), self.active_notebook.clone())
                else {
                    self.overlay = Overlay::NewSection;
                    self.dialog_error = Some("Open a notebook first".into());
                    return;
                };
                let folder = slugify(&nb);
                match create_section(&path, &folder, &name) {
                    Ok(_) => {
                        let old = self.active_location();
                        self.refresh_workspace();
                        self.active_section = Some(name.clone());
                        self.normalize_selection(tx);
                        self.reload_if_active_page_changed(old, tx);
                        self.toast(format!("Created section {name}"), true);
                    }
                    Err(err) => {
                        self.overlay = Overlay::NewSection;
                        self.dialog_error = Some(err);
                    }
                }
            }
            Overlay::NewPage => {
                let name = self.dialog_text.text.trim().to_string();
                if name.is_empty() {
                    self.dialog_error = Some("Page name is required".into());
                    self.overlay = Overlay::NewPage;
                    return;
                }
                let (Some(path), Some(nb), Some(sec)) = (
                    self.workspace_path(),
                    self.active_notebook.clone(),
                    self.active_section.clone(),
                ) else {
                    self.overlay = Overlay::NewPage;
                    self.dialog_error = Some("Select a section first".into());
                    return;
                };
                let folder = slugify(&nb);
                match create_page(&path, &folder, &sec, &name) {
                    Ok(filename) => {
                        self.flush_save(tx);
                        self.refresh_workspace();
                        self.active_page = Some(PageInfo {
                            name: name.clone(),
                            filename: filename.clone(),
                        });
                        self.load_active_page(tx);
                        self.toast(format!("Created page {name}"), true);
                    }
                    Err(err) => {
                        self.overlay = Overlay::NewPage;
                        self.dialog_error = Some(err);
                    }
                }
            }
            Overlay::RenamePage {
                notebook,
                section,
                filename,
            } => {
                let name = self.dialog_text.text.trim().to_string();
                let invalid =
                    name.is_empty() || name.contains(['/', '\\']) || name.ends_with(".md");
                if invalid {
                    self.overlay = Overlay::RenamePage {
                        notebook,
                        section,
                        filename,
                    };
                    self.dialog_error =
                        Some("Enter a page name without path separators or extension".into());
                    return;
                }
                let Some(path) = self.workspace_path() else {
                    return;
                };
                let folder = slugify(&notebook);
                let renaming_active = self.active_location().is_some_and(|(nb, sec, file)| {
                    nb == notebook && sec == section && file == filename
                });
                // Save edits to the current filename before the rename moves the file.
                self.flush_save(tx);
                match rename_page(&path, &folder, &section, &filename, &name) {
                    Ok(new_filename) => {
                        let old = self.active_location();
                        self.refresh_workspace();
                        if renaming_active {
                            self.active_page = Some(PageInfo {
                                name,
                                filename: new_filename,
                            });
                        }
                        self.reload_if_active_page_changed(old, tx);
                        self.toast("Page renamed", true);
                    }
                    Err(err) => {
                        self.overlay = Overlay::RenamePage {
                            notebook,
                            section,
                            filename,
                        };
                        self.dialog_error = Some(err);
                    }
                }
            }
            Overlay::ConfirmDelete(target) => {
                self.flush_save(tx);
                let Some(path) = self.workspace_path() else {
                    return;
                };
                let result = match &target {
                    DeleteTarget::Notebook { name } => {
                        let folder = slugify(name);
                        if self.active_notebook.as_deref() == Some(name.as_str()) {
                            self.active_page = None;
                        }
                        delete_notebook(&path, &folder)
                    }
                    DeleteTarget::Section { notebook, section } => {
                        let folder = slugify(notebook);
                        if self.active_notebook.as_deref() == Some(notebook.as_str())
                            && self.active_section.as_deref() == Some(section.as_str())
                        {
                            self.active_page = None;
                        }
                        delete_section(&path, &folder, section)
                    }
                    DeleteTarget::Page {
                        notebook,
                        section,
                        filename,
                        ..
                    } => {
                        let folder = slugify(notebook);
                        if self.active_location().is_some_and(|(nb, sec, file)| {
                            nb == notebook.as_str()
                                && sec == section.as_str()
                                && file == filename.as_str()
                        }) {
                            self.active_page = None;
                        }
                        delete_page(&path, &folder, section, filename)
                    }
                };
                match result {
                    Ok(()) => {
                        self.refresh_workspace();
                        self.normalize_selection(tx);
                        self.load_active_page(tx);
                        self.toast("Deleted", true);
                    }
                    Err(err) => {
                        self.toast(format!("Delete failed: {err}"), false);
                    }
                }
            }
            Overlay::ConfirmClearCredentials(mut st) => {
                let Some(path) = self.workspace_path() else {
                    return;
                };
                match fosspad_lib::credentials::clear_git_credentials(&path) {
                    Ok(()) => {
                        let summary = load_git_credentials(&path).unwrap_or_default();
                        st.has_stored_user = summary.has_username;
                        st.has_stored_token = summary.has_token;
                        st.git_message = Some((true, "Stored credentials cleared".into()));
                        st.cred_user.replace_text("");
                        st.cred_token.replace_text("");
                        self.settings.git.auth_method = None;
                        self.persist_settings(tx);
                        self.overlay = Overlay::Settings(st);
                        self.toast("Credentials cleared", true);
                    }
                    Err(err) => {
                        self.toast(err, false);
                    }
                }
            }
            Overlay::Settings(st) => {
                self.overlay = Overlay::Settings(st);
            }
            Overlay::Search(st) => {
                self.overlay = Overlay::Search(st);
            }
            Overlay::QuickSwitcher(st) => {
                self.overlay = Overlay::QuickSwitcher(st);
            }
            Overlay::About => {}
            Overlay::None => {}
        }
        tx.instant();
    }

    pub fn browse_workspace(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Open Workspace Folder".into(),
            ..Default::default()
        };
        tx.open_folder(options, |s: &mut State, result, tx| match result {
            Ok(Some(path)) => {
                s.open_workspace_path(&path.to_string_lossy(), tx);
            }
            Ok(None) => {}
            Err(err) => {
                s.welcome_error = Some(format!("Folder dialog failed: {err}"));
            }
        });
    }

    pub fn import_markdown(&mut self, tx: &mut Tx) {
        let (Some(_path), Some(nb), Some(sec)) = (
            self.workspace_path(),
            self.active_notebook.clone(),
            self.active_section.clone(),
        ) else {
            self.toast("Select a section first", false);
            return;
        };
        let options = FileDialogOptions {
            title: "Import Markdown Files".into(),
            ..Default::default()
        }
        .filter("Markdown", &["md", "markdown", "txt"]);
        let folder = slugify(&nb);
        tx.open_files(options, move |s: &mut State, result, tx| match result {
            Ok(Some(paths)) => {
                let Some(ws_path) = s.workspace_path() else {
                    return;
                };
                let paths: Vec<String> = paths
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                match import_markdown_files(&ws_path, &folder, &sec, &paths) {
                    Ok(imported) => {
                        s.refresh_workspace();
                        s.normalize_selection(tx);
                        s.toast(format!("Imported {} file(s)", imported.len()), true);
                    }
                    Err(err) => s.toast(format!("Import failed: {err}"), false),
                }
            }
            Ok(None) => {}
            Err(err) => {
                s.toast(format!("File dialog failed: {err}"), false);
            }
        });
    }

    // -----------------------------------------------------------------------------------------
    // Search and quick switcher
    // -----------------------------------------------------------------------------------------

    pub fn open_search(&mut self, mode: SearchMode) {
        self.overlay = Overlay::Search(SearchState {
            mode,
            ..SearchState::default()
        });
    }

    pub fn search_query_changed(&mut self) {
        let Overlay::Search(st) = &mut self.overlay else {
            return;
        };
        let query = st.query.text.trim().to_string();
        let mode = st.mode;
        st.error = None;
        if query.is_empty() {
            st.content_results.clear();
            st.tag_results.clear();
            return;
        }
        let Some(path) = self.workspace_path() else {
            return;
        };
        match mode {
            SearchMode::Content => match search_workspace(&path, &query) {
                Ok(results) => {
                    if let Overlay::Search(st) = &mut self.overlay {
                        st.content_results = results;
                        st.tag_results.clear();
                    }
                }
                Err(err) => {
                    if let Overlay::Search(st) = &mut self.overlay {
                        st.error = Some(err);
                    }
                }
            },
            SearchMode::Tags => match search_by_tag(&path, &query) {
                Ok(results) => {
                    if let Overlay::Search(st) = &mut self.overlay {
                        st.tag_results = results;
                        st.content_results.clear();
                    }
                }
                Err(err) => {
                    if let Overlay::Search(st) = &mut self.overlay {
                        st.error = Some(err);
                    }
                }
            },
        }
    }

    pub fn set_search_mode(&mut self, mode: SearchMode) {
        let Overlay::Search(st) = &mut self.overlay else {
            return;
        };
        if st.mode == mode {
            return;
        }
        st.mode = mode;
        if let Overlay::Search(st) = &mut self.overlay {
            st.content_results.clear();
            st.tag_results.clear();
            st.error = None;
        }
        self.search_query_changed();
    }

    pub fn open_quick_switcher(&mut self) {
        self.overlay = Overlay::QuickSwitcher(QuickState::default());
    }

    pub fn quick_results_now(&self) -> Vec<QuickPage> {
        let Some(ws) = self.workspace.as_ref() else {
            return Vec::new();
        };
        let query = match &self.overlay {
            Overlay::QuickSwitcher(st) => st.query.text.clone(),
            _ => String::new(),
        };
        let pages = quick_pages(ws);
        quick_results(&pages, &query)
    }

    pub fn quick_query_changed(&mut self) {
        if let Overlay::QuickSwitcher(st) = &mut self.overlay {
            st.selected = 0;
        }
    }

    pub fn quick_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if !matches!(self.overlay, Overlay::QuickSwitcher(_)) {
            return false;
        }
        let results = self.quick_results_now();
        match ev.key {
            Key::Down if ev.mods.is_empty() => {
                if let Overlay::QuickSwitcher(st) = &mut self.overlay {
                    if !results.is_empty() {
                        st.selected = (st.selected + 1).min(results.len() - 1);
                    }
                }
                true
            }
            Key::Up if ev.mods.is_empty() => {
                if let Overlay::QuickSwitcher(st) = &mut self.overlay {
                    st.selected = st.selected.saturating_sub(1);
                }
                true
            }
            Key::Enter if ev.mods.is_empty() => {
                let selected = match &self.overlay {
                    Overlay::QuickSwitcher(st) => st.selected,
                    _ => return false,
                };
                if let Some(page) = results.get(selected).cloned() {
                    self.navigate_quick(&page, tx);
                }
                true
            }
            Key::Escape if ev.mods.is_empty() => {
                self.overlay = Overlay::None;
                tx.instant();
                true
            }
            _ => false,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Settings / theme / editor / git / credentials
    // -----------------------------------------------------------------------------------------

    fn build_settings_state(&mut self) -> SettingsState {
        let resolved = self.resolved_theme();
        let field_edit = |value: &str| {
            let mut edit = TextEdit::default();
            edit.replace_text(value);
            edit
        };
        let theme_fields = [
            field_edit(&resolved.hex.bg_primary),
            field_edit(&resolved.hex.bg_secondary),
            field_edit(&resolved.hex.bg_tertiary),
            field_edit(&resolved.hex.text_primary),
            field_edit(&resolved.hex.text_secondary),
            field_edit(&resolved.hex.accent),
        ];
        let w = self.workspace.as_ref();
        let (git_status, summary) = match w {
            Some(ws) => (
                git_status(&ws.path).unwrap_or_default(),
                load_git_credentials(&ws.path).unwrap_or_else(|_| CredentialsSummary::default()),
            ),
            None => (GitStatus::default(), CredentialsSummary::default()),
        };
        let e = &self.settings.editor;
        SettingsState {
            tab: SettingsTab::Theme,
            theme_fields,
            git_remote: field_edit(self.settings.git.remote_url.as_deref().unwrap_or("")),
            git_clone_url: TextEdit::default(),
            git_commit_message: field_edit("Update notes"),
            git_ssh_key: field_edit(self.settings.git.ssh_key_path.as_deref().unwrap_or("")),
            git_gpg_key: field_edit(self.settings.git.gpg_key_path.as_deref().unwrap_or("")),
            cred_user: TextEdit::default(),
            cred_token: TextEdit::default(),
            editor_font_family: field_edit(e.font_family.as_deref().unwrap_or("")),
            editor_font_size: field_edit(&format!("{}", e.font_size)),
            editor_mono_family: field_edit(e.mono_font_family.as_deref().unwrap_or("")),
            editor_auto_save_delay: field_edit(&e.auto_save_delay_ms.to_string()),
            editor_tab_size: field_edit(&e.tab_size.to_string()),
            git_status,
            git_message: None,
            git_busy: false,
            has_stored_user: summary.has_username,
            has_stored_token: summary.has_token,
        }
    }

    pub fn open_settings(&mut self) {
        if self.workspace.is_none() {
            self.toast("Open a workspace first", false);
            return;
        }
        let st = self.build_settings_state();
        self.overlay = Overlay::Settings(Box::new(st));
    }

    pub fn sync_theme_fields(&mut self) {
        let resolved = self.resolved_theme();
        let values = [
            resolved.hex.bg_primary.clone(),
            resolved.hex.bg_secondary.clone(),
            resolved.hex.bg_tertiary.clone(),
            resolved.hex.text_primary.clone(),
            resolved.hex.text_secondary.clone(),
            resolved.hex.accent.clone(),
        ];
        if let Overlay::Settings(st) | Overlay::ConfirmClearCredentials(st) = &mut self.overlay {
            for (edit, value) in st.theme_fields.iter_mut().zip(values) {
                edit.replace_text(value);
            }
        }
    }

    pub fn settings_field_mut(&mut self, field: SettingsField) -> &mut TextEdit {
        if let Overlay::Settings(st) = &mut self.overlay {
            match field {
                SettingsField::Theme(cf) => {
                    let index = ColorField::ALL.iter().position(|f| *f == cf).unwrap_or(0);
                    &mut st.theme_fields[index]
                }
                SettingsField::GitRemote => &mut st.git_remote,
                SettingsField::GitCloneUrl => &mut st.git_clone_url,
                SettingsField::GitCommitMessage => &mut st.git_commit_message,
                SettingsField::GitSshKey => &mut st.git_ssh_key,
                SettingsField::GitGpgKey => &mut st.git_gpg_key,
                SettingsField::CredUser => &mut st.cred_user,
                SettingsField::CredToken => &mut st.cred_token,
                SettingsField::EditorFontFamily => &mut st.editor_font_family,
                SettingsField::EditorFontSize => &mut st.editor_font_size,
                SettingsField::EditorMonoFamily => &mut st.editor_mono_family,
                SettingsField::EditorAutoSaveDelay => &mut st.editor_auto_save_delay,
                SettingsField::EditorTabSize => &mut st.editor_tab_size,
            }
        } else {
            &mut self.fallback_edit
        }
    }

    pub fn persist_settings(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        if let Err(err) = save_settings(&path, &self.settings) {
            self.toast(format!("Failed to save settings: {err}"), false);
            return;
        }
        self.apply_presentation(tx);
        let enabled = self.settings.git.auto_push_enabled;
        if enabled && self.auto_push_due.is_none() {
            let interval = f64::from(self.settings.git.auto_push_interval_minutes.max(1)) * 60.0;
            self.auto_push_due = Some(self.clock + interval);
        } else if !enabled {
            self.auto_push_due = None;
        }
    }

    pub fn settings_field_changed(&mut self, field: SettingsField, tx: &mut Tx) {
        let Overlay::Settings(_) = &self.overlay else {
            return;
        };
        match field {
            SettingsField::Theme(cf) => {
                let raw = match &self.overlay {
                    Overlay::Settings(st) => {
                        let index = ColorField::ALL.iter().position(|f| *f == cf).unwrap_or(0);
                        st.theme_fields[index].text.clone()
                    }
                    _ => return,
                };
                if let Some(hex) = normalize_color_input(&raw) {
                    set_custom_field(&mut self.settings.theme, cf, &hex);
                    self.persist_settings(tx);
                }
            }
            SettingsField::EditorFontFamily
            | SettingsField::EditorFontSize
            | SettingsField::EditorMonoFamily
            | SettingsField::EditorAutoSaveDelay
            | SettingsField::EditorTabSize => {
                let raw = match &self.overlay {
                    Overlay::Settings(st) => match field {
                        SettingsField::EditorFontFamily => st.editor_font_family.text.clone(),
                        SettingsField::EditorFontSize => st.editor_font_size.text.clone(),
                        SettingsField::EditorMonoFamily => st.editor_mono_family.text.clone(),
                        SettingsField::EditorAutoSaveDelay => {
                            st.editor_auto_save_delay.text.clone()
                        }
                        SettingsField::EditorTabSize => st.editor_tab_size.text.clone(),
                        _ => unreachable!(),
                    },
                    _ => return,
                };
                let trimmed = raw.trim();
                match field {
                    SettingsField::EditorFontFamily => {
                        self.settings.editor.font_family =
                            (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    SettingsField::EditorMonoFamily => {
                        self.settings.editor.mono_font_family =
                            (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    SettingsField::EditorFontSize => {
                        if let Ok(v) = trimmed.parse::<f32>() {
                            self.settings.editor.font_size = v.clamp(8.0, 48.0);
                        }
                    }
                    SettingsField::EditorAutoSaveDelay => {
                        if let Ok(v) = trimmed.parse::<u32>() {
                            self.settings.editor.auto_save_delay_ms = v.clamp(100, 60_000);
                        }
                    }
                    SettingsField::EditorTabSize => {
                        if let Ok(v) = trimmed.parse::<u32>() {
                            self.settings.editor.tab_size = v.clamp(1, 8);
                        }
                    }
                    _ => {}
                }
                self.persist_settings(tx);
            }
            _ => {}
        }
    }

    pub fn settings_set_tab(&mut self, tab: SettingsTab) {
        if let Overlay::Settings(st) = &mut self.overlay {
            st.tab = tab;
        }
    }

    pub fn settings_apply_preset(&mut self, id: &str, tx: &mut Tx) {
        apply_preset(&mut self.settings.theme, id);
        self.sync_theme_fields();
        self.persist_settings(tx);
    }

    pub fn settings_apply_mode(&mut self, mode: &str, tx: &mut Tx) {
        apply_mode(&mut self.settings.theme, mode);
        self.sync_theme_fields();
        self.persist_settings(tx);
    }

    pub fn settings_reset_theme(&mut self, tx: &mut Tx) {
        reset_theme(&mut self.settings.theme);
        self.sync_theme_fields();
        self.persist_settings(tx);
    }

    pub fn settings_toggle_editor_bool(&mut self, which: &str, tx: &mut Tx) {
        match which {
            "line_wrap" => self.settings.editor.line_wrap = !self.settings.editor.line_wrap,
            "auto_save" => self.settings.editor.auto_save = !self.settings.editor.auto_save,
            "show_line_numbers" => {
                self.settings.editor.show_line_numbers = !self.settings.editor.show_line_numbers
            }
            _ => return,
        }
        self.persist_settings(tx);
    }

    pub fn settings_git_auth_is_token(&self) -> bool {
        self.settings.git.auth_method.as_deref() == Some("token")
    }

    pub fn settings_set_auth_method(&mut self, kind: CredAuthKind, tx: &mut Tx) {
        let value = match kind {
            CredAuthKind::Ssh => "ssh",
            CredAuthKind::Token => "token",
        };
        self.settings.git.auth_method = Some(value.to_string());
        self.persist_settings(tx);
    }

    pub fn settings_toggle_auto_push(&mut self, tx: &mut Tx) {
        self.settings.git.auto_push_enabled = !self.settings.git.auto_push_enabled;
        if !self.settings.git.auto_push_enabled {
            self.auto_push_due = None;
        }
        self.persist_settings(tx);
        self.git_overlay_message(true, format_auto_push_message(&self.settings.git));
    }

    pub fn settings_set_interval(&mut self, minutes: u32, tx: &mut Tx) {
        self.settings.git.auto_push_interval_minutes = minutes.max(1);
        let enabled = self.settings.git.auto_push_enabled;
        self.auto_push_due = enabled
            .then(|| self.clock + f64::from(self.settings.git.auto_push_interval_minutes) * 60.0);
        self.persist_settings(tx);
        self.git_overlay_message(true, format_auto_push_message(&self.settings.git));
    }

    fn git_overlay_message(&mut self, ok: bool, text: String) {
        let status = self
            .workspace_path()
            .map(|path| git_status(&path).unwrap_or_default());
        if let Overlay::Settings(st) = &mut self.overlay {
            st.git_message = Some((ok, text));
            st.git_busy = false;
            if let Some(status) = status {
                st.git_status = status;
            }
        }
    }

    pub fn settings_refresh_git_status(&mut self) {
        let status = self
            .workspace_path()
            .map(|p| git_status(&p).unwrap_or_default())
            .unwrap_or_default();
        if let Overlay::Settings(st) = &mut self.overlay {
            st.git_status = status;
        }
    }

    pub fn settings_save_git_fields(&mut self, tx: &mut Tx) {
        let Overlay::Settings(st) = &self.overlay else {
            return;
        };
        let remote = st.git_remote.text.trim().to_string();
        let ssh = st.git_ssh_key.text.trim().to_string();
        let gpg = st.git_gpg_key.text.trim().to_string();
        self.settings.git.remote_url = (!remote.is_empty()).then_some(remote);
        self.settings.git.ssh_key_path = (!ssh.is_empty()).then_some(ssh);
        self.settings.git.gpg_key_path = (!gpg.is_empty()).then_some(gpg);
        self.persist_settings(tx);
        self.git_overlay_message(true, "Git settings saved".into());
        self.toast("Git settings saved", true);
    }

    pub fn settings_set_remote(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        let Overlay::Settings(st) = &self.overlay else {
            return;
        };
        let url = st.git_remote.text.trim().to_string();
        if url.is_empty() {
            self.settings.git.remote_url = None;
            self.persist_settings(tx);
            self.git_overlay_message(true, "Remote URL cleared from settings".into());
            return;
        }
        self.settings.git.remote_url = Some(url.clone());
        self.persist_settings(tx);
        let is_repo = git_status(&path).map(|s| s.is_repo).unwrap_or(false);
        if !is_repo {
            self.git_overlay_message(true, "Remote URL saved to settings".into());
            return;
        }
        match git_set_remote(&path, &url) {
            Ok(out) => self.git_overlay_message(
                true,
                if out.is_empty() {
                    "Remote set".into()
                } else {
                    out
                },
            ),
            Err(err) => self.git_overlay_message(false, err),
        }
    }

    pub fn settings_git_init(&mut self) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        match git_init(&path) {
            Ok(out) => self.git_overlay_message(
                true,
                if out.is_empty() {
                    "Initialized repository".into()
                } else {
                    out
                },
            ),
            Err(err) => self.git_overlay_message(false, err),
        }
    }

    pub fn settings_git_clone(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        let Overlay::Settings(st) = &self.overlay else {
            return;
        };
        let url = st.git_clone_url.text.trim().to_string();
        if url.is_empty() {
            self.git_overlay_message(false, "Clone URL is required".into());
            return;
        }
        match git_clone(&url, &path) {
            Ok(out) => {
                self.refresh_workspace();
                self.normalize_selection(tx);
                self.load_active_page(tx);
                self.git_overlay_message(
                    true,
                    if out.is_empty() {
                        "Cloned repository".into()
                    } else {
                        out
                    },
                );
            }
            Err(err) => self.git_overlay_message(false, err),
        }
    }

    pub fn settings_git_commit_push(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        let message = match &self.overlay {
            Overlay::Settings(st) => st.git_commit_message.text.trim().to_string(),
            _ => "Update notes".into(),
        };
        let message = if message.is_empty() {
            "Update".to_string()
        } else {
            message
        };
        self.flush_save(tx);
        self.git_overlay_message_busy(true);
        match git_commit_and_push(&path, &message) {
            Ok(out) => self.git_overlay_message(
                true,
                if out.is_empty() {
                    "Committed and pushed".into()
                } else {
                    out
                },
            ),
            Err(err) => self.git_overlay_message(false, err),
        }
    }

    pub fn settings_git_pull(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        self.flush_save(tx);
        self.git_overlay_message_busy(true);
        match git_pull(&path) {
            Ok(out) => {
                self.git_overlay_message(true, if out.is_empty() { "Pulled".into() } else { out })
            }
            Err(err) => self.git_overlay_message(false, err),
        }
        self.refresh_workspace();
        self.normalize_selection(tx);
        self.load_active_page(tx);
    }

    fn git_overlay_message_busy(&mut self, busy: bool) {
        if let Overlay::Settings(st) = &mut self.overlay {
            st.git_busy = busy;
        }
    }

    pub fn settings_save_credentials(&mut self, tx: &mut Tx) {
        let Some(path) = self.workspace_path() else {
            return;
        };
        let (user, token) = match &self.overlay {
            Overlay::Settings(st) => {
                let u = st.cred_user.text.trim().to_string();
                let t = st.cred_token.text.trim().to_string();
                (u, t)
            }
            _ => return,
        };
        if user.is_empty() && token.is_empty() {
            self.git_overlay_message(false, "Enter a username and/or token".into());
            return;
        }
        let user_opt = (!user.is_empty()).then_some(user);
        let token_opt = (!token.is_empty()).then_some(token);
        match save_git_credentials(&path, user_opt, token_opt) {
            Ok(()) => {
                self.settings.git.auth_method = Some("token".into());
                self.persist_settings(tx);
                let summary = load_git_credentials(&path).unwrap_or_default();
                if let Overlay::Settings(st) = &mut self.overlay {
                    st.has_stored_user = summary.has_username;
                    st.has_stored_token = summary.has_token;
                    st.cred_user.replace_text("");
                    st.cred_token.replace_text("");
                }
                self.git_overlay_message(true, "Credentials saved (encrypted)".into());
                self.toast("Credentials saved", true);
            }
            Err(err) => {
                self.git_overlay_message(false, format!("Failed to save credentials: {err}"))
            }
        }
    }

    pub fn settings_request_clear_credentials(&mut self) {
        let Overlay::Settings(st) = std::mem::replace(&mut self.overlay, Overlay::None) else {
            return;
        };
        self.overlay = Overlay::ConfirmClearCredentials(st);
    }

    pub fn cancel_overlay(&mut self, tx: &mut Tx) {
        // Cancel from clear-credentials confirmation returns to settings.
        if let Overlay::ConfirmClearCredentials(st) =
            std::mem::replace(&mut self.overlay, Overlay::None)
        {
            self.overlay = Overlay::Settings(st);
        }
        self.dialog_error = None;
        tx.instant();
    }

    pub fn search_submit_query(&mut self) {
        self.search_query_changed();
    }

    // -----------------------------------------------------------------------------------------
    // Timers, poll, shortcuts
    // -----------------------------------------------------------------------------------------

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        let mut changed = false;

        // Autosave after the configured idle delay.
        if self.dirty && self.settings.editor.auto_save {
            if let Some(last) = self.last_edit {
                let delay = f64::from(self.settings.editor.auto_save_delay_ms) / 1000.0;
                if now - last >= delay {
                    self.save_active(tx);
                    changed = true;
                } else {
                    tx.wake_after(std::time::Duration::from_secs_f64(
                        (last + delay - now).max(0.0),
                    ));
                }
            }
        }

        // Scheduled auto-push.
        if let Some(due) = self.auto_push_due {
            if self.settings.git.auto_push_enabled {
                if now >= due {
                    let interval =
                        f64::from(self.settings.git.auto_push_interval_minutes.max(1)) * 60.0;
                    self.auto_push_due = Some(now + interval);
                    if let Some(path) = self.workspace_path() {
                        self.flush_save(tx);
                        match git_commit_and_push(&path, "auto-save") {
                            Ok(_) => {
                                self.toast("Auto-pushed changes", true);
                            }
                            Err(err) => {
                                self.close_banner = Some(format!("Auto-push failed: {err}"));
                                self.toast(format!("Auto-push failed: {err}"), false);
                            }
                        }
                        if let Overlay::Settings(st) = &mut self.overlay {
                            st.git_status = git_status(&path).unwrap_or_default();
                        }
                    }
                    changed = true;
                } else {
                    tx.wake_after(std::time::Duration::from_secs_f64((due - now).max(0.0)));
                }
            } else {
                self.auto_push_due = None;
            }
        }
        changed
    }

    pub fn on_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let modifier = ev.mods.ctrl || ev.mods.cmd;
        if modifier {
            if let Key::Command(ch) = ev.key {
                let lower = ch.to_ascii_lowercase();
                if lower == 'p' {
                    if matches!(self.overlay, Overlay::QuickSwitcher(_)) {
                        self.overlay = Overlay::None;
                        tx.instant();
                        return true;
                    }
                    if self.workspace.is_some()
                        && !matches!(self.overlay, Overlay::Settings(_) | Overlay::Search(_))
                    {
                        self.open_quick_switcher();
                        tx.instant();
                        return true;
                    }
                }
                if !matches!(
                    self.overlay,
                    Overlay::Settings(_) | Overlay::Search(_) | Overlay::QuickSwitcher(_)
                ) {
                    match lower {
                        's' => {
                            self.save_command(tx);
                            tx.instant();
                            return true;
                        }
                        'n' => {
                            self.open_new_page();
                            tx.instant();
                            return true;
                        }
                        'o' => {
                            self.browse_workspace(tx);
                            return true;
                        }
                        'f' => {
                            if self.workspace.is_some() {
                                let mode = if ev.mods.shift {
                                    SearchMode::Tags
                                } else {
                                    SearchMode::Content
                                };
                                self.open_search(mode);
                                tx.instant();
                                return true;
                            }
                        }
                        '/' => {
                            if self.workspace.is_some() {
                                self.open_search(SearchMode::Content);
                                tx.instant();
                                return true;
                            }
                        }
                        ',' => {
                            self.open_settings();
                            tx.instant();
                            return true;
                        }
                        'q' => {
                            tx.quit();
                            return true;
                        }
                        _ => {}
                    }
                }
            }
        }
        false
    }

    pub fn menu_search_tags(&mut self, tx: &mut Tx) {
        if self.workspace.is_some() {
            self.open_search(SearchMode::Tags);
            tx.instant();
        }
    }

    pub fn toggle_backlinks(&mut self) {
        self.backlinks_open = !self.backlinks_open;
    }

    pub fn request_clear_all_toasts(&mut self) {
        self.toasts.clear();
    }

    pub fn close_banner_dismiss(&mut self) {
        self.close_banner = None;
    }
}

fn format_auto_push_message(git: &fosspad_lib::GitSettings) -> String {
    if git.auto_push_enabled {
        format!(
            "Auto-push enabled (every {} minutes)",
            git.auto_push_interval_minutes
        )
    } else {
        "Auto-push disabled".to_string()
    }
}

// ---------------------------------------------------------------------------------------------
// Menus, spec, app construction, entry point
// ---------------------------------------------------------------------------------------------

fn with_shortcut(item: MenuItem<State>, accel: &str) -> MenuItem<State> {
    match accel.parse::<Shortcut>() {
        Ok(shortcut) => item.key_equivalent(shortcut),
        Err(_) => item,
    }
}

fn menu_open_workspace(s: &mut State, tx: &mut Tx) {
    s.browse_workspace(tx);
}
fn menu_new_page(s: &mut State, _tx: &mut Tx) {
    s.open_new_page();
}
fn menu_save(s: &mut State, tx: &mut Tx) {
    s.save_command(tx);
}
fn menu_open_quick_switcher(s: &mut State, tx: &mut Tx) {
    if s.workspace.is_some() {
        s.open_quick_switcher();
        tx.instant();
    }
}
fn menu_search(s: &mut State, tx: &mut Tx) {
    if s.workspace.is_some() {
        s.open_search(SearchMode::Content);
        tx.instant();
    }
}
fn menu_tag_search(s: &mut State, tx: &mut Tx) {
    s.menu_search_tags(tx);
}
fn menu_settings(s: &mut State, _tx: &mut Tx) {
    s.open_settings();
}
fn menu_quit(_s: &mut State, tx: &mut Tx) {
    tx.quit();
}
fn menu_edit_mode(s: &mut State, tx: &mut Tx) {
    s.set_editor_mode(EditorMode::Edit, tx);
}
fn menu_preview_mode(s: &mut State, tx: &mut Tx) {
    s.set_editor_mode(EditorMode::Preview, tx);
}
fn menu_source_mode(s: &mut State, tx: &mut Tx) {
    s.set_editor_mode(EditorMode::Source, tx);
}
fn menu_backlinks(s: &mut State, _tx: &mut Tx) {
    s.toggle_backlinks();
}
fn menu_commit_push(s: &mut State, tx: &mut Tx) {
    let path = s.workspace_path();
    let Some(path) = path else { return };
    s.flush_save(tx);
    match git_commit_and_push(&path, "Update notes") {
        Ok(_) => s.toast("Committed and pushed", true),
        Err(err) => s.toast(err, false),
    }
}
fn menu_pull(s: &mut State, tx: &mut Tx) {
    let Some(path) = s.workspace_path() else {
        return;
    };
    s.flush_save(tx);
    match git_pull(&path) {
        Ok(_) => {
            s.toast("Pulled", true);
            s.refresh_workspace();
            s.normalize_selection(tx);
            s.load_active_page(tx);
        }
        Err(err) => s.toast(err, false),
    }
}
fn menu_init_repo(s: &mut State, _tx: &mut Tx) {
    if let Some(path) = s.workspace_path() {
        match git_init(&path) {
            Ok(_) => s.toast("Repository initialized", true),
            Err(err) => s.toast(err, false),
        }
    }
}
fn menu_about(s: &mut State, _tx: &mut Tx) {
    s.overlay = Overlay::About;
}
fn menu_bold(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::Bold, tx);
}
fn menu_italic(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::Italic, tx);
}
fn menu_inline_code(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::InlineCode, tx);
}
fn menu_link(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::Link, tx);
}
fn menu_heading(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::Heading, tx);
}
fn menu_bullet(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::BulletList, tx);
}
fn menu_numbered(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::NumberedList, tx);
}
fn menu_quote(s: &mut State, tx: &mut Tx) {
    s.format_selection(FormatKind::Quote, tx);
}
fn menu_git_settings(s: &mut State, _tx: &mut Tx) {
    s.open_settings();
    if let Overlay::Settings(st) = &mut s.overlay {
        st.tab = SettingsTab::Git;
    }
}

pub fn native_menu_items() -> Vec<MenuItem<State>> {
    vec![
        with_shortcut(
            MenuItem::new("Open Workspace…", menu_open_workspace)
                .id("file-open")
                .menu("File"),
            "mod+o",
        ),
        with_shortcut(
            MenuItem::new("New Page", menu_new_page)
                .id("file-new")
                .menu("File"),
            "mod+n",
        ),
        with_shortcut(
            MenuItem::new("Save", menu_save)
                .id("file-save")
                .menu("File"),
            "mod+s",
        ),
        MenuItem::separator().menu("File"),
        with_shortcut(
            MenuItem::new("Quick Switcher", menu_open_quick_switcher)
                .id("file-quick-switcher")
                .menu("File"),
            "mod+p",
        ),
        with_shortcut(
            MenuItem::new("Search", menu_search)
                .id("edit-find")
                .menu("File"),
            "mod+f",
        ),
        with_shortcut(
            MenuItem::new("Tag Search", menu_tag_search)
                .id("edit-tag-find")
                .menu("File"),
            "mod+shift+f",
        ),
        with_shortcut(
            MenuItem::new("Settings…", menu_settings)
                .id("file-settings")
                .menu("File"),
            "mod+,",
        ),
        MenuItem::separator().menu("File"),
        with_shortcut(
            MenuItem::new("Quit", menu_quit)
                .id("file-quit")
                .menu("File"),
            "mod+q",
        ),
        MenuItem::new("Bold", menu_bold)
            .id("edit-bold")
            .menu("Edit"),
        MenuItem::new("Italic", menu_italic)
            .id("edit-italic")
            .menu("Edit"),
        MenuItem::new("Inline Code", menu_inline_code)
            .id("edit-code")
            .menu("Edit"),
        MenuItem::new("Link", menu_link)
            .id("edit-link")
            .menu("Edit"),
        MenuItem::new("Heading", menu_heading)
            .id("edit-heading")
            .menu("Edit"),
        MenuItem::new("Bullet List", menu_bullet)
            .id("edit-bullet")
            .menu("Edit"),
        MenuItem::new("Numbered List", menu_numbered)
            .id("edit-numbered")
            .menu("Edit"),
        MenuItem::new("Quote", menu_quote)
            .id("edit-quote")
            .menu("Edit"),
        MenuItem::new("Edit Mode", menu_edit_mode)
            .id("view-edit")
            .menu("View"),
        MenuItem::new("Preview", menu_preview_mode)
            .id("view-preview")
            .menu("View"),
        MenuItem::new("Source Mode", menu_source_mode)
            .id("view-source")
            .menu("View"),
        MenuItem::new("Backlinks", menu_backlinks)
            .id("view-backlinks")
            .menu("View"),
        MenuItem::new("Git Settings…", menu_git_settings)
            .id("git-settings")
            .menu("Git"),
        MenuItem::new("Commit & Push", menu_commit_push)
            .id("git-commit")
            .menu("Git"),
        MenuItem::new("Pull", menu_pull).id("git-pull").menu("Git"),
        MenuItem::new("Initialize Repository", menu_init_repo)
            .id("git-init")
            .menu("Git"),
        MenuItem::about("About FOSSPad", menu_about),
    ]
}

pub fn spec() -> AppSpec<State> {
    AppSpec {
        poll: Some(poll),
        on_key: Some(State::on_key),
        min_size: Some((760.0, 520.0)),
        ..AppSpec::new("FOSSPad", (1180.0, 760.0), State::default, view)
    }
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    s.poll(now, tx)
}

pub fn app() -> App<State> {
    let app = App::new(spec()).strict_keys(true).app_menu_title("FOSSPad");
    native_menu_items()
        .into_iter()
        .fold(app, |app, item| app.menu_item(item))
}

pub fn app_with_state(state: State) -> App<State> {
    app().with_state(state)
}

pub fn run() {
    let _ = rune::set_app_icon(include_bytes!("../../app-icon.png"));
    app().run();
}

/// Shared code-editor constructor used by both edit and source mode.
pub(crate) fn code_editor<'a>(
    edit: &TextEdit,
    settings: &EditorSettings,
    kit: &rune_kit::Kit,
    key: &'a str,
    on_edit: impl for<'b> Fn(&'b mut State) -> &'b mut TextEdit + 'static,
    on_change: impl Fn(&mut State, &mut Tx) + 'static,
    on_key: impl Fn(&mut State, &KeyEvent, &mut Tx) -> bool + 'static,
) -> El {
    let style = rune::TextStyle::new(settings.font_size, 400.0).family(rune::Family::Mono);
    CodeEditor::new(edit)
        .key(key)
        .label(key)
        .language("markdown")
        .style(style)
        .line_numbers(settings.show_line_numbers)
        .wrap(settings.line_wrap)
        .wrap_anywhere(settings.line_wrap)
        .tab_width(settings.tab_size.max(1) as usize)
        .on_edit(on_edit)
        .on_change(on_change)
        .on_key(on_key)
        .build(kit)
}
