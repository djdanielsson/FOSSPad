//! Rune element tree for FOSSPad.

use rune::tok::type_;
use rune::{
    col, el, row, spacer, text, text_input, Color, Cursor, Cx, El, Key, KeyEvent, ScrollSpec,
    TextEdit, Tx,
};
use rune_kit::{Kit, Markdown, MarkdownStyle};

use super::model::{
    filter_pages, group_content_results, group_tag_results, highlight_parts, quick_pages,
    quick_results, wikilink_preview_markdown, ContentNotebookGroup, FormatKind, TagNotebookGroup,
};
use super::theme::{tag_chip_colors, ColorField, ResolvedTheme};
use super::{
    code_editor, DeleteTarget, EditorMode, Overlay, QuickState, SearchMode, SettingsField,
    SettingsState, SettingsTab, State, NOTEBOOK_COLORS,
};

const DANGER: Color = Color {
    r: 0.86,
    g: 0.24,
    b: 0.24,
    a: 1.0,
};
const SUCCESS: Color = Color {
    r: 0.16,
    g: 0.62,
    b: 0.34,
    a: 1.0,
};

fn btn(key: impl Into<String>, label: impl Into<String>, r: &ResolvedTheme, primary: bool) -> El {
    let key = key.into();
    let label = label.into();
    let fill = if primary { r.accent } else { r.bg_tertiary };
    let ink = if primary {
        Color::WHITE
    } else {
        r.text_primary
    };
    el().key(key.clone())
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(30.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .hover_fill(if primary { r.accent_hover } else { r.bg_hover })
        .press_fill(r.bg_active)
        .child(text(label).font(type_::LABEL).color(ink))
}

fn danger_btn(key: impl Into<String>, label: impl Into<String>, r: &ResolvedTheme) -> El {
    let key = key.into();
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(30.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(r.bg_tertiary)
        .border(1.0, DANGER.alpha(0.6))
        .hover_fill(DANGER.alpha(0.18))
        .press_fill(DANGER.alpha(0.3))
        .child(text(label).font(type_::LABEL).color(DANGER))
}

fn style_input(input: El, r: &ResolvedTheme) -> El {
    input
        .color(r.text_primary)
        .fill(r.bg_primary)
        .border(1.0, r.border)
        .focus_border(r.accent)
        .h(32.0)
        .px(9.0)
        .radius(6.0)
}

fn heading(key: impl Into<String>, value: impl Into<String>, r: &ResolvedTheme) -> El {
    let key = key.into();
    let value = value.into();
    text(value)
        .key(key)
        .role("heading")
        .level(1)
        .font(type_::TITLE)
        .color(r.text_primary)
}

fn modal_backdrop(child: El) -> El {
    el().key("modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.48,
        })
        .child(child)
}

fn modal_dialog(key: &str, title: &str, width: f32, r: &ResolvedTheme) -> El {
    col()
        .key(key)
        .role("dialog")
        .labelled_by(format!("{key}-title"))
        .w(width)
        .max_h(640.0)
        .padding(18.0)
        .gap(12.0)
        .radius(10.0)
        .fill(r.bg_secondary)
        .border(1.0, r.border)
        .shadow(
            12.0,
            28.0,
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.35,
            },
        )
        .modal_tx(true, State::cancel_overlay)
        .on_escape(State::cancel_overlay)
        .child(
            text(title)
                .key(format!("{key}-title"))
                .role("heading")
                .level(2)
                .font(type_::TITLE)
                .color(r.text_primary),
        )
}

// ---------------------------------------------------------------------------------------------
// Welcome
// ---------------------------------------------------------------------------------------------

fn welcome_view(s: &State, r: &ResolvedTheme) -> El {
    let mut card = col()
        .key("welcome-card")
        .w(560.0)
        .max_w(620.0)
        .padding(28.0)
        .gap(14.0)
        .radius(14.0)
        .fill(r.bg_secondary)
        .border(1.0, r.border)
        .shadow(
            14.0,
            34.0,
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.25,
            },
        )
        .child(heading("welcome-title", "FOSSPad", r))
        .child(
            text("Open a folder of Markdown notebooks, or create a new workspace.")
                .font(type_::BODY)
                .color(r.text_secondary),
        );

    let mut path_input = style_input(
        text_input(&s.welcome_path, type_::BODY)
            .key("welcome-path")
            .label("Workspace path")
            .placeholder("~/Notes or /path/to/workspace", r.text_muted)
            .required(true)
            .autofocus()
            .w_full()
            .on_edit(|s: &mut State| &mut s.welcome_path)
            .on_submit(|s: &mut State, tx: &mut Tx| s.welcome_submit(tx)),
        r,
    );
    if s.welcome_error.is_some() {
        path_input = path_input.invalid(true).described_by("welcome-error");
    }
    card = card.child(
        col()
            .w_full()
            .gap(6.0)
            .child(
                text("Workspace path")
                    .font(type_::LABEL)
                    .color(r.text_secondary),
            )
            .child(path_input),
    );
    if let Some(err) = &s.welcome_error {
        card = card.child(
            text(err.clone())
                .key("welcome-error")
                .role("alert")
                .font(type_::LABEL)
                .color(DANGER),
        );
    }
    card = card.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                btn("welcome-browse", "Browse…", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.browse_workspace(tx)),
            )
            .child(spacer())
            .child(
                btn("welcome-create", "Create Folder", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.welcome_create(tx)),
            )
            .child(
                btn("welcome-open", "Open Workspace", r, true)
                    .on_press(|s: &mut State, tx: &mut Tx| s.welcome_submit(tx)),
            ),
    );
    if s.welcome_offer_create {
        card = card.child(
            col()
                .key("welcome-offer")
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(r.bg_tertiary)
                .border(1.0, r.border)
                .child(
                    text("That folder does not exist yet. Create it and open it as a workspace?")
                        .font(type_::BODY)
                        .color(r.text_primary),
                )
                .child(
                    row().gap(8.0).child(
                        btn("welcome-create-confirm", "Create & Open", r, true)
                            .on_press(|s: &mut State, tx: &mut Tx| s.welcome_create(tx)),
                    ),
                ),
        );
    }

    if !s.recent.is_empty() {
        let mut list = col().key("welcome-recent").w_full().gap(4.0).child(
            text("Recent workspaces")
                .font(type_::LABEL)
                .color(r.text_secondary),
        );
        for (index, path) in s.recent.iter().enumerate() {
            let path_owned = path.clone();
            list = list.child(
                el().key(format!("recent-{index}"))
                    .role("button")
                    .label(path.clone())
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(6.0)
                    .fill(r.bg_tertiary)
                    .hover_fill(r.bg_hover)
                    .press_fill(r.bg_active)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.open_workspace_path(&path_owned, tx);
                    })
                    .child(
                        text(path.clone())
                            .font(type_::BODY)
                            .color(r.text_primary)
                            .truncate(),
                    ),
            );
        }
        card = card.child(list);
    }

    col()
        .key("welcome")
        .w_full()
        .h_full()
        .center()
        .fill(r.bg_primary)
        .child(card)
}

// ---------------------------------------------------------------------------------------------
// Workspace shell
// ---------------------------------------------------------------------------------------------

