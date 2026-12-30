//! Notes, with the same source editor and list in quick-note windows.
use fragmenta_core::{
    media::Images,
    model::{Note, NoteFilter, NoteSort, TaxonomyEntry},
};
use nsh_base::{
    TextViewImageContext, alert_dialog, button, h_resizable, input, resizable_panel, text_view,
};
use nsh_core::prelude::*;

use crate::{
    State,
    store::{Editor, blank},
    tags::chip,
    ui::{action, caption, field, palette, primary},
};

pub fn page(s: State, active: impl Fn() -> bool + 'static) -> impl IntoElement {
    let first =
        s.db.get()
            .notes(&NoteFilter::default())
            .map_err(|e| s.notify(e.to_string()))
            .ok()
            .and_then(|v| v.into_iter().next())
            .unwrap_or_else(blank);
    let ed = Editor::new(s, first);
    on_key("ctrl+n", move |_| {
        if active() {
            ed.switch(s, blank());
        }
    });
    h_resizable()
        .flex_1()
        .handle_class("w-px group-hover:bg-blue-400 group-active:bg-blue-500")
        .child(
            resizable_panel()
                .size(move || Some(px(s.settings.with(|c| c.layout.notes_list_width))))
                .min_size(px(246.))
                .max_size(px(490.))
                .on_resize(move |width: &Points| s.layout(|v| v.notes_list_width = width.0))
                .border_r_1()
                .border_r_color(move || palette(s).line)
                .child(note_list(s, ed, false, || {})),
        )
        .child(
            resizable_panel()
                .min_size(px(410.))
                .child(editor(s, ed, false)),
        )
}

fn entries(s: State) -> Vec<TaxonomyEntry> {
    s.revision.get();
    s.db.get().tags_with_usage().unwrap_or_default()
}

fn filter_bar(s: State, selected: Signal<Vec<i64>>) -> impl IntoElement {
    scroll()
        .max_h(px(144.))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(dynamic(move || {
                    let all = entries(s);
                    if all.is_empty() {
                        return vec![caption(s, "可以在标签页创建标签").into_element()];
                    }
                    all.into_iter()
                        .map(|t| {
                            let id = t.id;
                            chip(
                                s,
                                t.name,
                                t.color,
                                move || selected.with(|v| v.contains(&id)),
                                move || {
                                    selected.update(|v| {
                                        if v.contains(&id) {
                                            v.retain(|i| *i != id)
                                        } else {
                                            v.push(id)
                                        }
                                    })
                                },
                            )
                            .into_element()
                        })
                        .collect::<Vec<_>>()
                })),
        )
}

