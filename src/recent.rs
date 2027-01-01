//! Recently opened workspaces, persisted in the user's config directory.
//!
//! The legacy web UI kept this list in `localStorage`; the native app stores the same small
//! JSON array at `$XDG_CONFIG_HOME/fosspad/recent.json` (or `~/.config/fosspad/recent.json`).

use std::fs;
use std::path::PathBuf;

pub const MAX_RECENT: usize = 5;

/// Config directory for FOSSPad.  `FOSSPAD_CONFIG_DIR` overrides the platform default (used by
/// tests and portable installs).
pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("FOSSPAD_CONFIG_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("fosspad");
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config").join("fosspad")
}

/// Pure list update: move `path` to the front, drop duplicates and old entries, cap at `max`.
pub fn add_recent_entry(existing: &[String], path: &str, max: usize) -> Vec<String> {
    if max == 0 {
        return Vec::new();
    }
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return existing.to_vec();
    }
    let mut out = Vec::with_capacity(max.min(existing.len() + 1));
    out.push(trimmed.to_string());
    for item in existing {
        if item != trimmed && out.len() < max {
            out.push(item.clone());
        }
    }
    out
}

pub fn recent_path_in(dir: &std::path::Path) -> PathBuf {
    dir.join("recent.json")
}

pub fn load_recent_from(dir: &std::path::Path) -> Vec<String> {
    let path = recent_path_in(dir);
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut list: Vec<String> = serde_json::from_str(&content).unwrap_or_default();
    list.retain(|p| !p.trim().is_empty());
    list.truncate(MAX_RECENT);
    list
}

pub fn save_recent_to(dir: &std::path::Path, list: &[String]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(recent_path_in(dir), json).map_err(|e| e.to_string())
}

pub fn load_recent() -> Vec<String> {
    load_recent_from(&config_dir())
}

pub fn save_recent(list: &[String]) -> Result<(), String> {
    save_recent_to(&config_dir(), list)
}

/// Record `path` as the most recently opened workspace.
pub fn record_recent(path: &str) -> Vec<String> {
    let next = add_recent_entry(&load_recent(), path, MAX_RECENT);
    let _ = save_recent(&next);
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::TempDir;

    #[test]
    fn add_recent_dedupes_orders_and_caps() {
        let existing = vec![
            "/a".to_string(),
            "/b".to_string(),
            "/c".to_string(),
            "/d".to_string(),
            "/e".to_string(),
        ];
        assert_eq!(
            add_recent_entry(&existing, "/c", 5),
            vec!["/c", "/a", "/b", "/d", "/e"]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            add_recent_entry(&existing, "/f", 5),
            vec!["/f", "/a", "/b", "/c", "/d"]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        );
        assert_eq!(add_recent_entry(&existing, "   ", 5), existing);
        assert!(add_recent_entry(&existing, "/x", 0).is_empty());
    }

    #[test]
    fn persist_and_reload_recent_list() {
        let dir = TempDir::new("recent");
        assert!(load_recent_from(dir.path()).is_empty());
        let list = vec!["/notes".to_string(), "~/work".to_string()];
        save_recent_to(dir.path(), &list).unwrap();
        assert_eq!(load_recent_from(dir.path()), list);
        assert!(recent_path_in(dir.path()).exists());
    }

    #[test]
    fn malformed_recent_file_yields_empty() {
        let dir = TempDir::new("recent-bad");
        fs::write(recent_path_in(dir.path()), "not json").unwrap();
        assert!(load_recent_from(dir.path()).is_empty());
    }
}