fn sidebar(s: &State, r: &ResolvedTheme) -> El {
    let mut col_view = col()
        .key("sidebar")
        .role("navigation")
        .label("Workspace navigation")
        .w(250.0)
        .h_full()
        .min_h(0.0)
        .padding(10.0)
        .gap(8.0)
        .fill(r.bg_secondary)
        .border(1.0, r.border_subtle);

    // Notebooks
    col_view = col_view.child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(
                text("Notebooks")
                    .font(type_::SECTION)
                    .color(r.text_secondary),
            )
            .child(
                btn("new-notebook", "+", r, false)
                    .label("New notebook")
                    .on_press(|s: &mut State| s.open_new_notebook()),
            ),
    );
    let mut nb_list = col().key("notebook-list").w_full().gap(3.0);
    if let Some(ws) = &s.workspace {
        for (i, nb) in ws.notebooks.iter().enumerate() {
            let selected = s.active_notebook.as_deref() == Some(nb.name.as_str());
            let color = super::theme::color(&nb.color);
            let name = nb.name.clone();
            let del_name = nb.name.clone();
            nb_list = nb_list.child(
                row()
                    .key(format!("notebook-row-{i}"))
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        el().key(format!("notebook-select-{i}"))
                            .role("button")
                            .label(nb.name.clone())
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .grow(1.0)
                            .shrink()
                            .px(8.0)
                            .py(6.0)
                            .gap(7.0)
                            .center_y()
                            .radius(6.0)
                            .fill(if selected {
                                r.accent.alpha(0.16)
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                s.select_notebook(&name, tx)
                            })
                            .child(el().size(9.0, 9.0).radius(4.5).fill(color))
                            .child(
                                text(nb.name.clone())
                                    .font(type_::LABEL)
                                    .color(r.text_primary)
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().key(format!("notebook-delete-{i}"))
                            .role("button")
                            .label(format!("Delete notebook {}", nb.name))
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .size(24.0, 24.0)
                            .center()
                            .radius(5.0)
                            .fill(Color::TRANSPARENT)
                            .hover_fill(DANGER.alpha(0.18))
                            .on_press(move |s: &mut State| {
                                s.request_delete_notebook(del_name.clone())
                            })
                            .child(text("×").font(type_::LABEL).color(DANGER)),
                    ),
            );
        }
        if ws.notebooks.is_empty() {
            nb_list = nb_list.child(
                text("No notebooks yet")
                    .font(type_::LABEL)
                    .color(r.text_muted),
            );
        }
    }
    col_view = col_view.child(nb_list);

    // Sections
    let active_nb = s.workspace.as_ref().and_then(|ws| {
        let name = s.active_notebook.as_ref()?;
        ws.notebooks.iter().find(|nb| &nb.name == name)
    });
    col_view = col_view.child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(
                text("Sections")
                    .font(type_::SECTION)
                    .color(r.text_secondary),
            )
            .child(
                btn("new-section", "+", r, false)
                    .label("New section")
                    .on_press(|s: &mut State| s.open_new_section()),
            ),
    );
    let mut sec_list = col().key("section-list").w_full().gap(3.0);
    if let Some(nb) = active_nb {
        for (i, sec) in nb.sections.iter().enumerate() {
            let selected = s.active_section.as_deref() == Some(sec.name.as_str());
            let nb_name = nb.name.clone();
            let sec_name = sec.name.clone();
            let sec_name_del = sec.name.clone();
            let nb_name_del = nb.name.clone();
            sec_list = sec_list.child(
                row()
                    .key(format!("section-row-{i}"))
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(
                        el().key(format!("section-select-{i}"))
                            .role("button")
                            .label(sec.name.clone())
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .grow(1.0)
                            .shrink()
                            .px(8.0)
                            .py(6.0)
                            .radius(6.0)
                            .fill(if selected {
                                r.accent.alpha(0.16)
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                s.select_section(&nb_name, &sec_name, tx)
                            })
                            .child(
                                text(format!("{}  ({})", sec.name, sec.pages.len()))
                                    .font(type_::LABEL)
                                    .color(r.text_primary)
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().key(format!("section-delete-{i}"))
                            .role("button")
                            .label(format!("Delete section {}", sec.name))
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .size(24.0, 24.0)
                            .center()
                            .radius(5.0)
                            .fill(Color::TRANSPARENT)
                            .hover_fill(DANGER.alpha(0.18))
                            .on_press(move |s: &mut State| {
                                s.request_delete_section(nb_name_del.clone(), sec_name_del.clone())
                            })
                            .child(text("×").font(type_::LABEL).color(DANGER)),
                    ),
            );
        }
    }
    col_view = col_view.child(sec_list);

    // Pages
    col_view = col_view.child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(text("Pages").font(type_::SECTION).color(r.text_secondary))
            .child(
                row()
                    .gap(4.0)
                    .child(
                        btn("import-markdown", "Import", r, false)
                            .on_press(|s: &mut State, tx: &mut Tx| s.import_markdown(tx)),
                    )
                    .child(
                        btn("new-page", "+", r, false)
                            .label("New page")
                            .on_press(|s: &mut State| s.open_new_page()),
                    ),
            ),
    );
    col_view = col_view.child(style_input(
        text_input(&s.page_filter, type_::BODY)
            .key("page-filter")
            .label("Filter pages")
            .placeholder("Filter pages…", r.text_muted)
            .w_full()
            .on_edit(|s: &mut State| &mut s.page_filter),
        r,
    ));

    let active_sec = active_nb.and_then(|nb| {
        let name = s.active_section.as_ref()?;
        nb.sections.iter().find(|sec| &sec.name == name)
    });
    let mut pages_list = col()
        .key("page-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(3.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if let (Some(nb), Some(sec)) = (active_nb, active_sec) {
        let filtered = filter_pages(&sec.pages, &s.page_filter.text);
        if filtered.is_empty() {
            pages_list = pages_list.child(text("No pages").font(type_::LABEL).color(r.text_muted));
        }
        for (i, page) in filtered.iter().enumerate() {
            let selected = s
                .active_page
                .as_ref()
                .is_some_and(|p| p.filename == page.filename);
            let nb_name = nb.name.clone();
            let sec_name = sec.name.clone();
            let filename_select = page.filename.clone();
            let nb_del = nb.name.clone();
            let sec_del = sec.name.clone();
            let filename_del = page.filename.clone();
            let name_del = page.name.clone();
            let nb_rename = nb.name.clone();
            let sec_rename = sec.name.clone();
            let filename_rename = page.filename.clone();
            pages_list = pages_list.child(
                row()
                    .key(format!("page-row-{i}-{}", page.filename))
                    .w_full()
                    .gap(3.0)
                    .center_y()
                    .child(
                        el().key(format!("page-select-{i}"))
                            .role("button")
                            .label(page.name.clone())
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .grow(1.0)
                            .shrink()
                            .px(8.0)
                            .py(6.0)
                            .radius(6.0)
                            .fill(if selected {
                                r.accent.alpha(0.18)
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                s.select_page(&nb_name, &sec_name, &filename_select, tx)
                            })
                            .child(
                                text(page.name.clone())
                                    .font(type_::BODY)
                                    .color(r.text_primary)
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().key(format!("page-rename-{i}"))
                            .role("button")
                            .label(format!("Rename page {}", page.name))
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .size(24.0, 24.0)
                            .center()
                            .radius(5.0)
                            .fill(Color::TRANSPARENT)
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                if s.active_page
                                    .as_ref()
                                    .is_some_and(|p| p.filename == filename_rename)
                                {
                                    s.open_rename_page();
                                } else {
                                    s.select_page(&nb_rename, &sec_rename, &filename_rename, tx);
                                }
                            })
                            .child(text("✎").font(type_::LABEL).color(r.text_secondary)),
                    )
                    .child(
                        el().key(format!("page-delete-{i}"))
                            .role("button")
                            .label(format!("Delete page {}", page.name))
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .size(24.0, 24.0)
                            .center()
                            .radius(5.0)
                            .fill(Color::TRANSPARENT)
                            .hover_fill(DANGER.alpha(0.18))
                            .on_press(move |s: &mut State| {
                                s.request_delete_page(
                                    nb_del.clone(),
                                    sec_del.clone(),
                                    filename_del.clone(),
                                    name_del.clone(),
                                );
                            })
                            .child(text("×").font(type_::LABEL).color(DANGER)),
                    ),
            );
        }
    }
    col_view = col_view.child(pages_list);
    col_view
}

