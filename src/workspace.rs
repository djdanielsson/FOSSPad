//! Workspace discovery and notebook/section/page CRUD.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct NotebookMeta {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub path: String,
    pub notebooks: Vec<NotebookInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct NotebookInfo {
    pub name: String,
    pub color: String,
    pub sections: Vec<SectionInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct SectionInfo {
    pub name: String,
    pub pages: Vec<PageInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct PageInfo {
    pub name: String,
    pub filename: String,
}

pub fn expand_tilde(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('~') {
        return Ok(trimmed.to_string());
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "Cannot determine home directory".to_string())?;
    Ok(trimmed.replacen('~', &home, 1))
}

pub fn slugify(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .to_lowercase()
}

pub fn create_workspace(workspace_path: &str) -> Result<Workspace, String> {
    let expanded = expand_tilde(workspace_path)?;
    let root = Path::new(&expanded);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    load_workspace(&expanded)
}

pub fn load_workspace(workspace_path: &str) -> Result<Workspace, String> {
    let expanded = expand_tilde(workspace_path)?;
    let root = Path::new(&expanded);
    if !root.exists() {
        return Err(format!("Directory does not exist: {}", expanded));
    }
    if !root.is_dir() {
        return Err(format!("Path is not a directory: {}", expanded));
    }

    let mut notebooks = Vec::new();

    let mut entries: Vec<_> = fs::read_dir(root)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter(|e| {
            if !e.path().is_dir() {
                return false;
            }
            let name = e.file_name().to_string_lossy().to_string();
            !name.starts_with('.')
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let nb_path = entry.path();
        let nb_name = entry.file_name().to_string_lossy().to_string();

        let meta_path = nb_path.join(".notebook.json");
        let meta: NotebookMeta = if meta_path.exists() {
            let content = fs::read_to_string(&meta_path).map_err(|e| e.to_string())?;
            serde_json::from_str(&content).unwrap_or(NotebookMeta {
                name: nb_name.clone(),
                color: "#7B68EE".to_string(),
            })
        } else {
            NotebookMeta {
                name: nb_name.clone(),
                color: "#7B68EE".to_string(),
            }
        };

        let mut sections = Vec::new();
        let mut sec_entries: Vec<_> = fs::read_dir(&nb_path)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .collect();
        sec_entries.sort_by_key(|e| e.file_name());

        for sec_entry in sec_entries {
            let sec_path = sec_entry.path();
            let sec_name = sec_entry.file_name().to_string_lossy().to_string();

            let mut pages = Vec::new();
            let mut page_entries: Vec<_> = fs::read_dir(&sec_path)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "md"))
                .collect();
            page_entries.sort_by_key(|e| e.file_name());

            for page_entry in page_entries {
                let filename = page_entry.file_name().to_string_lossy().to_string();
                let page_name = filename.trim_end_matches(".md").to_string();
                pages.push(PageInfo {
                    name: page_name,
                    filename,
                });
            }

            sections.push(SectionInfo {
                name: sec_name,
                pages,
            });
        }

        notebooks.push(NotebookInfo {
            name: meta.name,
            color: meta.color,
            sections,
        });
    }

    Ok(Workspace {
        path: expanded,
        notebooks,
    })
}

fn page_path(workspace_path: &str, notebook: &str, section: &str, filename: &str) -> PathBuf {
    PathBuf::from(workspace_path)
        .join(notebook)
        .join(section)
        .join(filename)
}

pub fn read_page(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    filename: &str,
) -> Result<String, String> {
    fs::read_to_string(page_path(workspace_path, notebook, section, filename))
        .map_err(|e| e.to_string())
}

pub fn save_page(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    filename: &str,
    content: &str,
) -> Result<(), String> {
    fs::write(
        page_path(workspace_path, notebook, section, filename),
        content,
    )
    .map_err(|e| e.to_string())
}

pub fn create_notebook(workspace_path: &str, name: &str, color: &str) -> Result<String, String> {
    let slug = slugify(name);
    let nb_path = PathBuf::from(workspace_path).join(&slug);
    fs::create_dir_all(&nb_path).map_err(|e| e.to_string())?;

    let meta = NotebookMeta {
        name: name.to_string(),
        color: color.to_string(),
    };
    let meta_json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    fs::write(nb_path.join(".notebook.json"), meta_json).map_err(|e| e.to_string())?;

    let default_section = nb_path.join("General");
    fs::create_dir_all(&default_section).map_err(|e| e.to_string())?;
    fs::write(
        default_section.join("Untitled.md"),
        "# Untitled\n\nStart writing here...\n",
    )
    .map_err(|e| e.to_string())?;

    Ok(slug)
}

pub fn create_section(workspace_path: &str, notebook: &str, name: &str) -> Result<String, String> {
    let sec_path = PathBuf::from(workspace_path).join(notebook).join(name);
    fs::create_dir_all(&sec_path).map_err(|e| e.to_string())?;
    fs::write(
        sec_path.join("Untitled.md"),
        "# Untitled\n\nStart writing here...\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(name.to_string())
}

pub fn create_page(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    name: &str,
) -> Result<String, String> {
    let filename = format!("{}.md", name);
    let page_path = page_path(workspace_path, notebook, section, &filename);
    if page_path.exists() {
        return Err("Page already exists".to_string());
    }
    fs::write(&page_path, format!("# {}\n\n", name)).map_err(|e| e.to_string())?;
    Ok(filename)
}

pub fn delete_page(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    filename: &str,
) -> Result<(), String> {
    fs::remove_file(page_path(workspace_path, notebook, section, filename))
        .map_err(|e| e.to_string())
}

pub fn delete_section(workspace_path: &str, notebook: &str, section: &str) -> Result<(), String> {
    let path = PathBuf::from(workspace_path).join(notebook).join(section);
    fs::remove_dir_all(&path).map_err(|e| e.to_string())
}

pub fn delete_notebook(workspace_path: &str, notebook: &str) -> Result<(), String> {
    let path = PathBuf::from(workspace_path).join(notebook);
    fs::remove_dir_all(&path).map_err(|e| e.to_string())
}

pub fn rename_page(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    old_filename: &str,
    new_name: &str,
) -> Result<String, String> {
    let dir = PathBuf::from(workspace_path).join(notebook).join(section);
    let old_path = dir.join(old_filename);
    let new_filename = format!("{}.md", new_name);
    let new_path = dir.join(&new_filename);
    fs::rename(&old_path, &new_path).map_err(|e| e.to_string())?;
    Ok(new_filename)
}

pub fn import_markdown_files(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    file_paths: &[String],
) -> Result<Vec<String>, String> {
    let dest_dir = PathBuf::from(workspace_path).join(notebook).join(section);
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;

    let mut imported = Vec::new();
    for fp in file_paths {
        let src = Path::new(fp);
        if let Some(fname) = src.file_name() {
            let dest = dest_dir.join(fname);
            fs::copy(src, &dest).map_err(|e| e.to_string())?;
            imported.push(fname.to_string_lossy().to_string());
        }
    }
    Ok(imported)
}

/// A section's display label, derived from its folder name (the legacy app showed the folder
/// name directly).
pub fn section_display_name(section: &SectionInfo) -> &str {
    &section.name
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Minimal temporary directory helper (avoids an extra dependency).
    pub struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        pub fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let count = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "fosspad-{tag}-{}-{nanos}-{count}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        pub fn path(&self) -> &Path {
            &self.path
        }

        pub fn path_str(&self) -> String {
            self.path.to_string_lossy().to_string()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn expand_tilde_and_slugify() {
        let expanded = expand_tilde("  ~/Notes  ").unwrap();
        let home = std::env::var("HOME").unwrap();
        assert_eq!(expanded, format!("{home}/Notes"));
        assert_eq!(expand_tilde("/tmp/plain").unwrap(), "/tmp/plain");
        assert_eq!(slugify("My Notebook!"), "my-notebook-");
        assert_eq!(slugify("a_b-C 2"), "a_b-c-2");
    }

    #[test]
    fn workspace_crud_flow() {
        let dir = TempDir::new("workspace");
        let root = dir.path_str();
        let created = create_workspace(&root).unwrap();
        assert_eq!(created.path, root);
        assert!(created.notebooks.is_empty());

        let slug = create_notebook(&root, "My Notes", "#123456").unwrap();
        assert_eq!(slug, "my-notes");
        let ws = load_workspace(&root).unwrap();
        assert_eq!(ws.notebooks.len(), 1);
        let nb = &ws.notebooks[0];
        assert_eq!(nb.name, "My Notes");
        assert_eq!(nb.color, "#123456");
        assert_eq!(nb.sections.len(), 1);
        assert_eq!(nb.sections[0].name, "General");
        assert_eq!(nb.sections[0].pages[0].filename, "Untitled.md");
        assert_eq!(nb.sections[0].pages[0].name, "Untitled");

        create_section(&root, &slug, "Ideas").unwrap();
        let filename = create_page(&root, &slug, "Ideas", "Roadmap").unwrap();
        assert_eq!(filename, "Roadmap.md");
        assert_eq!(
            create_page(&root, &slug, "Ideas", "Roadmap").unwrap_err(),
            "Page already exists"
        );
        save_page(&root, &slug, "Ideas", &filename, "# Roadmap\n").unwrap();
        assert_eq!(
            read_page(&root, &slug, "Ideas", &filename).unwrap(),
            "# Roadmap\n"
        );

        let renamed = rename_page(&root, &slug, "Ideas", &filename, "Plan").unwrap();
        assert_eq!(renamed, "Plan.md");
        assert_eq!(
            read_page(&root, &slug, "Ideas", "Plan.md").unwrap(),
            "# Roadmap\n"
        );

        delete_page(&root, &slug, "Ideas", "Plan.md").unwrap();
        delete_section(&root, &slug, "Ideas").unwrap();
        delete_notebook(&root, &slug).unwrap();
        assert!(load_workspace(&root).unwrap().notebooks.is_empty());
    }

    #[test]
    fn load_workspace_rejects_missing_and_files() {
        let dir = TempDir::new("missing");
        let missing = dir.path().join("nope");
        assert!(load_workspace(&missing.to_string_lossy()).is_err());
        let file = dir.path().join("file.txt");
        fs::write(&file, "x").unwrap();
        assert!(load_workspace(&file.to_string_lossy()).is_err());
    }

    #[test]
    fn import_markdown_copies_files() {
        let dir = TempDir::new("import");
        let root = dir.path_str();
        let src_dir = dir.path().join("src");
        fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("Imported.md");
        fs::write(&src, "# Imported\n").unwrap();
        let imported =
            import_markdown_files(&root, "nb", "sec", &[src.to_string_lossy().to_string()])
                .unwrap();
        assert_eq!(imported, vec!["Imported.md".to_string()]);
        assert_eq!(
            fs::read_to_string(dir.path().join("nb/sec/Imported.md")).unwrap(),
            "# Imported\n"
        );
    }
}
