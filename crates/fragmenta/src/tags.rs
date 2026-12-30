//! 标签管理与笔记筛选共用标签色。写入时沿用原有的 #RRGGBB 或 NULL 格式。

use fragmenta_core::{
    db::{Db, DbError},
    model::TaxonomyEntry,
};
use nsh_base::{button, dialog};
use nsh_core::prelude::*;

use crate::{
    State,
    ui::{action, caption, field, heading, palette, primary},
};

const COLORS: [(&str, &str); 6] = [
    ("红色", "#F44336"),
    ("橙色", "#FF9800"),
    ("绿色", "#4CAF50"),
    ("青色", "#009688"),
    ("蓝色", "#2196F3"),
    ("紫色", "#9C27B0"),
];

fn parse_rgb(raw: &str) -> Option<u32> {
    let digits = raw.strip_prefix('#').unwrap_or(raw);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn dot(s: State, color: impl Fn() -> Option<u32> + 'static, size: f32) -> impl IntoElement {
    view().size(px(size)).rounded_full().bg(move || {
        color()
            .map(|c| Hsla::from(rgb(c)))
            .unwrap_or_else(|| palette(s).muted)
    })
}

/// 选中状态由调用方绑定，颜色只用作标记，正文保持主题文字色。
pub fn chip(
    s: State,
    name: String,
    color: Option<String>,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = computed(selected);
    let color = color.as_deref().and_then(parse_rgb);
    button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(9.))
        .h(px(28.))
        .max_w(px(180.))
        .rounded_full()
        .border_1()
        .bg(move || {
            if active.get() {
                palette(s).soft
            } else {
                palette(s).panel
            }
        })
        .border_color(move || {
            if active.get() {
                palette(s).accent
            } else {
                palette(s).line
            }
        })
        .hover(|b| b.opacity(0.8))
        .child(dot(s, move || color, 8.))
        .child(
            text(name)
                .min_w(px(0.))
                .number_of_lines(1)
                .text_size(px(12.))
                .text_color(move || {
                    if active.get() {
                        palette(s).accent
                    } else {
                        palette(s).ink
                    }
                }),
        )
}

#[derive(Clone, PartialEq)]
enum Edit {
    New,
    Rename(TaxonomyEntry),
    Color(TaxonomyEntry),
    Delete(TaxonomyEntry),
}

impl Edit {
    fn write(&self, db: &Db, name: &str, color: &str) -> Result<(), String> {
        let name = name.trim();
        let color = color.trim();
        let value = if color.is_empty() {
            None
        } else {
            let n = parse_rgb(color).ok_or("请填写六位十六进制颜色值，例如 #2196F3")?;
            Some(format!("#{n:06X}"))
        };
        match self {
            Self::New => match db.ensure_tag(name, value.as_deref()) {
                Ok(true) => Ok(()),
                Ok(false) => Err(DbError::TagExists(name.to_owned())),
                Err(e) => Err(e),
            },
            Self::Rename(_) if name.is_empty() => Err(DbError::BlankName),
            Self::Rename(old) if old.name == name => Ok(()),
            Self::Rename(old) => db.rename_tag(&old.name, name),
            Self::Color(old) => db.set_tag_color(&old.name, value.as_deref()),
            Self::Delete(old) => db.delete_tag(&old.name),
        }
        .map_err(|e| e.to_string())
    }
}

fn colors(s: State, color: Signal<String>) -> impl IntoElement {
    view()
        .gap_3()
        .child(caption(s, "标签颜色"))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .children(COLORS.map(|(label, hex)| {
                    button()
                        .accessibility_label(label)
                        .size(px(34.))
                        .rounded_full()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(move || {
                            if color.with(|c| parse_rgb(c.trim())) == parse_rgb(hex) {
                                palette(s).ink
                            } else {
                                palette(s).panel
                            }
                        })
                        .on_press(move || color.set(hex.to_owned()))
                        .child(dot(s, move || parse_rgb(hex), 24.))
                }))
                .child(action(s, "无颜色", move || color.set(String::new()))),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .items_center()
                .child(dot(s, move || color.with(|v| parse_rgb(v.trim())), 16.))
                .child(field(s, color, "自定义颜色，如 #2196F3")),
        )
}