fn editor_toolbar(s: &State, r: &ResolvedTheme) -> El {
    let mut bar = row().key("editor-toolbar").w_full().gap(5.0).flex_wrap();
    let items: [(&str, &str, FormatKind); 8] = [
        ("format-bold", "B", FormatKind::Bold),
        ("format-italic", "I", FormatKind::Italic),
        ("format-code", "`", FormatKind::InlineCode),
        ("format-link", "Link", FormatKind::Link),
        ("format-heading", "H", FormatKind::Heading),
        ("format-bullet", "•", FormatKind::BulletList),
        ("format-numbered", "1.", FormatKind::NumberedList),
        ("format-quote", "Quote", FormatKind::Quote),
    ];
    for (key, label, kind) in items {
        bar = bar.child(
            btn(key, label, r, false)
                .disabled(s.editor_mode != EditorMode::Edit)
                .on_press(move |s: &mut State, tx: &mut Tx| s.format_selection(kind, tx)),
        );
    }
    bar
}

fn tag_bar(s: &State, r: &ResolvedTheme) -> El {
    let mut bar = row()
        .key("tag-bar")
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .center_y();
    bar = bar.child(text("Tags:").font(type_::LABEL).color(r.text_secondary));
    for (i, tag) in s.page_tags.iter().enumerate() {
        let (bg, fg, border) = tag_chip_colors(tag);
        let tag_remove = tag.clone();
        bar = bar.child(
            row()
                .key(format!("tag-chip-{i}"))
                .gap(4.0)
                .center_y()
                .px(7.0)
                .py(3.0)
                .radius(10.0)
                .fill(bg)
                .border(1.0, border)
                .child(text(tag.clone()).font(type_::LABEL).color(fg))
                .child(
                    el().key(format!("tag-remove-{i}"))
                        .role("button")
                        .label(format!("Remove tag {tag}"))
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .px(3.0)
                        .radius(8.0)
                        .hover_fill(border)
                        .on_press(move |s: &mut State, tx: &mut Tx| s.remove_tag(&tag_remove, tx))
                        .child(text("×").font(type_::LABEL).color(fg)),
                ),
        );
    }
    if s.tag_add_open {
        bar = bar.child(
            style_input(
                text_input(&s.tag_draft, type_::BODY)
                    .key("tag-input")
                    .label("Add tag")
                    .placeholder("tag, another", r.text_muted)
                    .w(160.0)
                    .autofocus()
                    .on_edit(|s: &mut State| &mut s.tag_draft)
                    .on_submit(|s: &mut State, tx: &mut Tx| s.commit_tag_draft(tx))
                    .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
                        if matches!(ev.key, Key::Escape) {
                            s.tag_add_open = false;
                            s.tag_draft.replace_text("");
                            tx.instant();
                            true
                        } else {
                            false
                        }
                    }),
                r,
            )
            .h(26.0),
        );
        bar = bar.child(
            btn("tag-commit", "Add", r, true)
                .on_press(|s: &mut State, tx: &mut Tx| s.commit_tag_draft(tx)),
        );
    } else {
        bar = bar
            .child(btn("tag-add", "+ Tag", r, false).on_press(|s: &mut State| s.toggle_tag_add()));
    }
    bar
}

fn active_page_header(s: &State, r: &ResolvedTheme) -> El {
    let name = s
        .active_page
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let mode_btn = |key: &str, label: &str, mode: EditorMode| {
        let active = s.editor_mode == mode;
        btn(key, label, r, active)
            .on_press(move |s: &mut State, tx: &mut Tx| s.set_editor_mode(mode, tx))
    };
    row()
        .key("page-header")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(name)
                .key("page-title")
                .role("heading")
                .level(2)
                .font(type_::TITLE)
                .color(r.text_primary)
                .grow(1.0)
                .shrink()
                .truncate(),
        )
        .child(mode_btn("mode-edit", "Edit", EditorMode::Edit))
        .child(mode_btn("mode-preview", "Preview", EditorMode::Preview))
        .child(mode_btn("mode-source", "Source", EditorMode::Source))
        .child(
            btn("save-page", "Save", r, true)
                .on_press(|s: &mut State, tx: &mut Tx| s.save_command(tx)),
        )
        .child(
            btn("rename-page", "Rename", r, false).on_press(|s: &mut State| s.open_rename_page()),
        )
        .child(
            danger_btn("delete-page", "Delete", r).on_press(|s: &mut State| {
                let (Some(nb), Some(sec), Some(page)) = (
                    s.active_notebook.clone(),
                    s.active_section.clone(),
                    s.active_page.clone(),
                ) else {
                    return;
                };
                s.request_delete_page(nb, sec, page.filename, page.name);
            }),
        )
}

fn editor_area(s: &State, r: &ResolvedTheme) -> El {
    if s.active_page.is_none() {
        return col()
            .key("editor-empty")
            .w_full()
            .h_full()
            .center()
            .gap(10.0)
            .child(
                text("No page selected")
                    .font(type_::TITLE)
                    .color(r.text_secondary),
            )
            .child(
                btn("empty-new-page", "New Page", r, true)
                    .on_press(|s: &mut State| s.open_new_page()),
            );
    }

    let kit: Kit = r.kit();
    let settings = &s.settings.editor;
    let content: El = match s.editor_mode {
        EditorMode::Edit => {
            let mut stack = col().key("edit-mode").w_full().h_full().min_h(0.0).gap(6.0);
            stack = stack.child(editor_toolbar(s, r));
            if !s.wiki_suggestions.is_empty() {
                let mut popup = col()
                    .key("wiki-suggestions")
                    .role("listbox")
                    .label("Wiki-link suggestions")
                    .w_full()
                    .max_w(360.0)
                    .gap(2.0)
                    .padding(5.0)
                    .radius(7.0)
                    .fill(r.bg_secondary)
                    .border(1.0, r.border)
                    .shadow(
                        4.0,
                        10.0,
                        Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.2,
                        },
                    );
                for (i, name) in s.wiki_suggestions.iter().enumerate() {
                    let selected = i == s.wiki_index;
                    popup = popup.child(
                        el().key(format!("wiki-item-{i}"))
                            .role("option")
                            .label(name.clone())
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .w_full()
                            .px(7.0)
                            .py(5.0)
                            .radius(5.0)
                            .fill(if selected {
                                r.accent.alpha(0.2)
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                s.accept_wiki_index(i, tx);
                            })
                            .child(text(name.clone()).font(type_::BODY).color(r.text_primary)),
                    );
                }
                stack = stack.child(popup);
            }
            let editor = code_editor(
                &s.body_edit,
                settings,
                &kit,
                "body-editor",
                |s: &mut State| &mut s.body_edit,
                |s: &mut State, tx: &mut Tx| s.body_changed(tx),
                |s: &mut State, ev: &KeyEvent, tx: &mut Tx| s.editor_key(ev, tx),
            );
            stack = stack.child(
                col()
                    .key("body-editor-wrap")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .fill(r.bg_primary)
                    .child(editor),
            );
            stack
        }
        EditorMode::Source => {
            let editor = code_editor(
                &s.source_edit,
                settings,
                &kit,
                "source-editor",
                |s: &mut State| &mut s.source_edit,
                |s: &mut State, tx: &mut Tx| s.source_changed(tx),
                |_: &mut State, _: &KeyEvent, _: &mut Tx| false,
            );
            col()
                .key("source-mode")
                .w_full()
                .h_full()
                .min_h(0.0)
                .gap(6.0)
                .child(
                    text("Source mode edits the full file, including front matter.")
                        .font(type_::LABEL)
                        .color(r.text_secondary),
                )
                .child(
                    col()
                        .key("source-editor-wrap")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .fill(r.bg_primary)
                        .child(editor),
                )
        }
        EditorMode::Preview => {
            let source = wikilink_preview_markdown(&super::State::current_markdown(s));
            let style = MarkdownStyle::from_kit(&kit);
            let preview = Markdown::new(source)
                .key("preview-markdown")
                .style(style)
                .selectable(true)
                .on_link_tx(|s: &mut State, url: &str, tx: &mut Tx| s.handle_link(url, tx))
                .build(&kit);
            col()
                .key("preview-mode")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .padding(18.0)
                .child(
                    col()
                        .key("preview-content")
                        .w_full()
                        .max_w(820.0)
                        .child(preview),
                )
        }
    };

    col()
        .key("editor-area")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .padding(12.0)
        .child(active_page_header(s, r))
        .child(tag_bar(s, r))
        .child(content)
}

