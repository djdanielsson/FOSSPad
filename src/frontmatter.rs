//! Front-matter splitting and tag helpers.
//!
//! `split_document` preserves the exact original prefix (BOM, fences, line endings) so the
//! editor can edit only the body and re-attach the prefix byte-for-byte on save.  The older
//! `split_frontmatter` helper keeps the historical trimmed-YAML behaviour used by tag
//! operations.

use serde_yaml::Value as YamlValue;

/// Result of splitting a Markdown document into its front-matter sidecar and editable body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontMatterDocument {
    /// Exact original front-matter block, including BOM, fences, and trailing line ending.
    /// Empty when the file has no front matter.
    pub prefix: String,
    /// Everything after the front-matter block (the editable Markdown body).
    pub body: String,
}

impl FrontMatterDocument {
    /// Re-attach the stored prefix to `body`.
    pub fn join(&self, body: &str) -> String {
        join_frontmatter(&self.prefix, body)
    }
}

/// Split a document byte-for-byte into its front-matter prefix and body.
///
/// Mirrors the original TypeScript sidecar helper: tolerates a UTF-8 BOM and `\n` / `\r\n`
/// fences, and returns the original content as the body when no complete front-matter block is
/// present.
pub fn split_document(content: &str) -> FrontMatterDocument {
    let bom_len = if content.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let rest_after_bom = &content[bom_len..];
    if !rest_after_bom.starts_with("---") {
        return FrontMatterDocument {
            prefix: String::new(),
            body: content.to_string(),
        };
    }
    let after_open = &rest_after_bom[3..];
    let body_start_rel = if after_open.starts_with("\r\n") {
        2
    } else if after_open.starts_with('\n') {
        1
    } else {
        return FrontMatterDocument {
            prefix: String::new(),
            body: content.to_string(),
        };
    };
    let search_from = bom_len + 3 + body_start_rel;
    let tail = &content[search_from..];
    for closer in ["\n---\n", "\n---\r\n", "\r\n---\r\n"] {
        if let Some(pos) = tail.find(closer) {
            let end = search_from + pos + closer.len();
            return FrontMatterDocument {
                prefix: content[..end].to_string(),
                body: content[end..].to_string(),
            };
        }
    }
    FrontMatterDocument {
        prefix: String::new(),
        body: content.to_string(),
    }
}

/// Concatenate a preserved front-matter prefix and a body.
pub fn join_frontmatter(prefix: &str, body: &str) -> String {
    let mut out = String::with_capacity(prefix.len() + body.len());
    out.push_str(prefix);
    out.push_str(body);
    out
}

/// Historical backend splitter: returns `(trimmed_yaml, body)` when a complete front-matter
/// block exists.  Used by tag APIs and kept for compatibility.
pub fn split_frontmatter(content: &str) -> Option<(String, String)> {
    let s = content.strip_prefix('\u{feff}').unwrap_or(content);
    if !s.starts_with("---") {
        return None;
    }
    let after_open = s.get(3..)?;
    let rest = after_open
        .strip_prefix('\n')
        .or_else(|| after_open.strip_prefix("\r\n"))?;

    let (fm_raw, body) = if let Some(pos) = rest.find("\r\n---\r\n") {
        (&rest[..pos], rest[pos + 7..].to_string())
    } else if let Some(pos) = rest.find("\n---\r\n") {
        (&rest[..pos], rest[pos + 6..].to_string())
    } else {
        let pos = rest.find("\n---\n")?;
        (&rest[..pos], rest[pos + 5..].to_string())
    };

    Some((fm_raw.trim().to_string(), body))
}

/// Parse the `tags` key from a YAML front-matter block.  Handles a YAML sequence of strings
/// and a single scalar string; malformed YAML yields an empty list.
pub fn yaml_tags_from_frontmatter(fm: &str) -> Vec<String> {
    let Ok(v) = serde_yaml::from_str::<YamlValue>(fm) else {
        return Vec::new();
    };
    let Some(tags_val) = v.get("tags") else {
        return Vec::new();
    };
    match tags_val {
        YamlValue::Sequence(seq) => seq
            .iter()
            .filter_map(|x| match x {
                YamlValue::String(s) => Some(s.clone()),
                other => other.as_str().map(|s| s.to_string()),
            })
            .collect(),
        YamlValue::String(s) => vec![s.clone()],
        _ => Vec::new(),
    }
}