pub fn note_list(
    s: State,
    ed: Editor,
    compact: bool,
    on_open: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let query = signal(String::new());
    let sort = signal(NoteSort::UpdatedAt);
    let selected = signal(Vec::<i64>::new());
    let filters = signal(false);
    let all_tags = computed(move || entries(s));
    effect(move || {
        let all = all_tags.get();
        selected.update(|ids| ids.retain(|id| all.iter().any(|t| t.id == *id)));
    });
    let notes = computed(move || {
        let ids = selected.get();
        let tags = all_tags
            .get()
            .into_iter()
            .filter(|e| ids.contains(&e.id))
            .map(|e| e.name)
            .collect();
        s.db.get()
            .notes(&NoteFilter {
                query: query.get(),
                tags,
                sort: sort.get(),
            })
            .map_err(|e| e.to_string())
    });
    let rows = move || notes.with(|res| res.as_ref().map(Vec::len).unwrap_or(0));
    let new = move || {
        if ed.switch(s, blank()) {
            query.set(String::new());
            selected.set(vec![]);
            on_open();
        }
    };
    let controls = view()
        .gap_2()
        .p_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(field(s, query, "搜索标题或正文"))
                .child(
                    button()
                        .px_2()
                        .h(px(34.))
                        .rounded(px(6.))
                        .justify_center()
                        .bg(move || {
                            if filters.get() {
                                palette(s).soft
                            } else {
                                palette(s).bg
                            }
                        })
                        .on_press(move || filters.update(|b| *b = !*b))
                        .child(
                            text(move || {
                                selected.with(|v| {
                                    if v.is_empty() {
                                        "筛选".to_string()
                                    } else {
                                        format!("筛选 {}", v.len())
                                    }
                                })
                            })
                            .text_size(px(13.))
                            .text_color(move || palette(s).accent),
                        ),
                ),
        )
        .child(when(filters, move || filter_bar(s, selected)))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    button()
                        .on_press(move || {
                            sort.update(|k| {
                                *k = match k {
                                    NoteSort::UpdatedAt => NoteSort::CreatedAt,
                                    NoteSort::CreatedAt => NoteSort::Title,
                                    NoteSort::Title => NoteSort::UpdatedAt,
                                }
                            })
                        })
                        .py_2()
                        .child(
                            text(move || match sort.get() {
                                NoteSort::UpdatedAt => "↓ 最近修改",
                                NoteSort::CreatedAt => "↓ 最近创建",
                                NoteSort::Title => "↑ 标题名称",
                            })
                            .text_size(px(13.))
                            .text_color(move || palette(s).muted),
                        ),
                )
                .child(primary(s, "＋ 新建笔记", new)),
        );
    view()
        .flex_1()
        .min_w(px(0.))
        .child(controls)
        .child(when(
            move || rows() == 0,
            move || {
                view().px_4().py_3().child(
                    text(move || {
                        notes.with(|r| match r {
                            Err(e) => format!("读取失败，{e}"),
                            Ok(_) if !query.get().is_empty() || !selected.get().is_empty() => {
                                "没有符合条件的笔记".into()
                            }
                            _ => "还没有笔记，写下第一条想法吧。".into(),
                        })
                    })
                    .text_size(px(13.))
                    .text_color(move || palette(s).muted),
                )
            },
        ))
        .child(
            list(rows, move |at: Position| {
                let current =
                    computed(move || notes.with(|res| res.as_ref().ok()?.get(at.index()).cloned()));
                let active = move || {
                    current.with(|opt| opt.as_ref().is_some_and(|v| v.id == ed.note.with(|n| n.id)))
                };
                button()
                    .mx_2()
                    .mb_1()
                    .rounded(px(8.))
                    .p_3()
                    .gap_1()
                    .items_start()
                    .hover(|v| v.bg(move || palette(s).bg))
                    .style_when(active, |v| v.bg(move || palette(s).soft))
                    .on_press(move || {
                        if let Some(n) = current.get_untracked()
                            && ed.switch(s, n)
                        {
                            on_open();
                        }
                    })
                    .child(
                        text(move || current.with(|n| n.as_ref().map(title).unwrap_or_default()))
                            .number_of_lines(1)
                            .text_size(px(if compact { 14. } else { 16. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || {
                                if active() {
                                    palette(s).accent
                                } else {
                                    palette(s).ink
                                }
                            }),
                    )
                    .child(
                        text(move || {
                            current.with(|n| n.as_ref().map(Note::summary).unwrap_or_default())
                        })
                        .number_of_lines(if compact { 1 } else { 2 })
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(move || palette(s).muted),
                    )
                    .child(
                        text(move || {
                            current.with(|n| n.as_ref().map(metadata).unwrap_or_default())
                        })
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(move || palette(s).muted),
                    )
            })
            .keys(move || {
                notes.with(|r| {
                    r.iter()
                        .flatten()
                        .map(|n| n.id.to_string())
                        .collect::<Vec<_>>()
                })
            })
            .estimated_item_size(px(if compact { 76. } else { 106. }))
            .flex_1(),
        )
}

fn title(n: &Note) -> String {
    if n.title.trim().is_empty() {
        "未命名笔记".to_string()
    } else {
        n.title.clone()
    }
}

fn metadata(n: &Note) -> String {
    let date = n
        .updated_at
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%m-%d %H:%M");
    if n.tags.is_empty() {
        date.to_string()
    } else {
        format!("{date}    #{}", n.tags.join("  #"))
    }
}

fn tag_picker(s: State, ed: Editor) -> impl IntoElement {
    let name = signal(String::new());
    view()
        .gap_2()
        .px_4()
        .pb_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(field(s, name, "输入标签名"))
                .child(action(s, "添加标签", move || {
                    let raw = name.get();
                    let new = raw.trim();
                    if !new.is_empty() {
                        let mut tags = ed.note.with(|n| n.tags.clone());
                        tags.push(new.to_owned());
                        ed.set_tags(s, tags);
                        if ed.note.with(|n| n.tags.iter().any(|t| t == new)) {
                            name.set(String::new());
                        }
                    }
                })),
        )
        .child(
            scroll()
                .max_h(px(108.))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(dynamic(move || {
                            entries(s)
                                .into_iter()
                                .map(|tag| {
                                    let name = tag.name;
                                    let key = name.clone();
                                    let active = move || ed.note.with(|n| n.tags.contains(&key));
                                    let value = name.clone();
                                    chip(s, name, tag.color, active.clone(), move || {
                                        let mut tags = ed.note.with(|n| n.tags.clone());
                                        if active() {
                                            tags.retain(|v| v != &value)
                                        } else {
                                            tags.push(value.clone())
                                        }
                                        ed.set_tags(s, tags);
                                    })
                                })
                                .collect::<Vec<_>>()
                        })),
                ),
        )
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Source,
    Preview,
    Split,
}