fn backlinks_panel(s: &State, r: &ResolvedTheme) -> El {
    let mut panel = col()
        .key("backlinks-panel")
        .role("region")
        .label("Backlinks")
        .w(220.0)
        .h_full()
        .min_h(0.0)
        .padding(10.0)
        .gap(8.0)
        .fill(r.bg_secondary)
        .border(1.0, r.border_subtle)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("Backlinks")
                        .font(type_::SECTION)
                        .color(r.text_secondary),
                )
                .child(
                    btn("hide-backlinks", "×", r, false)
                        .on_press(|s: &mut State| s.toggle_backlinks()),
                ),
        );
    if s.backlinks.is_empty() {
        panel = panel.child(
            text("No pages link here yet.")
                .font(type_::LABEL)
                .color(r.text_muted),
        );
    } else {
        let mut list = col()
            .key("backlinks-list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(4.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            });
        for (i, link) in s.backlinks.iter().enumerate() {
            let nb = link.notebook.clone();
            let sec = link.section.clone();
            let filename = link.filename.clone();
            let label = link.page_name.clone();
            let line = link.line_content.clone();
            list = list.child(
                el().key(format!("backlink-{i}"))
                    .role("button")
                    .label(format!("Open backlink from {label}"))
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .padding(7.0)
                    .gap(3.0)
                    .radius(6.0)
                    .fill(r.bg_tertiary)
                    .hover_fill(r.bg_hover)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.navigate_location(&nb, &sec, &filename, tx);
                    })
                    .child(
                        text(label)
                            .font(type_::LABEL)
                            .color(r.text_primary)
                            .truncate(),
                    )
                    .child(
                        text(line)
                            .font(type_::LABEL)
                            .color(r.text_secondary)
                            .truncate(),
                    ),
            );
        }
        panel = panel.child(list);
    }
    panel
}

fn top_bar(s: &State, r: &ResolvedTheme) -> El {
    let path = s
        .workspace
        .as_ref()
        .map(|w| w.path.clone())
        .unwrap_or_default();
    row()
        .key("topbar")
        .w_full()
        .h(46.0)
        .padding(8.0)
        .gap(8.0)
        .center_y()
        .fill(r.bg_secondary)
        .border(1.0, r.border_subtle)
        .child(text("FOSSPad").font(type_::TITLE).color(r.text_primary))
        .child(
            text(path)
                .font(type_::LABEL)
                .color(r.text_muted)
                .truncate()
                .grow(1.0)
                .shrink(),
        )
        .child(
            btn("open-quick-switcher", "Quick Switcher", r, false)
                .on_press(|s: &mut State| s.open_quick_switcher()),
        )
        .child(
            btn("open-search", "Search", r, false)
                .on_press(|s: &mut State| s.open_search(SearchMode::Content)),
        )
        .child(
            btn("open-tag-search", "Tags", r, false)
                .on_press(|s: &mut State| s.open_search(SearchMode::Tags)),
        )
        .child(
            btn("open-settings", "Settings", r, false).on_press(|s: &mut State| s.open_settings()),
        )
        .child(
            btn("close-workspace", "Close", r, false)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_workspace(tx)),
        )
}

fn status_bar(s: &State, r: &ResolvedTheme) -> El {
    let path = s
        .workspace
        .as_ref()
        .map(|w| w.path.clone())
        .unwrap_or_default();
    let page = s
        .active_page
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let state_label = if s.dirty {
        "Unsaved changes"
    } else if s.active_page.is_some() {
        "Saved"
    } else {
        "No page selected"
    };
    col()
        .key("status-region")
        .w_full()
        .gap(4.0)
        .child(
            row()
                .key("status-bar")
                .role("status")
                .w_full()
                .h(26.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .fill(r.bg_tertiary)
                .border(1.0, r.border_subtle)
                .child(
                    text(path.to_string())
                        .font(type_::LABEL)
                        .color(r.text_secondary)
                        .truncate()
                        .shrink(),
                )
                .child(
                    text(if page.is_empty() {
                        String::new()
                    } else {
                        format!("• {page}")
                    })
                    .font(type_::LABEL)
                    .color(r.text_secondary),
                )
                .child(spacer())
                .child(text(state_label).font(type_::LABEL).color(r.text_secondary)),
        )
        .child(if s.toasts.is_empty() {
            el().key("toasts-empty").h(0.0)
        } else {
            let mut toasts = row()
                .key("toasts")
                .w_full()
                .padding(6.0)
                .gap(8.0)
                .flex_wrap();
            for toast in &s.toasts {
                let id = toast.id;
                let color = if toast.ok { SUCCESS } else { DANGER };
                toasts = toasts.child(
                    row()
                        .key(format!("toast-{}", toast.id))
                        .role("status")
                        .padding(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(r.bg_secondary)
                        .border(1.0, color)
                        .child(
                            text(toast.text.clone())
                                .font(type_::LABEL)
                                .color(r.text_primary),
                        )
                        .child(
                            el().key(format!("toast-dismiss-{}", toast.id))
                                .role("button")
                                .label("Dismiss notification")
                                .focusable(true)
                                .cursor(Cursor::Pointer)
                                .size(20.0, 20.0)
                                .center()
                                .on_press(move |s: &mut State| s.dismiss_toast(id))
                                .child(text("×").font(type_::LABEL).color(r.text_secondary)),
                        ),
                );
            }
            toasts
        })
}

fn shell_view(s: &State, r: &ResolvedTheme) -> El {
    let mut body = row()
        .key("shell-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(sidebar(s, r))
        .child(
            col()
                .key("main-pane")
                .role("main")
                .grow(1.0)
                .shrink()
                .h_full()
                .min_h(0.0)
                .child(editor_area(s, r)),
        );
    if s.backlinks_open {
        body = body.child(backlinks_panel(s, r));
    }
    let mut shell = col()
        .key("shell")
        .w_full()
        .h_full()
        .fill(r.bg_primary)
        .child(top_bar(s, r))
        .child(body);
    if let Some(banner) = &s.close_banner {
        shell = shell.child(
            row()
                .key("close-banner")
                .role("alert")
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .center_y()
                .fill(DANGER.alpha(0.16))
                .border(1.0, DANGER.alpha(0.5))
                .child(
                    text(banner.clone())
                        .font(type_::LABEL)
                        .color(r.text_primary)
                        .grow(1.0),
                )
                .child(
                    btn("close-banner-dismiss", "Dismiss", r, false)
                        .on_press(|s: &mut State| s.close_banner_dismiss()),
                ),
        );
    }
    shell.child(status_bar(s, r))
}

// ---------------------------------------------------------------------------------------------
// Search overlay
// ---------------------------------------------------------------------------------------------

fn highlight_line(line: &str, query: &str, r: &ResolvedTheme) -> El {
    let mut row_view = row().w_full().gap(0.0).flex_wrap();
    for (part, is_match) in highlight_parts(line, query) {
        row_view = row_view.child(text(part).font(type_::BODY).color(if is_match {
            r.accent
        } else {
            r.text_primary
        }));
    }
    row_view
}

fn search_content_groups(groups: &[ContentNotebookGroup], query: &str, r: &ResolvedTheme) -> El {
    let mut list = col().key("search-content-results").w_full().gap(8.0);
    for (ngi, ng) in groups.iter().enumerate() {
        let mut nb_col = col()
            .key(format!("search-nb-{ngi}"))
            .w_full()
            .gap(4.0)
            .child(
                text(ng.notebook.clone())
                    .font(type_::SECTION)
                    .color(r.text_secondary),
            );
        for (sgi, sg) in ng.sections.iter().enumerate() {
            let mut sec_col = col()
                .key(format!("search-sec-{ngi}-{sgi}"))
                .w_full()
                .gap(3.0)
                .child(
                    text(sg.section.clone())
                        .font(type_::LABEL)
                        .color(r.text_muted),
                );
            for (pgi, pg) in sg.pages.iter().enumerate() {
                let nb_folder = pg
                    .lines
                    .first()
                    .map(|l| l.notebook.clone())
                    .unwrap_or_default();
                let sec_name = sg.section.clone();
                let filename = pg.filename.clone();
                let mut lines_col = col()
                    .key(format!("search-page-{ngi}-{sgi}-{pgi}"))
                    .w_full()
                    .padding(6.0)
                    .gap(2.0)
                    .radius(6.0)
                    .fill(r.bg_tertiary);
                for (li, line) in pg.lines.iter().enumerate() {
                    let nb = nb_folder.clone();
                    let sec = sec_name.clone();
                    let file = filename.clone();
                    let line_no = line.line_number;
                    lines_col = lines_col.child(
                        el().key(format!("search-line-{ngi}-{sgi}-{pgi}-{li}"))
                            .role("button")
                            .label(format!(
                                "{} line {}: {}",
                                pg.page_name, line_no, line.line_content
                            ))
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .w_full()
                            .px(4.0)
                            .py(3.0)
                            .radius(4.0)
                            .hover_fill(r.bg_hover)
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                s.navigate_location(&nb, &sec, &file, tx);
                            })
                            .child(
                                row()
                                    .w_full()
                                    .gap(7.0)
                                    .child(
                                        text(format!("{line_no}"))
                                            .font(type_::LABEL)
                                            .color(r.text_muted),
                                    )
                                    .child(highlight_line(&line.line_content, query, r).grow(1.0)),
                            ),
                    );
                }
                sec_col = sec_col.child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .child(
                            text(pg.page_name.clone())
                                .font(type_::TITLE)
                                .color(r.text_primary),
                        )
                        .child(lines_col),
                );
            }
            nb_col = nb_col.child(sec_col);
        }
        list = list.child(nb_col);
    }
    list
}

