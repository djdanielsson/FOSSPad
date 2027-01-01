//! Pure view-model logic: quick switcher, wiki-links, search grouping, highlighting, markdown
//! formatting, and navigation target lookup.

use fosspad_lib::{
    search::{SearchResult, TagSearchResult},
    workspace::{slugify, Workspace},
};

pub const NOTEBOOK_COLORS: [&str; 12] = [
    "#7B68EE", "#E3478B", "#D83B01", "#CA5010", "#8E562E", "#107C10", "#038387", "#0078D4",
    "#5C2D91", "#8764B8", "#4A5459", "#69797E",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageTarget {
    pub notebook_folder: String,
    pub notebook_name: String,
    pub section: String,
    pub page_name: String,
    pub filename: String,
}

pub fn collect_page_names(ws: &Workspace) -> Vec<String> {
    let mut names = Vec::new();
    for nb in &ws.notebooks {
        for sec in &nb.sections {
            for page in &sec.pages {
                names.push(page.name.clone());
            }
        }
    }
    names
}

/// Find a page by display name, case-insensitively (first match wins).
pub fn find_page_by_name(ws: &Workspace, target: &str) -> Option<PageTarget> {
    let wanted = target.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    for nb in &ws.notebooks {
        let folder = slugify(&nb.name);
        for sec in &nb.sections {
            for page in &sec.pages {
                if page.name.to_lowercase() == wanted {
                    return Some(PageTarget {
                        notebook_folder: folder.clone(),
                        notebook_name: nb.name.clone(),
                        section: sec.name.clone(),
                        page_name: page.name.clone(),
                        filename: page.filename.clone(),
                    });
                }
            }
        }
    }
    None
}

/// Resolve a search/backlink hit (notebook folder, section folder, filename) back to display info.
pub fn find_page_by_location(
    ws: &Workspace,
    notebook_folder: &str,
    section: &str,
    filename: &str,
) -> Option<PageTarget> {
    for nb in &ws.notebooks {
        let folder = slugify(&nb.name);
        if folder != notebook_folder {
            continue;
        }
        for sec in &nb.sections {
            if sec.name != section {
                continue;
            }
            for page in &sec.pages {
                if page.filename == filename {
                    return Some(PageTarget {
                        notebook_folder: folder.clone(),
                        notebook_name: nb.name.clone(),
                        section: sec.name.clone(),
                        page_name: page.name.clone(),
                        filename: page.filename.clone(),
                    });
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Quick switcher
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickPage {
    pub notebook: String,
    pub notebook_folder: String,
    pub section: String,
    pub page_name: String,
    pub filename: String,
}

pub fn quick_pages(ws: &Workspace) -> Vec<QuickPage> {
    let mut out = Vec::new();
    for nb in &ws.notebooks {
        let folder = slugify(&nb.name);
        for sec in &nb.sections {
            for page in &sec.pages {
                out.push(QuickPage {
                    notebook: nb.name.clone(),
                    notebook_folder: folder.clone(),
                    section: sec.name.clone(),
                    page_name: page.name.clone(),
                    filename: page.filename.clone(),
                });
            }
        }
    }
    out
}

/// Score `query` against `text`.  Returns `None` when the characters cannot be matched in order.
pub fn fuzzy_score(query: &str, text: &str) -> Option<f64> {
    let q: Vec<char> = query.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    if q.is_empty() {
        return Some(0.0);
    }
    let qs: String = q.iter().collect();
    let ts: String = t.iter().collect();
    if let Some(_pos) = ts.find(&qs) {
        return Some(100.0 + (q.len() as f64 / t.len().max(1) as f64) * 50.0);
    }
    let mut qi = 0usize;
    let mut score = 0.0f64;
    let mut prev_match: i64 = -2;
    for (ti, tc) in t.iter().enumerate() {
        if qi < q.len() && *tc == q[qi] {
            score += 10.0;
            if ti as i64 == prev_match + 1 {
                score += 5.0;
            }
            if ti == 0 || matches!(t[ti - 1], ' ' | '/' | '-') {
                score += 8.0;
            }
            prev_match = ti as i64;
            qi += 1;
        }
    }
    if qi == q.len() {
        Some(score)
    } else {
        None
    }
}

pub fn quick_results(pages: &[QuickPage], query: &str) -> Vec<QuickPage> {
    if query.trim().is_empty() {
        return pages.iter().take(50).cloned().collect();
    }
    let mut scored: Vec<(f64, QuickPage)> = pages
        .iter()
        .filter_map(|p| {
            let full = format!("{} {} {}", p.page_name, p.notebook, p.section);
            let score = fuzzy_score(query, &full)?;
            Some((score, p.clone()))
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(50).map(|(_, p)| p).collect()
}

// ---------------------------------------------------------------------------------------------
// Wiki links
// ---------------------------------------------------------------------------------------------

/// Find an in-progress `[[query` trigger immediately before `caret` (byte offset).
/// Returns `(trigger_start, query_start, query)`.
pub fn find_wiki_trigger(text: &str, caret: usize) -> Option<(usize, usize, String)> {
    let caret = caret.min(text.len());
    let prefix = &text[..caret];
    let start = prefix.rfind("[[")?;
    let suffix = &prefix[start + 2..];
    if suffix.contains(']') || suffix.contains('\n') {
        return None;
    }
    Some((start, start + 2, suffix.to_string()))
}

pub fn wiki_suggestions(page_names: &[String], query: &str) -> Vec<String> {
    let q = query.trim().to_lowercase();
    page_names
        .iter()
        .filter(|n| q.is_empty() || n.to_lowercase().contains(&q))
        .take(8)
        .cloned()
        .collect()
}

/// Replace the `[[trigger` at `trigger_start..caret` with `[[name]] `.
/// Returns the new byte caret position (right after the inserted space).
pub fn accept_wiki_suggestion(
    text: &mut String,
    caret: usize,
    trigger_start: usize,
    name: &str,
) -> usize {
    let caret = caret.min(text.len());
    let trigger_start = trigger_start.min(caret);
    let insert = format!("[[{name}]] ");
    text.replace_range(trigger_start..caret, &insert);
    trigger_start + insert.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WikiMode {
    Normal,
    Fence { marker: char, len: usize },
}

/// Convert `[[Target]]` / `[[Target|Label]]` links into Markdown links with `wiki://<hex>`
/// destinations, skipping fenced code blocks and inline code spans.
pub fn wikilink_preview_markdown(source: &str) -> String {
    let mut out = String::with_capacity(source.len() + 16);
    let mut mode = WikiMode::Normal;
    for line in source.split_inclusive('\n') {
        let (content, newline) = if let Some(stripped) = line.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (line, "")
        };
        let trimmed = content.trim_start();
        match mode {
            WikiMode::Fence { marker, len } => {
                out.push_str(content);
                out.push_str(newline);
                if is_fence_close(trimmed, marker, len) {
                    mode = WikiMode::Normal;
                }
                continue;
            }
            WikiMode::Normal => {
                if let Some((marker, len)) = parse_fence_open(trimmed) {
                    out.push_str(content);
                    out.push_str(newline);
                    mode = WikiMode::Fence { marker, len };
                    continue;
                }
            }
        }
        // Inline code spans do not cross lines in Markdown; start each line normal.
        let mut in_code = false;
        let mut i = 0usize;
        let bytes = content.as_bytes();
        while i < content.len() {
            if bytes[i] == b'`' {
                in_code = !in_code;
                out.push('`');
                i += 1;
                continue;
            }
            if !in_code && content[i..].starts_with("[[") {
                if let Some(close_rel) = content[i + 2..].find("]]") {
                    let inner = &content[i + 2..i + 2 + close_rel];
                    if !inner.is_empty() && !inner.contains('\n') && !inner.contains('[') {
                        let (target, label) = match inner.split_once('|') {
                            Some((t, l)) => (t.trim(), l.trim()),
                            None => (inner, inner),
                        };
                        if !target.is_empty() && !label.is_empty() {
                            out.push('[');
                            out.push_str(label);
                            out.push_str("](wiki://");
                            for b in target.as_bytes() {
                                out.push_str(&format!("{b:02x}"));
                            }
                            out.push(')');
                            i += 2 + close_rel + 2;
                            continue;
                        }
                    }
                }
            }
            let ch = content[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out.push_str(newline);
    }
    out
}

fn parse_fence_open(trimmed: &str) -> Option<(char, usize)> {
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let len = trimmed.chars().take_while(|c| *c == ch).count();
    if len >= 3 {
        Some((ch, len))
    } else {
        None
    }
}

fn is_fence_close(trimmed: &str, marker: char, len: usize) -> bool {
    let count = trimmed.chars().take_while(|c| *c == marker).count();
    count >= len && trimmed[count..].trim().is_empty()
}

pub fn decode_wiki_url(url: &str) -> Option<String> {
    let hex = url.strip_prefix("wiki://")?;
    if hex.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let mut i = 0;
    while i < hex.len() {
        bytes.push(u8::from_str_radix(&hex[i..i + 2], 16).ok()?);
        i += 2;
    }
    String::from_utf8(bytes).ok()
}

// ---------------------------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentPageGroup {
    pub filename: String,
    pub page_name: String,
    pub lines: Vec<SearchResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentSectionGroup {
    pub section: String,
    pub pages: Vec<ContentPageGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentNotebookGroup {
    pub notebook: String,
    pub sections: Vec<ContentSectionGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagSectionGroup {
    pub section: String,
    pub pages: Vec<TagSearchResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagNotebookGroup {
    pub notebook: String,
    pub sections: Vec<TagSectionGroup>,
}

fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

pub fn group_content_results(results: &[SearchResult]) -> Vec<ContentNotebookGroup> {
    use std::collections::BTreeMap;
    let mut tree: BTreeMap<String, BTreeMap<String, Vec<SearchResult>>> = BTreeMap::new();
    for r in results {
        tree.entry(r.notebook.clone())
            .or_default()
            .entry(r.section.clone())
            .or_default()
            .push(r.clone());
    }
    let mut notebooks: Vec<ContentNotebookGroup> = tree
        .into_iter()
        .map(|(notebook, sections)| {
            let mut secs: Vec<ContentSectionGroup> = sections
                .into_iter()
                .map(|(section, mut lines)| {
                    // Preserve first-seen page order, sort lines by line number.
                    let mut order: Vec<String> = Vec::new();
                    for l in &lines {
                        if !order.contains(&l.filename) {
                            order.push(l.filename.clone());
                        }
                    }
                    let mut pages = Vec::new();
                    for filename in order {
                        let mut page_lines: Vec<SearchResult> = lines
                            .iter()
                            .filter(|l| l.filename == filename)
                            .cloned()
                            .collect();
                        page_lines.sort_by_key(|l| l.line_number);
                        if let Some(first) = page_lines.first() {
                            pages.push(ContentPageGroup {
                                filename,
                                page_name: first.page_name.clone(),
                                lines: page_lines,
                            });
                        }
                    }
                    lines.clear();
                    ContentSectionGroup { section, pages }
                })
                .collect();
            secs.sort_by(|a, b| locale_cmp(&a.section, &b.section));
            ContentNotebookGroup {
                notebook,
                sections: secs,
            }
        })
        .collect();
    notebooks.sort_by(|a, b| locale_cmp(&a.notebook, &b.notebook));
    notebooks
}

pub fn group_tag_results(results: &[TagSearchResult]) -> Vec<TagNotebookGroup> {
    use std::collections::BTreeMap;
    let mut tree: BTreeMap<String, BTreeMap<String, Vec<TagSearchResult>>> = BTreeMap::new();
    for r in results {
        tree.entry(r.notebook.clone())
            .or_default()
            .entry(r.section.clone())
            .or_default()
            .push(r.clone());
    }
    let mut notebooks: Vec<TagNotebookGroup> = tree
        .into_iter()
        .map(|(notebook, sections)| {
            let mut secs: Vec<TagSectionGroup> = sections
                .into_iter()
                .map(|(section, mut pages)| {
                    pages.sort_by(|a, b| locale_cmp(&a.page_name, &b.page_name));
                    TagSectionGroup { section, pages }
                })
                .collect();
            secs.sort_by(|a, b| locale_cmp(&a.section, &b.section));
            TagNotebookGroup {
                notebook,
                sections: secs,
            }
        })
        .collect();
    notebooks.sort_by(|a, b| locale_cmp(&a.notebook, &b.notebook));
    notebooks
}

/// Split `line` around case-insensitive occurrences of `query` for highlighting.
/// Returns `(text, highlighted)` runs.
pub fn highlight_parts(line: &str, query: &str) -> Vec<(String, bool)> {
    let q = query.trim();
    if q.is_empty() {
        return vec![(line.to_string(), false)];
    }
    let lower_line: Vec<char> = line.to_lowercase().chars().collect();
    let lower_q: Vec<char> = q.to_lowercase().chars().collect();
    if lower_q.is_empty() || lower_q.len() > lower_line.len() {
        return vec![(line.to_string(), false)];
    }
    let orig: Vec<char> = line.chars().collect();
    if orig.len() != lower_line.len() {
        return vec![(line.to_string(), false)];
    }
    let mut parts = Vec::new();
    let mut idx = 0usize;
    let mut last = 0usize;
    while idx + lower_q.len() <= lower_line.len() {
        if lower_line[idx..idx + lower_q.len()] == lower_q[..] {
            if idx > last {
                parts.push((orig[last..idx].iter().collect(), false));
            }
            parts.push((orig[idx..idx + lower_q.len()].iter().collect(), true));
            idx += lower_q.len();
            last = idx;
        } else {
            idx += 1;
        }
    }
    if last < orig.len() {
        parts.push((orig[last..].iter().collect(), false));
    }
    if parts.is_empty() {
        parts.push((line.to_string(), false));
    }
    parts
}

// ---------------------------------------------------------------------------------------------
// Markdown formatting gestures (toolbar)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatKind {
    Bold,
    Italic,
    InlineCode,
    Link,
    Heading,
    BulletList,
    NumberedList,
    Quote,
}

fn ordered_range(anchor: usize, focus: usize, len: usize) -> (usize, usize) {
    let a = anchor.min(len);
    let b = focus.min(len);
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn wrap_inline(
    text: &str,
    a: usize,
    b: usize,
    before: &str,
    after: &str,
) -> (String, usize, usize) {
    let mut out = String::with_capacity(text.len() + before.len() + after.len());
    out.push_str(&text[..a]);
    out.push_str(before);
    out.push_str(&text[a..b]);
    out.push_str(after);
    out.push_str(&text[b..]);
    let sel_a = a + before.len();
    let sel_b = b + before.len();
    (out, sel_a, if sel_b == sel_a { sel_a } else { sel_b })
}

/// Toggle a line prefix on every line touched by the selection.  Returns the new text and
/// selection; byte offsets stay clamped to valid char boundaries.
pub fn toggle_line_prefix(
    text: &str,
    anchor: usize,
    focus: usize,
    prefix: &str,
) -> (String, usize, usize) {
    let (a, b) = ordered_range(anchor, focus, text.len());
    let line_start = text[..a].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let line_end = text[b..].find('\n').map(|p| b + p).unwrap_or(text.len());
    let block = &text[line_start..line_end];
    let lines: Vec<&str> = block.split('\n').collect();
    let all_prefixed = lines.iter().all(|l| l.is_empty() || l.starts_with(prefix));
    let new_block = lines
        .iter()
        .map(|l| {
            if l.is_empty() {
                l.to_string()
            } else if all_prefixed {
                l.strip_prefix(prefix).unwrap_or(l).to_string()
            } else {
                format!("{prefix}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = String::with_capacity(text.len() + new_block.len());
    out.push_str(&text[..line_start]);
    out.push_str(&new_block);
    out.push_str(&text[line_end..]);
    let delta = new_block.len() as isize - block.len() as isize;
    let shift = |p: usize| -> usize { ((p as isize + delta).max(0) as usize).min(out.len()) };
    let (na, nb) = if a == b && a == line_start {
        (
            line_start + prefix.len().min(new_block.len()),
            line_start + prefix.len().min(new_block.len()),
        )
    } else {
        (shift(a), shift(b))
    };
    (out, na, nb)
}

pub fn apply_format(
    text: &str,
    anchor: usize,
    focus: usize,
    kind: FormatKind,
) -> (String, usize, usize) {
    let len = text.len();
    let (a, b) = ordered_range(anchor, focus, len);
    match kind {
        FormatKind::Bold => wrap_inline(text, a, b, "**", "**"),
        FormatKind::Italic => wrap_inline(text, a, b, "*", "*"),
        FormatKind::InlineCode => wrap_inline(text, a, b, "`", "`"),
        FormatKind::Link => {
            if a == b {
                let insert = "[link](url)";
                let mut out = String::new();
                out.push_str(&text[..a]);
                out.push_str(insert);
                out.push_str(&text[a..]);
                (out, a + 1, a + 5)
            } else {
                let mut out = String::new();
                out.push_str(&text[..a]);
                out.push('[');
                out.push_str(&text[a..b]);
                out.push_str("](url)");
                out.push_str(&text[b..]);
                (out, a + (b - a) + 3, a + (b - a) + 6)
            }
        }
        FormatKind::Heading => toggle_line_prefix(text, a, b, "# "),
        FormatKind::BulletList => toggle_line_prefix(text, a, b, "- "),
        FormatKind::Quote => toggle_line_prefix(text, a, b, "> "),
        FormatKind::NumberedList => toggle_line_prefix(text, a, b, "1. "),
    }
}

/// Filter pages in the sidebar by a case-insensitive name substring.
pub fn filter_pages<'a>(
    pages: &'a [fosspad_lib::PageInfo],
    query: &str,
) -> Vec<&'a fosspad_lib::PageInfo> {
    let q = query.trim().to_lowercase();
    pages
        .iter()
        .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fosspad_lib::workspace::{NotebookInfo, PageInfo, SectionInfo};

    fn workspace() -> Workspace {
        Workspace {
            path: "/tmp/ws".into(),
            notebooks: vec![NotebookInfo {
                name: "My Notes".into(),
                color: "#7B68EE".into(),
                sections: vec![SectionInfo {
                    name: "General".into(),
                    pages: vec![
                        PageInfo {
                            name: "Alpha".into(),
                            filename: "Alpha.md".into(),
                        },
                        PageInfo {
                            name: "Beta".into(),
                            filename: "Beta.md".into(),
                        },
                    ],
                }],
            }],
        }
    }

    #[test]
    fn quick_switcher_fuzzy_scoring_and_order() {
        assert!(fuzzy_score("alp", "Alpha My Notes General").unwrap() > 100.0);
        assert!(fuzzy_score("g", "Alpha My Notes General").is_some());
        assert!(fuzzy_score("zzz", "Alpha My Notes General").is_none());
        assert_eq!(fuzzy_score("", "anything"), Some(0.0));
        let pages = quick_pages(&workspace());
        assert_eq!(quick_results(&pages, "").len(), 2);
        assert_eq!(quick_results(&pages, "beta")[0].page_name, "Beta");
        assert_eq!(quick_results(&pages, "").last().unwrap().page_name, "Beta");
        assert_eq!(pages[0].notebook_folder, "my-notes");
    }

    #[test]
    fn wiki_trigger_suggestions_and_accept() {
        let text = "Hello [[Be";
        let (start, qstart, q) = find_wiki_trigger(text, text.len()).unwrap();
        assert_eq!(start, 6);
        assert_eq!(qstart, 8);
        assert_eq!(q, "Be");
        assert!(find_wiki_trigger("[[done]]", 8).is_none());
        let names = vec!["Beta".to_string(), "Alpha".to_string(), "Bern".to_string()];
        assert_eq!(wiki_suggestions(&names, "be"), vec!["Beta", "Bern"]);
        assert_eq!(wiki_suggestions(&names, "").len(), 3);
        let mut s = text.to_string();
        let caret = accept_wiki_suggestion(&mut s, text.len(), start, "Beta");
        assert_eq!(s, "Hello [[Beta]] ");
        assert_eq!(caret, s.len());
    }

    #[test]
    fn wiki_preview_transforms_links_and_skips_code() {
        let src =
            "See [[Alpha]] and [[Beta|the beta]].\n\n```md\n[[Code]]\n```\nInline `[[Code]]` too.";
        let out = wikilink_preview_markdown(src);
        assert!(out.contains("[Alpha](wiki://416c706861)"));
        assert!(out.contains("[the beta](wiki://42657461)"));
        assert!(out.contains("```md\n[[Code]]\n```"));
        assert!(out.contains("Inline `[[Code]]` too."));
        assert_eq!(
            decode_wiki_url("wiki://416c706861").as_deref(),
            Some("Alpha")
        );
        assert_eq!(decode_wiki_url("wiki://c3a9"), Some("é".to_string()));
        assert!(decode_wiki_url("http://x").is_none());
    }

    #[test]
    fn pages_resolve_by_name_and_location() {
        let ws = workspace();
        let p = find_page_by_name(&ws, "alpha").unwrap();
        assert_eq!(p.notebook_folder, "my-notes");
        assert_eq!(p.section, "General");
        assert_eq!(p.filename, "Alpha.md");
        assert!(find_page_by_name(&ws, "missing").is_none());
        let q = find_page_by_location(&ws, "my-notes", "General", "Beta.md").unwrap();
        assert_eq!(q.notebook_name, "My Notes");
        assert_eq!(collect_page_names(&ws), vec!["Alpha", "Beta"]);
    }

    #[test]
    fn search_grouping_sorts_notebooks_sections_lines_pages() {
        let content = vec![
            SearchResult {
                notebook: "B".into(),
                section: "Z".into(),
                page_name: "P".into(),
                filename: "P.md".into(),
                line_number: 5,
                line_content: "x".into(),
            },
            SearchResult {
                notebook: "A".into(),
                section: "Y".into(),
                page_name: "Q".into(),
                filename: "Q.md".into(),
                line_number: 2,
                line_content: "x".into(),
            },
            SearchResult {
                notebook: "B".into(),
                section: "Z".into(),
                page_name: "P".into(),
                filename: "P.md".into(),
                line_number: 1,
                line_content: "x".into(),
            },
        ];
        let groups = group_content_results(&content);
        assert_eq!(groups[0].notebook, "A");
        assert_eq!(groups[1].sections[0].pages[0].lines[0].line_number, 1);
        assert_eq!(groups[1].sections[0].pages[0].lines[1].line_number, 5);

        let tags = vec![
            TagSearchResult {
                notebook: "A".into(),
                section: "S".into(),
                page_name: "Zeta".into(),
                filename: "Zeta.md".into(),
                tags: vec!["x".into()],
            },
            TagSearchResult {
                notebook: "A".into(),
                section: "S".into(),
                page_name: "alpha".into(),
                filename: "alpha.md".into(),
                tags: vec!["x".into()],
            },
        ];
        let grouped = group_tag_results(&tags);
        assert_eq!(grouped[0].sections[0].pages[0].page_name, "alpha");
    }

    #[test]
    fn highlight_parts_is_case_insensitive() {
        let parts = highlight_parts("Hello World hello", "HELLO");
        assert_eq!(
            parts,
            vec![
                ("Hello".to_string(), true),
                (" World ".to_string(), false),
                ("hello".to_string(), true)
            ]
        );
        assert_eq!(highlight_parts("abc", ""), vec![("abc".to_string(), false)]);
    }

    #[test]
    fn formatting_wraps_and_toggles_prefixes() {
        let (out, a, b) = apply_format("hello world", 0, 5, FormatKind::Bold);
        assert_eq!(out, "**hello** world");
        assert_eq!((a, b), (2, 7));
        let (out, _, _) = apply_format("one\ntwo", 0, 7, FormatKind::BulletList);
        assert_eq!(out, "- one\n- two");
        let (out2, _, _) = apply_format(&out, 0, out.len(), FormatKind::BulletList);
        assert_eq!(out2, "one\ntwo");
        let (out, a, b) = apply_format("click", 0, 0, FormatKind::Link);
        assert_eq!(out, "[link](url)click");
        assert_eq!(&out[a..b], "link");
        let (out, _, _) = apply_format("title", 0, 0, FormatKind::Heading);
        assert_eq!(out, "# title");
    }

    #[test]
    fn page_filter_matches_case_insensitively() {
        let pages = vec![
            PageInfo {
                name: "Alpha".into(),
                filename: "Alpha.md".into(),
            },
            PageInfo {
                name: "Beta".into(),
                filename: "Beta.md".into(),
            },
        ];
        assert_eq!(filter_pages(&pages, "AL").len(), 1);
        assert_eq!(filter_pages(&pages, "  ").len(), 2);
    }
}