fn form(
    s: State,
    editing: Signal<Option<Edit>>,
    edit: Edit,
    query: Signal<String>,
) -> impl IntoElement {
    let (title, initial_name, initial_color) = match &edit {
        Edit::New => ("新建标签", query.get_untracked().trim().to_owned(), None),
        Edit::Rename(t) => ("重命名标签", t.name.clone(), None),
        Edit::Color(t) => ("更改颜色", t.name.clone(), t.color.clone()),
        Edit::Delete(t) => ("删除标签", t.name.clone(), None),
    };
    let name = signal(initial_name.clone());
    let color = signal(initial_color.unwrap_or_default());
    let error = signal(String::new());
    let cancel = move || editing.set(None);
    let deleting = matches!(edit, Edit::Delete(_));
    let body = match &edit {
        Edit::Delete(t) => {
            let details = if t.note_count > 0 {
                format!("将从 {} 篇笔记中移除此标签。笔记内容会保留。", t.note_count)
            } else {
                "没有笔记使用这个标签。".to_owned()
            };
            view()
                .gap_2()
                .child(
                    text(format!("确定删除「{initial_name}」吗？"))
                        .number_of_lines(3)
                        .text_size(px(15.))
                        .text_color(move || palette(s).ink),
                )
                .child(
                    text(details)
                        .text_size(px(13.))
                        .text_color(move || palette(s).muted),
                )
                .into_element()
        }
        Edit::Color(_) => view()
            .gap_3()
            .child(
                text(initial_name)
                    .number_of_lines(2)
                    .text_color(move || palette(s).ink),
            )
            .child(colors(s, color))
            .into_element(),
        Edit::New | Edit::Rename(_) => view()
            .gap_4()
            .child(
                view()
                    .test_id("tag-name")
                    .flex_row()
                    .child(field(s, name, "标签名称")),
            )
            .children(matches!(edit, Edit::New).then(|| colors(s, color)))
            .into_element(),
    };
    let save = move || {
        if matches!(edit, Edit::Rename(_) | Edit::Delete(_)) && !s.flush() {
            error.set("请先解决笔记保存错误，再修改标签".into());
            return;
        }
        match edit.write(&s.db.get(), &name.get_untracked(), &color.get_untracked()) {
            Ok(()) => {
                if matches!(edit, Edit::New | Edit::Rename(_)) {
                    query.set(String::new());
                }
                s.refresh_tags();
                cancel();
            }
            Err(e) => error.set(e),
        }
    };
    let confirm = if deleting {
        button()
            .on_press(save)
            .h(px(34.))
            .px_3()
            .rounded(px(7.))
            .justify_center()
            .bg(move || palette(s).danger)
            .child(
                text("确认删除")
                    .text_size(px(13.))
                    .text_color(move || palette(s).on_accent),
            )
            .into_element()
    } else {
        primary(s, "保存", save).into_element()
    };
    dialog().label(title).on_cancel(cancel).child(
        view()
            .flex_1()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.28))
            .child(
                view()
                    .w(px(422.))
                    .p_5()
                    .gap_4()
                    .rounded(px(16.))
                    .bg(move || palette(s).panel)
                    .child(
                        text(title)
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || palette(s).ink),
                    )
                    .child(body)
                    .child(when(
                        move || !error.with(String::is_empty),
                        move || {
                            text(move || error.get())
                                .text_size(px(13.))
                                .text_color(move || palette(s).danger)
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(action(s, "取消", cancel))
                            .child(confirm),
                    ),
            ),
    )
}

fn row(
    s: State,
    editing: Signal<Option<Edit>>,
    item: ReadSignal<TaxonomyEntry>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .py_3()
        .border_b_1()
        .border_color(move || palette(s).line)
        .child(dot(
            s,
            move || item.with(|t| t.color.as_deref().and_then(parse_rgb)),
            12.,
        ))
        .child(
            text(move || item.with(|t| t.name.clone()))
                .number_of_lines(1)
                .flex_1()
                .min_w(px(0.))
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(15.))
                .text_color(move || palette(s).ink),
        )
        .child(
            text(move || item.with(|t| format!("{} 篇笔记", t.note_count)))
                .text_size(px(13.))
                .text_color(move || palette(s).muted),
        )
        .child(action(s, "改色", move || {
            editing.set(Some(Edit::Color(item.get_untracked())))
        }))
        .child(action(s, "重命名", move || {
            editing.set(Some(Edit::Rename(item.get_untracked())))
        }))
        .child(
            button()
                .py_2()
                .px_1()
                .on_press(move || editing.set(Some(Edit::Delete(item.get_untracked()))))
                .child(
                    text("删除")
                        .text_size(px(13.))
                        .text_color(move || palette(s).danger),
                ),
        )
}