fn search_tag_groups(groups: &[TagNotebookGroup], r: &ResolvedTheme) -> El {
    let mut list = col().key("search-tag-results").w_full().gap(8.0);
    for (ngi, ng) in groups.iter().enumerate() {
        let mut nb_col = col().key(format!("tag-nb-{ngi}")).w_full().gap(4.0).child(
            text(ng.notebook.clone())
                .font(type_::SECTION)
                .color(r.text_secondary),
        );
        for (sgi, sg) in ng.sections.iter().enumerate() {
            let mut sec_col = col()
                .key(format!("tag-sec-{ngi}-{sgi}"))
                .w_full()
                .gap(3.0)
                .child(
                    text(sg.section.clone())
                        .font(type_::LABEL)
                        .color(r.text_muted),
                );
            for (pgi, page) in sg.pages.iter().enumerate() {
                let nb = page.notebook.clone();
                let sec = page.section.clone();
                let filename = page.filename.clone();
                let mut tags_row = row().gap(4.0).flex_wrap();
                for (ti, tag) in page.tags.iter().enumerate() {
                    let (bg, fg, border) = tag_chip_colors(tag);
                    tags_row = tags_row.child(
                        el().key(format!("tag-result-chip-{ngi}-{sgi}-{pgi}-{ti}"))
                            .px(6.0)
                            .py(2.0)
                            .radius(9.0)
                            .fill(bg)
                            .border(1.0, border)
                            .child(text(tag.clone()).font(type_::LABEL).color(fg)),
                    );
                }
                sec_col = sec_col.child(
                    el().key(format!("tag-result-{ngi}-{sgi}-{pgi}"))
                        .role("button")
                        .label(format!("Open {} with tags", page.page_name))
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .w_full()
                        .padding(7.0)
                        .gap(4.0)
                        .radius(6.0)
                        .fill(r.bg_tertiary)
                        .hover_fill(r.bg_hover)
                        .on_press(move |s: &mut State, tx: &mut Tx| {
                            s.navigate_location(&nb, &sec, &filename, tx)
                        })
                        .child(
                            text(page.page_name.clone())
                                .font(type_::BODY)
                                .color(r.text_primary),
                        )
                        .child(tags_row),
                );
            }
            nb_col = nb_col.child(sec_col);
        }
        list = list.child(nb_col);
    }
    list
}