/// Replace the `tags` key in a YAML front-matter block while keeping other keys intact.
pub fn set_yaml_tags_in_frontmatter(fm: &str, tags: &[String]) -> String {
    let mut map: serde_yaml::Mapping = serde_yaml::from_str(fm).unwrap_or_default();
    map.insert(
        YamlValue::String("tags".to_string()),
        YamlValue::Sequence(tags.iter().map(|t| YamlValue::String(t.clone())).collect()),
    );
    serde_yaml::to_string(&YamlValue::Mapping(map)).unwrap_or_else(|_| "---\n".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_document_preserves_prefix_byte_for_byte() {
        let content = "---\r\ntitle: Café\r\ntags: [rust]\r\n---\r\n# Body\r\n\r\nText";
        let doc = split_document(content);
        assert_eq!(doc.prefix, "---\r\ntitle: Café\r\ntags: [rust]\r\n---\r\n");
        assert_eq!(doc.body, "# Body\r\n\r\nText");
        assert_eq!(doc.join(&doc.body), content);
    }

    #[test]
    fn split_document_handles_bom_and_unclosed_fence() {
        let content = "\u{feff}---\ntitle: Test\n---\nBody";
        let doc = split_document(content);
        assert_eq!(doc.prefix, "\u{feff}---\ntitle: Test\n---\n");
        assert_eq!(doc.body, "Body");

        let unclosed = "---\ntitle: Test\nBody";
        let doc = split_document(unclosed);
        assert_eq!(doc.prefix, "");
        assert_eq!(doc.body, unclosed);
    }

    #[test]
    fn split_document_without_frontmatter_is_body_only() {
        let content = "# Heading\n\nText";
        let doc = split_document(content);
        assert!(doc.prefix.is_empty());
        assert_eq!(doc.body, content);
    }

    #[test]
    fn split_document_crlf_prefix_round_trips_even_with_lf_closer() {
        let content = "---\r\ntitle: x\n---\nBody";
        let doc = split_document(content);
        assert_eq!(doc.prefix, "---\r\ntitle: x\n---\n");
        assert_eq!(doc.body, "Body");
        assert_eq!(doc.join(&doc.body), content);
    }

    #[test]
    fn tags_parse_and_replace_preserve_other_keys() {
        let fm = "title: Hello\ntags:\n  - rust\n  - notes\nauthor: Ada";
        assert_eq!(
            yaml_tags_from_frontmatter(fm),
            vec!["rust".to_string(), "notes".to_string()]
        );
        let updated = set_yaml_tags_in_frontmatter(fm, &["project".into()]);
        let parsed: serde_yaml::Value = serde_yaml::from_str(&updated).unwrap();
        assert_eq!(parsed["title"].as_str(), Some("Hello"));
        assert_eq!(parsed["author"].as_str(), Some("Ada"));
        assert_eq!(parsed["tags"][0].as_str(), Some("project"));
        assert_eq!(
            yaml_tags_from_frontmatter(&updated),
            vec!["project".to_string()]
        );
    }

    #[test]
    fn tags_accept_single_string_and_ignore_invalid_yaml() {
        assert_eq!(
            yaml_tags_from_frontmatter("tags: solo"),
            vec!["solo".to_string()]
        );
        assert!(yaml_tags_from_frontmatter("not: [valid").is_empty());
        assert!(yaml_tags_from_frontmatter("title: none").is_empty());
    }

    #[test]
    fn legacy_splitter_trims_yaml_and_handles_crlf() {
        let content = "---\ntitle: A\ntags: [x]\n---\nbody";
        let (fm, body) = split_frontmatter(content).unwrap();
        assert_eq!(fm, "title: A\ntags: [x]");
        assert_eq!(body, "body");

        let crlf = "---\r\ntitle: A\r\n---\r\nbody";
        let (fm, body) = split_frontmatter(crlf).unwrap();
        assert_eq!(fm, "title: A");
        assert_eq!(body, "body");
    }
}
