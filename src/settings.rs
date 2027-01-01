//! Workspace settings persisted in `.notedesk/settings.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, Default)]
pub struct ThemeSettings {
    /// Selected preset (`light`, `dark`, `solarized`, `nord`) or `custom`.
    #[serde(default)]
    pub preset: Option<String>,
    /// Appearance mode (`system`, `light`, `dark`).  Missing means `system`.
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub bg_primary: Option<String>,
    #[serde(default)]
    pub bg_secondary: Option<String>,
    #[serde(default)]
    pub bg_tertiary: Option<String>,
    #[serde(default)]
    pub text_primary: Option<String>,
    #[serde(default)]
    pub text_secondary: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GitSettings {
    #[serde(default)]
    pub auto_push_enabled: bool,
    #[serde(default = "default_auto_push_interval")]
    pub auto_push_interval_minutes: u32,
    #[serde(default)]
    pub remote_url: Option<String>,
    #[serde(default)]
    pub ssh_key_path: Option<String>,
    #[serde(default)]
    pub gpg_key_path: Option<String>,
    #[serde(default)]
    pub auth_method: Option<String>,
}

fn default_auto_push_interval() -> u32 {
    60
}

impl Default for GitSettings {
    fn default() -> Self {
        Self {
            auto_push_enabled: false,
            auto_push_interval_minutes: 60,
            remote_url: None,
            ssh_key_path: None,
            gpg_key_path: None,
            auth_method: None,
        }
    }
}

fn default_font_size() -> f32 {
    15.0
}

fn default_true() -> bool {
    true
}

fn default_autosave_delay() -> u32 {
    1500
}

fn default_tab_size() -> u32 {
    2
}

/// Editor and typography preferences.  All fields default so older workspace settings files
/// load unchanged.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct EditorSettings {
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub mono_font_family: Option<String>,
    #[serde(default = "default_true")]
    pub line_wrap: bool,
    #[serde(default = "default_true")]
    pub auto_save: bool,
    #[serde(default = "default_autosave_delay")]
    pub auto_save_delay_ms: u32,
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    #[serde(default = "default_tab_size")]
    pub tab_size: u32,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: default_font_size(),
            mono_font_family: None,
            line_wrap: true,
            auto_save: true,
            auto_save_delay_ms: default_autosave_delay(),
            show_line_numbers: true,
            tab_size: default_tab_size(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeSettings,
    #[serde(default)]
    pub git: GitSettings,
    #[serde(default)]
    pub editor: EditorSettings,
}

/// Settings returned when a workspace has no settings file yet.
pub fn default_settings() -> Settings {
    Settings {
        theme: ThemeSettings::default(),
        git: GitSettings::default(),
        editor: EditorSettings::default(),
    }
}

/// Path of the settings file for a workspace.
pub fn settings_path(workspace_path: &str) -> PathBuf {
    PathBuf::from(workspace_path)
        .join(".notedesk")
        .join("settings.json")
}

pub fn load_settings(workspace_path: &str) -> Result<Settings, String> {
    let path = settings_path(workspace_path);
    if !path.exists() {
        return Ok(default_settings());
    }
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&content).map_err(|e| e.to_string())
}

pub fn save_settings(workspace_path: &str, settings: &Settings) -> Result<(), String> {
    let dir = PathBuf::from(workspace_path).join(".notedesk");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("settings.json");
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Read settings without failing: malformed or missing files yield defaults.  Used internally by
/// git operations.
pub fn load_settings_or_default(workspace_path: &str) -> Settings {
    load_settings(workspace_path).unwrap_or_else(|_| default_settings())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::TempDir;

    #[test]
    fn settings_round_trip_and_defaults() {
        let dir = TempDir::new("settings");
        let root = dir.path_str();
        assert_eq!(load_settings(&root).unwrap(), default_settings());

        let mut settings = default_settings();
        settings.theme.accent = Some("#ff0000".into());
        settings.git.auto_push_enabled = true;
        settings.git.auto_push_interval_minutes = 15;
        settings.git.remote_url = Some("https://example.com/repo.git".into());
        settings.git.auth_method = Some("ssh".into());
        save_settings(&root, &settings).unwrap();
        assert_eq!(load_settings(&root).unwrap(), settings);

        let raw = fs::read_to_string(root + "/.notedesk/settings.json").unwrap();
        assert!(raw.contains("\"auto_push_enabled\": true"));
        assert!(raw.contains("\"accent\": \"#ff0000\""));
    }

    #[test]
    fn missing_fields_deserialize_with_defaults() {
        let dir = TempDir::new("settings-partial");
        let root = dir.path_str();
        fs::create_dir_all(format!("{root}/.notedesk")).unwrap();
        fs::write(
            format!("{root}/.notedesk/settings.json"),
            r##"{"theme":{"accent":"#123456"},"git":{"auto_push_enabled":true}}"##,
        )
        .unwrap();
        let loaded = load_settings(&root).unwrap();
        assert_eq!(loaded.theme.accent.as_deref(), Some("#123456"));
        assert!(loaded.git.auto_push_enabled);
        assert_eq!(loaded.git.auto_push_interval_minutes, 60);
        assert!(loaded.git.remote_url.is_none());
        assert_eq!(loaded.editor, EditorSettings::default());
    }

    #[test]
    fn editor_and_mode_preferences_round_trip() {
        let dir = TempDir::new("settings-editor");
        let root = dir.path_str();
        let mut settings = default_settings();
        settings.theme.preset = Some("nord".into());
        settings.theme.mode = Some("dark".into());
        settings.editor.font_family = Some("Atkinson Hyperlegible".into());
        settings.editor.mono_font_family = Some("JetBrains Mono".into());
        settings.editor.font_size = 17.5;
        settings.editor.line_wrap = false;
        settings.editor.auto_save = false;
        settings.editor.auto_save_delay_ms = 2500;
        settings.editor.show_line_numbers = false;
        settings.editor.tab_size = 4;
        save_settings(&root, &settings).unwrap();
        assert_eq!(load_settings(&root).unwrap(), settings);
    }
}