fn search_overlay(st: &super::SearchState, r: &ResolvedTheme) -> El {
    let mut dialog = modal_dialog("search-dialog", "Search", 720.0, r).h(520.0);
    let content_active = st.mode == SearchMode::Content;
    let query = st.query.text.trim().to_string();
    dialog = dialog
        .child(
            row()
                .gap(6.0)
                .child(
                    btn("search-mode-content", "Content", r, content_active)
                        .on_press(|s: &mut State| s.set_search_mode(SearchMode::Content)),
                )
                .child(
                    btn("search-mode-tags", "Tags", r, !content_active)
                        .on_press(|s: &mut State| s.set_search_mode(SearchMode::Tags)),
                ),
        )
        .child(style_input(
            text_input(&st.query, type_::BODY)
                .key("search-input")
                .label("Search query")
                .placeholder(
                    if content_active {
                        "Search page content…"
                    } else {
                        "Search tags…"
                    },
                    r.text_muted,
                )
                .autofocus()
                .w_full()
                .on_edit(|s: &mut State| match &mut s.overlay {
                    Overlay::Search(st) => &mut st.query,
                    _ => &mut s.fallback_edit,
                })
                .on_input_change(|s: &mut State, _| s.search_query_changed()),
            r,
        ));
    if let Some(err) = &st.error {
        dialog = dialog.child(
            text(err.clone())
                .key("search-error")
                .role("alert")
                .font(type_::LABEL)
                .color(DANGER),
        );
    }
    let mut results = col()
        .key("search-results")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(6.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if query.is_empty() {
        results = results.child(
            text("Type to search across the workspace.")
                .font(type_::LABEL)
                .color(r.text_muted),
        );
    } else if content_active {
        let empty = st.content_results.is_empty();
        if empty {
            results = results.child(
                text("No matching content.")
                    .font(type_::LABEL)
                    .color(r.text_muted),
            );
        } else {
            let groups = group_content_results(&st.content_results);
            results = results.child(search_content_groups(&groups, &query, r));
        }
    } else if st.tag_results.is_empty() {
        results = results.child(
            text("No pages with that tag.")
                .font(type_::LABEL)
                .color(r.text_muted),
        );
    } else {
        let groups = group_tag_results(&st.tag_results);
        results = results.child(search_tag_groups(&groups, r));
    }
    dialog = dialog
        .child(results)
        .child(row().w_full().justify_end().child(
            btn("search-close", "Close", r, false).on_press(|s: &mut State, tx: &mut Tx| {
                s.overlay = Overlay::None;
                tx.instant();
            }),
        ));
    dialog
}

// ---------------------------------------------------------------------------------------------
// Quick switcher
// ---------------------------------------------------------------------------------------------

fn quick_overlay(s: &State, st: &QuickState, r: &ResolvedTheme) -> El {
    let mut dialog = modal_dialog("quick-dialog", "Quick Switcher", 580.0, r).h(420.0);
    dialog = dialog.child(style_input(
        text_input(&st.query, type_::BODY)
            .key("quick-input")
            .label("Quick switcher query")
            .placeholder("Jump to a page…", r.text_muted)
            .autofocus()
            .w_full()
            .on_edit(|s: &mut State| match &mut s.overlay {
                Overlay::QuickSwitcher(st) => &mut st.query,
                _ => &mut s.fallback_edit,
            })
            .on_input_change(|s: &mut State, _| s.quick_query_changed())
            .on_input_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| s.quick_key(ev, tx)),
        r,
    ));
    let results = s
        .workspace
        .as_ref()
        .map(|ws| quick_results(&quick_pages(ws), &st.query.text))
        .unwrap_or_default();
    let mut list = col()
        .key("quick-results")
        .role("listbox")
        .label("Pages")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(3.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if results.is_empty() {
        list = list.child(
            text("No matching pages")
                .font(type_::LABEL)
                .color(r.text_muted),
        );
    }
    for (i, page) in results.iter().enumerate() {
        let selected = i == st.selected;
        let page_clone = page.clone();
        list = list.child(
            el().key(format!("quick-item-{i}"))
                .role("option")
                .label(page.page_name.clone())
                .focusable(true)
                .focus_selected(selected)
                .cursor(Cursor::Pointer)
                .w_full()
                .px(9.0)
                .py(7.0)
                .gap(3.0)
                .radius(6.0)
                .fill(if selected {
                    r.accent.alpha(0.18)
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if selected {
                        r.accent.alpha(0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(r.bg_hover)
                .on_press(move |s: &mut State, tx: &mut Tx| s.navigate_quick(&page_clone, tx))
                .child(
                    text(page.page_name.clone())
                        .font(type_::BODY)
                        .color(r.text_primary),
                )
                .child(
                    text(format!("{} / {}", page.notebook, page.section))
                        .font(type_::LABEL)
                        .color(r.text_secondary),
                ),
        );
    }
    dialog.child(list).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("↑↓ navigate · Enter open · Esc close")
                    .font(type_::LABEL)
                    .color(r.text_muted)
                    .grow(1.0),
            )
            .child(
                btn("quick-close", "Close", r, false).on_press(|s: &mut State, tx: &mut Tx| {
                    s.overlay = Overlay::None;
                    tx.instant();
                }),
            ),
    )
}

// ---------------------------------------------------------------------------------------------
// Settings overlay
// ---------------------------------------------------------------------------------------------

fn settings_settings_input(
    edit: &TextEdit,
    key: &str,
    label: &str,
    field: SettingsField,
    r: &ResolvedTheme,
) -> El {
    let mut input = style_input(
        text_input(edit, type_::BODY)
            .key(key)
            .label(label)
            .w_full()
            .on_edit(move |s: &mut State| s.settings_field_mut(field)),
        r,
    );
    if !matches!(
        field,
        SettingsField::GitRemote
            | SettingsField::GitCloneUrl
            | SettingsField::GitCommitMessage
            | SettingsField::GitSshKey
            | SettingsField::GitGpgKey
            | SettingsField::CredUser
            | SettingsField::CredToken
    ) {
        input = input.on_input_change(move |s: &mut State, tx: &mut Tx| {
            s.settings_field_changed(field, tx);
        });
    }
    input
}

fn settings_theme_tab(s: &State, st: &SettingsState, r: &ResolvedTheme) -> El {
    let mut tab = col().key("settings-theme-tab").w_full().gap(10.0);
    tab = tab.child(
        text("Theme presets")
            .font(type_::SECTION)
            .color(r.text_secondary),
    );
    let mut presets = row().w_full().gap(6.0).flex_wrap();
    for preset in super::theme::PRESETS {
        let active = s.settings.theme.preset.as_deref() == Some(preset.id);
        let id = preset.id;
        presets = presets.child(
            btn(format!("preset-{}", id), preset.label, r, active)
                .checked(active)
                .on_press(move |s: &mut State, tx: &mut Tx| s.settings_apply_preset(id, tx)),
        );
    }
    tab = tab.child(presets);
    tab = tab.child(
        text("Appearance")
            .font(type_::SECTION)
            .color(r.text_secondary),
    );
    let current_mode = s.settings.theme.mode.as_deref().unwrap_or("system");
    let mut modes = row().w_full().gap(6.0);
    for (id, label) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
        let active = current_mode == id;
        modes = modes.child(
            btn(format!("mode-{}", id), label, r, active)
                .checked(active)
                .on_press(move |s: &mut State, tx: &mut Tx| s.settings_apply_mode(id, tx)),
        );
    }
    tab = tab.child(modes);
    tab = tab.child(
        text("Custom colours")
            .font(type_::SECTION)
            .color(r.text_secondary),
    );
    let mut colors = col().key("settings-colors").w_full().gap(6.0);
    for (i, field) in ColorField::ALL.iter().copied().enumerate() {
        colors = colors.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(field.label())
                        .font(type_::LABEL)
                        .color(r.text_primary)
                        .w(160.0),
                )
                .child(
                    el().key(format!("theme-swatch-{i}"))
                        .size(22.0, 22.0)
                        .radius(5.0)
                        .fill(super::theme::color(r.hex.field(field)))
                        .border(1.0, r.border),
                )
                .child(
                    style_input(
                        text_input(&st.theme_fields[i], type_::BODY)
                            .key(format!("theme-field-{i}"))
                            .label(field.label())
                            .grow(1.0)
                            .on_edit(move |s: &mut State| {
                                s.settings_field_mut(SettingsField::Theme(field))
                            })
                            .on_input_change(move |s: &mut State, tx: &mut Tx| {
                                s.settings_field_changed(SettingsField::Theme(field), tx)
                            }),
                        r,
                    )
                    .grow(1.0),
                ),
        );
    }
    tab = tab.child(colors);
    tab = tab.child(
        row().w_full().gap(8.0).child(
            btn("theme-reset", "Reset theme", r, false)
                .on_press(|s: &mut State, tx: &mut Tx| s.settings_reset_theme(tx)),
        ),
    );
    tab
}

fn settings_editor_tab(s: &State, st: &SettingsState, r: &ResolvedTheme) -> El {
    let mut tab = col().key("settings-editor-tab").w_full().gap(10.0);
    let e = &s.settings.editor;
    tab = tab.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Interface font family")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                settings_settings_input(
                    &st.editor_font_family,
                    "editor-font-family",
                    "Interface font family",
                    SettingsField::EditorFontFamily,
                    r,
                )
                .grow(1.0),
            ),
    );
    tab = tab.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Font size (8–48)")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                settings_settings_input(
                    &st.editor_font_size,
                    "editor-font-size",
                    "Font size",
                    SettingsField::EditorFontSize,
                    r,
                )
                .grow(1.0),
            ),
    );
    tab = tab.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Monospace font family")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                settings_settings_input(
                    &st.editor_mono_family,
                    "editor-mono-family",
                    "Monospace font family",
                    SettingsField::EditorMonoFamily,
                    r,
                )
                .grow(1.0),
            ),
    );
    tab = tab.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Auto-save delay (ms)")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                settings_settings_input(
                    &st.editor_auto_save_delay,
                    "editor-autosave-delay",
                    "Auto-save delay in milliseconds",
                    SettingsField::EditorAutoSaveDelay,
                    r,
                )
                .grow(1.0),
            ),
    );
    tab = tab.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Tab size (1–8)")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                settings_settings_input(
                    &st.editor_tab_size,
                    "editor-tab-size",
                    "Tab size",
                    SettingsField::EditorTabSize,
                    r,
                )
                .grow(1.0),
            ),
    );
    let mut toggles = row().w_full().gap(8.0).flex_wrap();
    for (key, label, value, which) in [
        ("toggle-line-wrap", "Line wrap", e.line_wrap, "line_wrap"),
        ("toggle-auto-save", "Auto-save", e.auto_save, "auto_save"),
        (
            "toggle-line-numbers",
            "Line numbers",
            e.show_line_numbers,
            "show_line_numbers",
        ),
    ] {
        toggles = toggles.child(
            btn(
                key,
                format!("{label}: {}", if value { "On" } else { "Off" }),
                r,
                value,
            )
            .role("switch")
            .checked(value)
            .on_press(move |s: &mut State, tx: &mut Tx| s.settings_toggle_editor_bool(which, tx)),
        );
    }
    tab = tab.child(toggles);
    tab
}

