//! Workspace-wide content search, tag queries, backlinks, and page tag editing.

use crate::frontmatter::{
    set_yaml_tags_in_frontmatter, split_frontmatter, yaml_tags_from_frontmatter,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub notebook: String,
    pub section: String,
    pub page_name: String,
    pub filename: String,
    pub line_number: usize,
    pub line_content: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct TagSearchResult {
    pub notebook: String,
    pub section: String,
    pub page_name: String,
    pub filename: String,
    pub tags: Vec<String>,
}

fn walk_markdown_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !root.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(root).map_err(|e| e.to_string())?;
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            walk_markdown_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

fn relative_md_parts(workspace: &Path, file: &Path) -> (String, String, String, String) {
    let rel = file.strip_prefix(workspace).unwrap_or(file);
    let components: Vec<_> = rel
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();

    let filename = components.last().cloned().unwrap_or_default();
    let page_name = filename.trim_end_matches(".md").to_string();

    match components.len() {
        0 | 1 => (String::new(), String::new(), page_name, filename),
        2 => (components[0].clone(), String::new(), page_name, filename),
        _ => (
            components[0].clone(),
            components[1].clone(),
            page_name,
            filename,
        ),
    }
}

pub fn search_workspace(workspace_path: &str, query: &str) -> Result<Vec<SearchResult>, String> {
    let root = Path::new(workspace_path);
    let mut files = Vec::new();
    walk_markdown_files(root, &mut files)?;

    let q = query.to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let (notebook, section, page_name, filename) = relative_md_parts(root, &path);
        for (i, line) in content.lines().enumerate() {
            if line.to_lowercase().contains(&q) {
                results.push(SearchResult {
                    notebook: notebook.clone(),
                    section: section.clone(),
                    page_name: page_name.clone(),
                    filename: filename.clone(),
                    line_number: i + 1,
                    line_content: line.to_string(),
                });
            }
        }
    }

    Ok(results)
}

pub fn get_page_tags(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    filename: &str,
) -> Result<Vec<String>, String> {
    let path = PathBuf::from(workspace_path)
        .join(notebook)
        .join(section)
        .join(filename);
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let Some((fm, _)) = split_frontmatter(&content) else {
        return Ok(Vec::new());
    };
    Ok(yaml_tags_from_frontmatter(&fm))
}

pub fn set_page_tags(
    workspace_path: &str,
    notebook: &str,
    section: &str,
    filename: &str,
    tags: &[String],
) -> Result<(), String> {
    let path = PathBuf::from(workspace_path)
        .join(notebook)
        .join(section)
        .join(filename);
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;

    let new_content = if let Some((fm, body)) = split_frontmatter(&content) {
        let yaml_block = set_yaml_tags_in_frontmatter(&fm, tags);
        let yaml_trimmed = yaml_block.trim_end();
        format!("---\n{yaml_trimmed}\n---\n{body}")
    } else {
        let yaml_block = set_yaml_tags_in_frontmatter("", tags);
        let yaml_trimmed = yaml_block.trim_end();
        format!("---\n{yaml_trimmed}\n---\n{content}")
    };

    fs::write(&path, new_content).map_err(|e| e.to_string())
}

pub fn search_by_tag(workspace_path: &str, tag: &str) -> Result<Vec<TagSearchResult>, String> {
    let root = Path::new(workspace_path);
    let mut files = Vec::new();
    walk_markdown_files(root, &mut files)?;

    let needle = tag.to_lowercase();
    if needle.is_empty() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let Some((fm, _)) = split_frontmatter(&content) else {
            continue;
        };
        let file_tags = yaml_tags_from_frontmatter(&fm);
        let has = file_tags.iter().any(|t| t.to_lowercase() == needle);
        if !has {
            continue;
        }
        let (notebook, section, page_name, filename) = relative_md_parts(root, &path);
        results.push(TagSearchResult {
            notebook,
            section,
            page_name,
            filename,
            tags: file_tags,
        });
    }

    Ok(results)
}

pub fn get_backlinks(workspace_path: &str, page_name: &str) -> Result<Vec<SearchResult>, String> {
    let root = Path::new(workspace_path);
    let mut files = Vec::new();
    walk_markdown_files(root, &mut files)?;

    let pattern = format!("[[{}]]", page_name);
    let pattern_lower = pattern.to_lowercase();

    let mut results = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let (notebook, section, pname, filename) = relative_md_parts(root, &path);
        for (i, line) in content.lines().enumerate() {
            if line.to_lowercase().contains(&pattern_lower) {
                results.push(SearchResult {
                    notebook: notebook.clone(),
                    section: section.clone(),
                    page_name: pname.clone(),
                    filename: filename.clone(),
                    line_number: i + 1,
                    line_content: line.to_string(),
                });
            }
        }
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::TempDir;

    fn setup() -> TempDir {
        let dir = TempDir::new("search");
        let root = dir.path_str();
        fs::create_dir_all(format!("{root}/Work/General")).unwrap();
        fs::write(
            format!("{root}/Work/General/Alpha.md"),
            "---\ntags: [rust, notes]\n---\n# Alpha\nLink to [[Beta]] page.\n",
        )
        .unwrap();
        fs::write(
            format!("{root}/Work/General/Beta.md"),
            "# Beta\nAlpha appears here.\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn content_search_is_case_insensitive_and_reports_lines() {
        let dir = setup();
        let results = search_workspace(&dir.path_str(), "ALPHA").unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].notebook, "Work");
        assert_eq!(results[0].section, "General");
        assert_eq!(results[0].filename, "Alpha.md");
        assert_eq!(results[0].line_number, 4);
        assert!(search_workspace(&dir.path_str(), "").unwrap().is_empty());
    }

    #[test]
    fn tag_queries_and_editing() {
        let dir = setup();
        let root = dir.path_str();
        let hit = search_by_tag(&root, "RUST").unwrap();
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].page_name, "Alpha");
        assert_eq!(hit[0].tags, vec!["rust", "notes"]);

        assert_eq!(
            get_page_tags(&root, "Work", "General", "Alpha.md").unwrap(),
            vec!["rust", "notes"]
        );
        set_page_tags(&root, "Work", "General", "Beta.md", &["new".into()]).unwrap();
        assert_eq!(
            get_page_tags(&root, "Work", "General", "Beta.md").unwrap(),
            vec!["new"]
        );
        assert_eq!(search_by_tag(&root, "new").unwrap().len(), 1);

        // Setting tags on a page replaces only front matter and keeps the body.
        let beta = fs::read_to_string(dir.path().join("Work/General/Beta.md")).unwrap();
        assert!(beta.ends_with("# Beta\nAlpha appears here.\n"));
    }

    #[test]
    fn backlinks_find_wiki_links_case_insensitively() {
        let dir = setup();
        let results = get_backlinks(&dir.path_str(), "beta").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].page_name, "Alpha");
        assert_eq!(results[0].line_number, 5);
    }

    #[test]
    fn hidden_directories_are_skipped() {
        let dir = setup();
        let root = dir.path_str();
        fs::create_dir_all(format!("{root}/.hidden/S")).unwrap();
        fs::write(format!("{root}/.hidden/S/Secret.md"), "alpha").unwrap();
        let results = search_workspace(&root, "alpha").unwrap();
        assert_eq!(results.len(), 2);
    }
}