fn toolbar(
    s: State,
    ed: Editor,
    mode: Signal<Mode>,
    tags: Signal<bool>,
    selection: Stored<Option<Selection>>,
) -> impl IntoElement {
    use Mode::*;
    let tab = move |target, label: &'static str| {
        button()
            .px_2()
            .py_2()
            .rounded(px(6.))
            .style_when(
                move || mode.get() == target,
                |v| v.bg(move || palette(s).soft),
            )
            .on_press(move || mode.set(target))
            .child(text(label).text_size(px(13.)).text_color(move || {
                if mode.get() == target {
                    palette(s).accent
                } else {
                    palette(s).muted
                }
            }))
    };
    view()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap_1()
        .px_3()
        .py_2()
        .child(tab(Source, "源码"))
        .child(tab(Preview, "预览"))
        .child(tab(Split, "分屏"))
        .child(view().flex_1())
        .child(action(s, "图片", move || {
            // A fresh draft can acquire its database ID while the picker is open.
            if !ed.flush(s) {
                return;
            }
            let id = ed.id();
            spawn(async move {
                for file in pick_images(Default::default()).await {
                    if ed.id() != id {
                        s.notify("已切换笔记，请重新插入图片");
                        return;
                    }
                    insert_image(s, ed, selection, &file.mime, file.data.bytes());
                }
            });
        }))
        .child(action(s, "标签", move || tags.update(|v| *v = !*v)))
        .child(when(
            move || ed.note.with(|n| n.id != 0),
            move || {
                action(s, "删除", move || {
                    let n = ed.note.get();
                    spawn(async move {
                        let confirm = alert_dialog()
                            .title("删除笔记？")
                            .description(format!("将永久删除《{}》。", title(&n)))
                            .cancel("cancel", "取消")
                            .destructive("delete", "删除")
                            .show()
                            .await;
                        if let Ok(reply) = confirm
                            && reply.action.as_deref() == Some("delete")
                        {
                            s.delete_note(n.id);
                        }
                    });
                })
            },
        ))
}

fn byte_offset(value: &str, utf16: u32) -> usize {
    let mut units = 0;
    for (i, ch) in value.char_indices() {
        units += ch.len_utf16() as u32;
        if units > utf16 {
            return i;
        }
    }
    value.len()
}

fn insert_image(
    s: State,
    ed: Editor,
    selection: Stored<Option<Selection>>,
    mime: &str,
    bytes: &[u8],
) {
    let ext = match mime {
        "image/png" => "png",
        "image/gif" => "gif",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => {
            s.notify("不支持此图片类型");
            return;
        }
    };
    let images = Images::new(s.settings.with(|cfg| cfg.data_dir.join("imgs")));
    match images.import(bytes, ext) {
        Ok(path) => ed.edit(s, |n| {
            let mark = format!("![图片]({path})");
            if let Some(sel) = selection.replace(None) {
                let start = byte_offset(&n.content, sel.start.min(sel.end));
                let end = byte_offset(&n.content, sel.end.max(sel.start));
                n.content.replace_range(start..end, &mark);
            } else {
                n.content.push_str(&mark);
            }
        }),
        Err(e) => s.notify(e.to_string()),
    }
}

fn md_image(s: State, node: &nsh_base::text_view::Image) -> AnyElement {
    let images = Images::new(s.settings.with(|cfg| cfg.data_dir.join("imgs")));
    if let Some(path) = images.resolve(&node.src)
        && path.is_file()
        && let Ok(dimensions) = imagesize::size(&path)
        && dimensions.width > 0
        && dimensions.height > 0
    {
        // The native image loader needs a box before the first decode.
        return image(path.to_string_lossy().into_owned())
            .self_start()
            .w_full()
            .max_w(px(dimensions.width as f32))
            .aspect_ratio(dimensions.width as f32 / dimensions.height as f32)
            .object_fit(ResizeMode::Contain)
            .into_element();
    }
    text(format!("![{}]({})", node.alt, node.src))
        .text_color(move || palette(s).muted)
        .into_element()
}