fn settings_git_tab(s: &State, st: &SettingsState, r: &ResolvedTheme) -> El {
    let mut tab = col().key("settings-git-tab").w_full().gap(10.0);
    let status = &st.git_status;
    let status_text = if status.is_repo {
        format!(
            "Repository on branch {} · {} changed file(s) · ahead {} · behind {}",
            if status.branch.is_empty() {
                "(detached)"
            } else {
                &status.branch
            },
            status.changed_files,
            status.ahead,
            status.behind
        )
    } else {
        "Not a git repository".to_string()
    };
    tab = tab.child(
        row()
            .key("git-status-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(status_text)
                    .key("git-status-text")
                    .font(type_::BODY)
                    .color(r.text_primary)
                    .grow(1.0),
            )
            .child(
                btn("git-init", "Initialize Repository", r, false)
                    .on_press(|s: &mut State| s.settings_git_init()),
            ),
    );

    tab = tab.child(
        row()
            .key("git-remote-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Remote URL")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                text_input(&st.git_remote, type_::BODY)
                    .key("git-remote")
                    .label("Remote URL")
                    .w_full()
                    .color(r.text_primary)
                    .fill(r.bg_primary)
                    .border(1.0, r.border)
                    .focus_border(r.accent)
                    .h(32.0)
                    .px(9.0)
                    .radius(6.0)
                    .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::GitRemote)),
            ),
    );
    tab = tab.child(
        row()
            .key("git-remote-actions")
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .child(
                btn("git-set-remote", "Save Settings", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.settings_save_git_fields(tx)),
            )
            .child(
                btn("git-apply-remote", "Set Remote", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.settings_set_remote(tx)),
            ),
    );
    tab = tab.child(
        row()
            .key("git-commit-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Commit message")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                text_input(&st.git_commit_message, type_::BODY)
                    .key("git-commit-message")
                    .label("Commit message")
                    .w_full()
                    .color(r.text_primary)
                    .fill(r.bg_primary)
                    .border(1.0, r.border)
                    .focus_border(r.accent)
                    .h(32.0)
                    .px(9.0)
                    .radius(6.0)
                    .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::GitCommitMessage)),
            ),
    );
    tab = tab.child(
        row()
            .key("git-commit-actions")
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .child(
                btn("git-commit-push", "Commit & Push", r, true)
                    .on_press(|s: &mut State, tx: &mut Tx| s.settings_git_commit_push(tx)),
            )
            .child(
                btn("git-pull-btn", "Pull", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.settings_git_pull(tx)),
            ),
    );
    tab = tab.child(
        row()
            .key("git-clone-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Clone into workspace")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                text_input(&st.git_clone_url, type_::BODY)
                    .key("git-clone-url")
                    .label("Clone URL")
                    .placeholder("https://…", r.text_muted)
                    .w_full()
                    .color(r.text_primary)
                    .fill(r.bg_primary)
                    .border(1.0, r.border)
                    .focus_border(r.accent)
                    .h(32.0)
                    .px(9.0)
                    .radius(6.0)
                    .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::GitCloneUrl)),
            )
            .child(
                btn("git-clone-btn", "Clone", r, false)
                    .on_press(|s: &mut State| s.settings_git_clone()),
            ),
    );

    // Auto-push controls.
    let git = &s.settings.git;
    tab = tab.child(
        row()
            .key("git-auto-push-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Auto-push")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                btn(
                    "git-auto-push",
                    if git.auto_push_enabled {
                        "Enabled"
                    } else {
                        "Disabled"
                    },
                    r,
                    git.auto_push_enabled,
                )
                .role("switch")
                .checked(git.auto_push_enabled)
                .on_press(|s: &mut State, tx: &mut Tx| s.settings_toggle_auto_push(tx)),
            ),
    );
    let mut intervals = row().key("git-intervals").w_full().gap(6.0).flex_wrap();
    for minutes in [5u32, 15, 30, 60] {
        let active = git.auto_push_interval_minutes == minutes;
        intervals = intervals.child(
            btn(
                format!("git-interval-{minutes}"),
                format!("{minutes} min"),
                r,
                active,
            )
            .checked(active)
            .on_press(move |s: &mut State, tx: &mut Tx| s.settings_set_interval(minutes, tx)),
        );
    }
    tab = tab.child(intervals);

    // SSH / GPG paths.
    tab = tab.child(
        row()
            .key("git-ssh-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("SSH key path")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                text_input(&st.git_ssh_key, type_::BODY)
                    .key("git-ssh-key")
                    .label("SSH key path")
                    .w_full()
                    .color(r.text_primary)
                    .fill(r.bg_primary)
                    .border(1.0, r.border)
                    .focus_border(r.accent)
                    .h(32.0)
                    .px(9.0)
                    .radius(6.0)
                    .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::GitSshKey)),
            ),
    );
    tab = tab.child(
        row()
            .key("git-gpg-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("GPG key path")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                text_input(&st.git_gpg_key, type_::BODY)
                    .key("git-gpg-key")
                    .label("GPG key path")
                    .w_full()
                    .color(r.text_primary)
                    .fill(r.bg_primary)
                    .border(1.0, r.border)
                    .focus_border(r.accent)
                    .h(32.0)
                    .px(9.0)
                    .radius(6.0)
                    .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::GitGpgKey)),
            ),
    );

    // Authentication.
    let token_auth = s.settings_git_auth_is_token();
    tab = tab.child(
        row()
            .key("git-auth-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Authentication")
                    .font(type_::LABEL)
                    .color(r.text_primary)
                    .w(170.0),
            )
            .child(
                btn("auth-ssh", "SSH", r, !token_auth)
                    .checked(!token_auth)
                    .role("radio")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.settings_set_auth_method(super::CredAuthKind::Ssh, tx)
                    }),
            )
            .child(
                btn("auth-token", "Token", r, token_auth)
                    .checked(token_auth)
                    .role("radio")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.settings_set_auth_method(super::CredAuthKind::Token, tx)
                    }),
            ),
    );
    let stored = format!(
        "Stored credentials: username {} · token {}",
        if st.has_stored_user { "saved" } else { "none" },
        if st.has_stored_token { "saved" } else { "none" }
    );
    tab = tab.child(
        text(stored)
            .key("git-credential-status")
            .font(type_::LABEL)
            .color(r.text_secondary),
    );
    if token_auth {
        tab = tab.child(
            row()
                .key("cred-user-row")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text("Username")
                        .font(type_::LABEL)
                        .color(r.text_primary)
                        .w(170.0),
                )
                .child(
                    text_input(&st.cred_user, type_::BODY)
                        .key("cred-user")
                        .label("Git username")
                        .w_full()
                        .color(r.text_primary)
                        .fill(r.bg_primary)
                        .border(1.0, r.border)
                        .focus_border(r.accent)
                        .h(32.0)
                        .px(9.0)
                        .radius(6.0)
                        .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::CredUser)),
                ),
        );
        tab = tab.child(
            row()
                .key("cred-token-row")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text("Token")
                        .font(type_::LABEL)
                        .color(r.text_primary)
                        .w(170.0),
                )
                .child(
                    text_input(&st.cred_token, type_::BODY)
                        .key("cred-token")
                        .label("Git access token")
                        .w_full()
                        .color(r.text_primary)
                        .fill(r.bg_primary)
                        .border(1.0, r.border)
                        .focus_border(r.accent)
                        .h(32.0)
                        .px(9.0)
                        .radius(6.0)
                        .on_edit(|s: &mut State| s.settings_field_mut(SettingsField::CredToken)),
                ),
        );
    }
    tab = tab.child(
        row()
            .key("cred-actions")
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .child(
                btn("cred-save", "Save Credentials", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.settings_save_credentials(tx)),
            )
            .child(
                danger_btn("cred-clear", "Clear Stored Credentials", r)
                    .on_press(|s: &mut State| s.settings_request_clear_credentials()),
            ),
    );
    if let Some((ok, message)) = &st.git_message {
        tab = tab.child(
            text(message.clone())
                .key("git-message")
                .role("status")
                .font(type_::LABEL)
                .color(if *ok { SUCCESS } else { DANGER })
                .wrap(),
        );
    }
    tab
}