pub fn page(s: State) -> impl IntoElement {
    let query = signal(String::new());
    let editing = signal(None::<Edit>);
    let all = computed(move || {
        s.revision.get();
        s.db.get().tags_with_usage().map_err(|e| e.to_string())
    });
    let filtered = computed(move || {
        let mut tags = all.get().unwrap_or_default();
        let q = query.with(|v| v.trim().to_lowercase());
        if !q.is_empty() {
            tags.retain(|t| t.name.to_lowercase().contains(&q));
        }
        tags
    });
    view()
        .flex_1()
        .p(px(28.))
        .gap_5()
        .child(
            view()
                .flex_row()
                .gap_3()
                .items_center()
                .child(heading(s, "标签"))
                .child(
                    text(move || format!("{} 个", filtered.with(Vec::len)))
                        .text_size(px(13.))
                        .text_color(move || palette(s).muted),
                )
                .child(view().flex_1())
                .child(
                    view()
                        .flex_row()
                        .w(px(240.))
                        .child(field(s, query, "搜索标签")),
                )
                .child(primary(s, "新建标签", move || {
                    editing.set(Some(Edit::New))
                })),
        )
        .child(
            view()
                .flex_1()
                .rounded(px(14.))
                .bg(move || palette(s).panel)
                .px_5()
                .py_2()
                .child(when(
                    move || all.with(Result::is_err),
                    move || {
                        view()
                            .gap_2()
                            .py_4()
                            .child(
                                text(move || all.get().err().unwrap_or_default())
                                    .text_color(move || palette(s).danger),
                            )
                            .child(action(s, "重试", move || s.changed()))
                    },
                ))
                .child(when(
                    move || all.with(Result::is_ok) && filtered.with(Vec::is_empty),
                    move || {
                        view()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .child(
                                text(move || {
                                    if query.with(|q| q.trim().is_empty()) {
                                        "还没有标签"
                                    } else {
                                        "没有匹配的标签"
                                    }
                                })
                                .text_color(move || palette(s).muted),
                            )
                            .child(when(
                                move || !query.with(String::is_empty),
                                move || action(s, "清空搜索", move || query.set(String::new())),
                            ))
                    },
                ))
                .child(when(
                    move || !filtered.with(Vec::is_empty),
                    move || {
                        scroll().flex_1().child(each(
                            move || filtered.get(),
                            |tag| tag.id,
                            move |item, _| row(s, editing, item),
                        ))
                    },
                )),
        )
        .child(dynamic(move || {
            editing.get().map(|edit| form(s, editing, edit, query))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fragmenta_core::settings::Settings;
    use nsh_core::platform::{Idiom, Os};
    use nsh_engine::EngineConfig;
    use nsh_testing::{Headless, windowed_root};
    use std::path::PathBuf;

    #[component]
    fn TagManager() -> impl IntoElement {
        let dir = engine_context::<PathBuf>().unwrap();
        let settings = Settings {
            data_dir: dir.to_path_buf(),
            ..Default::default()
        };
        let db = Db::open(&dir.join("fragmenta.db")).unwrap();
        page(State::new(db, settings, dir.join("settings.json")))
    }

    #[test]
    fn manage_tags_through_the_window() -> Result<(), String> {
        let dir = tempfile::tempdir().unwrap();
        let mut config = EngineConfig::new(windowed_root::<TagManager>());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        config.viewport = size(px(950.), px(650.));
        config.context = config.context.with(dir.path().to_path_buf());
        let mut app = Headless::start(config).unwrap();
        app.wait_for("还没有标签")?;
        app.press("新建标签")?;
        app.type_text("id:tag-name", "出差")?;
        app.press("label:蓝色")?;
        app.press("保存")?;
        app.wait_for("0 篇笔记")?;
        let db = Db::open(&dir.path().join("fragmenta.db")).unwrap();
        assert_eq!(db.tag_colors().unwrap()["出差"].as_deref(), Some("#2196F3"));

        app.press("重命名")?;
        app.clear("id:tag-name")?;
        app.type_text("id:tag-name", "旅行")?;
        app.press("保存")?;
        app.wait_for("旅行")?;
        assert_eq!(db.tags().unwrap(), ["旅行"]);

        app.press("删除")?;
        app.press("取消")?;
        assert_eq!(db.tags().unwrap(), ["旅行"]);
        app.press("删除")?;
        app.press("确认删除")?;
        app.wait_for("还没有标签")?;
        assert!(db.tags().unwrap().is_empty());
        Ok(())
    }

    #[test]
    fn custom_colors_are_normalized_and_validated() {
        assert_eq!(parse_rgb("0a021c"), Some(0x0a021c));
        for bad in ["", "#abcdefg", "#12", "0x1234", "+12345", "#12345z"] {
            assert_eq!(parse_rgb(bad), None);
        }
    }

    #[test]
    fn rejects_bad_updates_and_keeps_references_on_rename() {
        let db = Db::open_in_memory().unwrap();
        assert!(Edit::New.write(&db, "项目", "#zzz").is_err());
        Edit::New.write(&db, " 项目 ", "aabbcc").unwrap();
        assert!(Edit::New.write(&db, "项目", "#AACCBB").is_err());
        let mut note = crate::store::blank();
        note.title = "记录".into();
        db.upsert_note(&mut note).unwrap();
        db.set_note_tags(note.id, &["项目".into()]).unwrap();
        let old = db.tags_with_usage().unwrap().pop().unwrap();
        assert_eq!(old.color.as_deref(), Some("#AABBCC"));
        let rename = Edit::Rename(old);
        assert!(rename.write(&db, " ", "").is_err());
        rename.write(&db, " 进度 ", "").unwrap();
        let entry = db.tags_with_usage().unwrap().pop().unwrap();
        assert_eq!(entry.name, "进度");
        assert_eq!(entry.note_count, 1);
        Edit::Color(entry.clone()).write(&db, "", "").unwrap();
        assert_eq!(db.tags_with_usage().unwrap()[0].color, None);
        Edit::Delete(entry).write(&db, "", "").unwrap();
        let notes = db.notes(&Default::default()).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].tags.is_empty());
    }
}