pub fn editor(s: State, ed: Editor, compact: bool) -> impl IntoElement {
    let mode = signal(Mode::Source);
    let tags = signal(false);
    let selection = stored(None);
    let active_note = computed(move || ed.note.with(|n| n.id));
    effect(move || {
        active_note.get();
        selection.replace(None);
    });
    let px_size = move || {
        s.settings.with(|c| {
            if compact {
                c.tile_font_px
            } else {
                c.editor_font_px
            }
        })
    };
    let line = move || {
        px_size()
            * s.settings.with(|c| {
                if compact {
                    c.tile_line_height
                } else {
                    c.editor_line_height
                }
            })
    };
    let family = move || {
        SharedString::from(
            s.settings
                .with(|c| {
                    if compact {
                        c.tile_font_family.clone()
                    } else {
                        c.editor_font_family.clone()
                    }
                })
                .unwrap_or_default(),
        )
    };
    let title_box = input()
        .test_id("note-title")
        .placeholder("笔记标题")
        .font_family(family)
        .value(move || ed.note.with(|n| n.title.clone()))
        .on_change(move |v: &str| ed.edit(s, |n| n.title = v.into()))
        .auto_focus(compact)
        .text_size(move || px(if compact { px_size() } else { px_size() + 5. }))
        .font_weight(FontWeight::BOLD)
        .px_4()
        .h(px(if compact { 42. } else { 54. }))
        .caret_color(move || palette(s).accent)
        .text_color(move || palette(s).ink)
        .placeholder_color(move || palette(s).muted);
    let source = input()
        .test_id("note-body")
        .multiline(true)
        .placeholder("写下想法，支持 Markdown…")
        .value(move || ed.note.with(|n| n.content.clone()))
        .on_change(move |v: &str| ed.edit(s, |n| n.content = v.into()))
        .on_selection_change(move |v: &Selection| {
            selection.replace(Some(*v));
        })
        .on_paste(move |p: &PasteEvent| {
            for f in &p.files {
                if f.mime.starts_with("image/") {
                    insert_image(s, ed, selection, &f.mime, &f.data);
                }
            }
        })
        .font_family(family)
        .text_size(move || px(px_size()))
        .line_height(move || px(line()))
        .flex_1()
        .min_w(px(0.))
        .px_4()
        .py_3()
        .text_color(move || palette(s).ink)
        .caret_color(move || palette(s).accent)
        .placeholder_color(move || palette(s).muted);
    let preview = when(
        move || mode.get() != Mode::Source,
        move || {
            scroll()
                .flex_1()
                .min_w(px(0.))
                .border_l_1()
                .border_l_color(move || palette(s).line)
                .child(
                    view().px_4().py_3().child(
                        text_view()
                            .markdown(move || {
                                Some(SharedString::from(ed.note.with(|n| n.content.clone())))
                            })
                            .render_image(
                                move |InContext(node, _): &InContext<
                                    nsh_base::text_view::Image,
                                    TextViewImageContext,
                                >| md_image(s, node),
                            )
                            .selectable(true)
                            .gap_3()
                            .font_family(family)
                            .text_size(move || px(px_size()))
                            .line_height(move || px(line()))
                            .text_color(move || palette(s).ink),
                    ),
                )
        },
    );
    view()
        .flex_1()
        .min_w(px(0.))
        .bg(move || palette(s).panel)
        .child((!compact).then(|| toolbar(s, ed, mode, tags, selection)))
        .child(title_box)
        .child(when(tags, move || tag_picker(s, ed)))
        .child(
            h_resizable()
                .handle_class("w-px group-hover:bg-blue-400 group-active:bg-blue-500")
                .flex_1()
                .min_h(px(0.))
                .border_t_1()
                .border_t_color(move || palette(s).line)
                .child(
                    resizable_panel()
                        .visible(move || mode.get() != Mode::Preview)
                        .min_size(px(180.))
                        .size(move || {
                            (mode.get() == Mode::Split)
                                .then(|| px(s.settings.with(|c| c.layout.editor_source_width)))
                        })
                        .on_resize(move |width: &Points| {
                            s.layout(|v| v.editor_source_width = width.0)
                        })
                        .child(source),
                )
                .child(
                    resizable_panel()
                        .min_size(px(180.))
                        .visible(move || mode.get() != Mode::Source)
                        .child(preview),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .px_4()
                .py_2()
                .child(
                    text(move || {
                        ed.note
                            .with(|n| format!("{} 字", n.content.chars().count()))
                    })
                    .text_size(px(12.))
                    .text_color(move || palette(s).muted),
                )
                .child(
                    button()
                        .on_press(move || {
                            ed.flush(s);
                        })
                        .child(
                            text(move || {
                                if ed.failed.get() {
                                    "保存失败，重试"
                                } else if ed.dirty.get() {
                                    "正在保存…"
                                } else if ed.note.with(|n| n.id != 0) {
                                    "已保存"
                                } else {
                                    "新笔记"
                                }
                            })
                            .text_size(px(12.))
                            .text_color(move || {
                                if ed.failed.get() {
                                    palette(s).danger
                                } else {
                                    palette(s).muted
                                }
                            }),
                        ),
                )
                .child(
                    text(move || ed.note.with(|n| n.tags.join("   ")))
                        .number_of_lines(1)
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(move || palette(s).accent),
                ),
        )
}