fn settings_overlay(s: &State, st: &SettingsState, r: &ResolvedTheme) -> El {
    let mut dialog = modal_dialog("settings-dialog", "Settings", 680.0, r).h(580.0);
    let tab_btn = |key: &str, label: &str, tab: SettingsTab| {
        let active = st.tab == tab;
        btn(key, label, r, active)
            .checked(active)
            .role("tab")
            .on_press(move |s: &mut State| s.settings_set_tab(tab))
    };
    dialog = dialog.child(
        row()
            .w_full()
            .gap(6.0)
            .child(tab_btn("settings-tab-theme", "Theme", SettingsTab::Theme))
            .child(tab_btn(
                "settings-tab-editor",
                "Editor",
                SettingsTab::Editor,
            ))
            .child(tab_btn("settings-tab-git", "Git", SettingsTab::Git)),
    );
    let body = match st.tab {
        SettingsTab::Theme => settings_theme_tab(s, st, r),
        SettingsTab::Editor => settings_editor_tab(s, st, r),
        SettingsTab::Git => settings_git_tab(s, st, r),
    };
    dialog = dialog.child(
        col()
            .key("settings-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(body),
    );
    dialog.child(row().w_full().justify_end().child(
        btn("settings-close", "Close", r, false).on_press(|s: &mut State, tx: &mut Tx| {
            s.overlay = Overlay::None;
            tx.instant();
        }),
    ))
}

// ---------------------------------------------------------------------------------------------
// Generic dialogs
// ---------------------------------------------------------------------------------------------

fn text_dialog(
    key: &str,
    title: &str,
    submit_label: &str,
    action_key: &str,
    s: &State,
    r: &ResolvedTheme,
) -> El {
    let mut dialog = modal_dialog(key, title, 420.0, r);
    let mut input = style_input(
        text_input(&s.dialog_text, type_::BODY)
            .key("dialog-input")
            .label(title)
            .required(true)
            .autofocus()
            .w_full()
            .on_edit(|s: &mut State| &mut s.dialog_text)
            .on_submit(|s: &mut State, tx: &mut Tx| s.submit_dialog(tx)),
        r,
    );
    if s.dialog_error.is_some() {
        input = input.invalid(true).described_by("dialog-error");
    }
    dialog = dialog.child(input);
    if let Some(err) = &s.dialog_error {
        dialog = dialog.child(
            text(err.clone())
                .key("dialog-error")
                .role("alert")
                .font(type_::LABEL)
                .color(DANGER),
        );
    }
    dialog.child(
        row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                btn("dialog-cancel", "Cancel", r, false)
                    .on_press(|s: &mut State, tx: &mut Tx| s.cancel_overlay(tx)),
            )
            .child(
                btn(action_key, submit_label, r, true)
                    .default_button()
                    .on_press(|s: &mut State, tx: &mut Tx| s.submit_dialog(tx)),
            ),
    )
}

fn new_notebook_dialog(s: &State, r: &ResolvedTheme) -> El {
    let dialog = text_dialog(
        "new-notebook-dialog",
        "New Notebook",
        "Create",
        "dialog-submit",
        s,
        r,
    );
    let mut swatches = row().key("notebook-colors").gap(6.0).flex_wrap();
    for (i, color) in NOTEBOOK_COLORS.iter().enumerate() {
        let selected = s.dialog_notebook_color == *color;
        let value = color.to_string();
        swatches = swatches.child(
            el().key(format!("notebook-color-{i}"))
                .role("button")
                .label(format!("Notebook colour {color}"))
                .checked(selected)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(super::theme::color(color))
                .border(
                    if selected { 2.0 } else { 1.0 },
                    if selected { r.text_primary } else { r.border },
                )
                .on_press(move |s: &mut State| s.dialog_notebook_color = value.clone()),
        );
    }
    dialog.child(swatches)
}

fn confirm_delete_dialog(target: &DeleteTarget, r: &ResolvedTheme) -> El {
    let (title, message) = match target {
        DeleteTarget::Notebook { name } => (
            "Delete Notebook",
            format!("Delete notebook “{name}” and all of its sections and pages? This cannot be undone."),
        ),
        DeleteTarget::Section { section, .. } => (
            "Delete Section",
            format!("Delete section “{section}” and all of its pages? This cannot be undone."),
        ),
        DeleteTarget::Page { name, .. } => (
            "Delete Page",
            format!("Delete page “{name}”? This cannot be undone."),
        ),
    };
    modal_dialog("confirm-delete-dialog", title, 440.0, r)
        .child(text(message).font(type_::BODY).color(r.text_primary).wrap())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(
                    btn("confirm-delete-cancel", "Cancel", r, false)
                        .on_press(|s: &mut State, tx: &mut Tx| s.cancel_overlay(tx)),
                )
                .child(
                    danger_btn("confirm-delete", "Delete", r)
                        .default_button()
                        .on_press(|s: &mut State, tx: &mut Tx| s.submit_dialog(tx)),
                ),
        )
}

fn confirm_clear_credentials_dialog(r: &ResolvedTheme) -> El {
    modal_dialog("confirm-clear-dialog", "Clear Stored Credentials", 420.0, r)
        .child(
            text("Remove the encrypted username and token stored for this workspace?")
                .font(type_::BODY)
                .color(r.text_primary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(
                    btn("confirm-clear-cancel", "Cancel", r, false)
                        .on_press(|s: &mut State, tx: &mut Tx| s.cancel_overlay(tx)),
                )
                .child(
                    danger_btn("confirm-clear", "Clear Credentials", r)
                        .default_button()
                        .on_press(|s: &mut State, tx: &mut Tx| s.submit_dialog(tx)),
                ),
        )
}

fn about_dialog(r: &ResolvedTheme) -> El {
    modal_dialog("about-dialog", "About FOSSPad", 420.0, r)
        .child(
            text(format!("FOSSPad {}", fosspad_lib::VERSION))
                .font(type_::TITLE)
                .color(r.text_primary),
        )
        .child(
            text("A FOSS OneNote-style notebook app backed by plain Markdown files, with a native Rune UI.")
                .font(type_::BODY)
                .color(r.text_secondary)
                .wrap(),
        )
        .child(
            row().w_full().justify_end().child(
                btn("about-close", "Close", r, true)
                    .default_button()
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.overlay = Overlay::None;
                        tx.instant();
                    }),
            ),
        )
}

fn overlay_view(s: &State, r: &ResolvedTheme) -> Option<El> {
    let dialog = match &s.overlay {
        Overlay::None => return None,
        Overlay::NewNotebook => new_notebook_dialog(s, r),
        Overlay::NewSection => text_dialog(
            "new-section-dialog",
            "New Section",
            "Create",
            "dialog-submit",
            s,
            r,
        ),
        Overlay::NewPage => text_dialog(
            "new-page-dialog",
            "New Page",
            "Create",
            "dialog-submit",
            s,
            r,
        ),
        Overlay::RenamePage { .. } => text_dialog(
            "rename-page-dialog",
            "Rename Page",
            "Rename",
            "dialog-submit",
            s,
            r,
        ),
        Overlay::ConfirmDelete(target) => confirm_delete_dialog(target, r),
        Overlay::Settings(st) => settings_overlay(s, st, r),
        Overlay::Search(st) => search_overlay(st, r),
        Overlay::QuickSwitcher(st) => quick_overlay(s, st, r),
        Overlay::ConfirmClearCredentials(_) => confirm_clear_credentials_dialog(r),
        Overlay::About => about_dialog(r),
    };
    Some(modal_backdrop(dialog))
}

// ---------------------------------------------------------------------------------------------
// Entry view
// ---------------------------------------------------------------------------------------------

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let r = s.resolved_theme();
    let mut root = if s.workspace.is_some() {
        shell_view(s, &r)
    } else {
        welcome_view(s, &r)
    };
    if let Some(overlay) = overlay_view(s, &r) {
        root = root.child(overlay);
    }
    root
}
