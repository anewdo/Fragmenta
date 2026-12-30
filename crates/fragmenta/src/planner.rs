//! 日历和便笺共用待办写入规则，页面只保存选中日期与未提交的表单。

use std::collections::HashMap;

use fragmenta_core::{db::Db, model::Todo};
use jiff::{
    Span, Timestamp, ZonedDateTime,
    civil::{Date, Time},
};
use nsh_base::{
    CalendarEntry, CalendarItemKind, Date as Pick, TimeOfDay, button, calendar, dialog, time_field,
};
use nsh_core::prelude::*;

use crate::{
    State,
    ui::{action, field, heading, palette, primary},
};

pub(crate) fn save_todo(db: &Db, todo: &mut Todo) -> Result<(), String> {
    let content = todo.content.trim();
    if content.is_empty() {
        return Err("请填写待办内容".into());
    }
    if let Some((start, end)) = todo.interval
        && (end.hour(), end.minute()) <= (start.hour(), start.minute())
    {
        return Err("结束时间须晚于开始时间，跨天请拆成两条待办".into());
    }
    todo.content = content.to_owned();
    db.upsert_todo(todo).map_err(|e| e.to_string())
}

pub(crate) fn new_todo(date: Date) -> Todo {
    let now = Timestamp::now();
    Todo {
        id: 0,
        content: String::new(),
        date,
        interval: None,
        done: false,
        created_at: now,
        updated_at: now,
    }
}

/// 日历的首尾行还会显示相邻月份的日期，查询时两端各多取一周。
/// 标记值为 true 表示该日所有待办均已完成。
fn day_marks(db: &Db, month: Date) -> HashMap<Date, bool> {
    let from = month.checked_sub(Span::new().days(7)).unwrap_or(month);
    let to = month.checked_add(Span::new().days(37)).unwrap_or(month);
    let mut marks = HashMap::new();
    for todo in db.todos_between(from, to).unwrap_or_default() {
        *marks.entry(todo.date).or_insert(true) &= todo.done;
    }
    marks
}

#[derive(Default)]
struct Month {
    key: Option<(Date, u64)>,
    marks: HashMap<Date, bool>,
}

fn month_view(s: State, selected: Signal<Date>) -> impl IntoElement {
    let cache = stored(Month::default());
    calendar()
        .w_full()
        .first_day_of_week(1u32)
        .value(move || Pick::Single(selected.get().to_string().parse().ok()))
        .on_change(move |value: &Pick| {
            if let Some(date) = value.start().and_then(|d| d.to_string().parse().ok()) {
                selected.set(date);
            }
        })
        .previous_accessibility_label("上个月")
        .next_accessibility_label("下个月")
        .header_class("mb-2")
        .item_class(
            "h-9 items-center justify-center rounded-lg hover:bg-[#80808020] focus-visible:border",
        )
        .render_item(move |item: &CalendarEntry| {
            use CalendarItemKind::*;
            let label = match item.kind {
                Previous => "‹".to_owned(),
                Next => "›".to_owned(),
                MonthToggle | CalendarItemKind::Month => format!("{}月", item.value),
                YearToggle => format!("{}年", item.year),
                Weekday => {
                    ["日", "一", "二", "三", "四", "五", "六"][item.value as usize].to_owned()
                }
                _ => item.value.to_string(),
            };
            let today = item.today;
            let muted = item.outside || item.kind == Weekday;
            let date = item
                .date
                .as_ref()
                .and_then(|d| d.to_string().parse::<Date>().ok());
            let first = Date::new(item.year as i16, item.month as i8, 1).ok();
            let active = move || date == Some(selected.get());
            let mark = computed(move || {
                let (first, date) = (first?, date?);
                let key = (first, s.revision.get());
                cache.with(|month| {
                    if month.key != Some(key) {
                        month.marks = day_marks(&s.db.get(), first);
                        month.key = Some(key);
                    }
                    month.marks.get(&date).copied()
                })
            });
            view()
                .h(px(32.0))
                .min_w(px(32.0))
                .px_1()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .style_when(active, |v| v.bg(move || palette(s).accent))
                .child(
                    text(label)
                        .text_size(px(if matches!(item.kind, Previous | Next) {
                            22.
                        } else {
                            14.
                        }))
                        .when(today, |t| t.font_weight(FontWeight::BOLD))
                        .text_color(move || {
                            let p = palette(s);
                            if active() {
                                p.on_accent
                            } else if today {
                                p.accent
                            } else if muted {
                                p.muted
                            } else {
                                p.ink
                            }
                        }),
                )
                .child(when(
                    move || mark.get().is_some(),
                    move || {
                        view()
                            .absolute()
                            .bottom(px(2.))
                            .size(px(4.))
                            .rounded_full()
                            .bg(move || {
                                if active() {
                                    palette(s).on_accent
                                } else if mark.get() == Some(true) {
                                    palette(s).muted
                                } else {
                                    palette(s).accent
                                }
                            })
                    },
                ))
        })
}

fn clock(s: State, label: &'static str, value: Signal<TimeOfDay>) -> impl IntoElement {
    time_field()
        .accessibility_label(label)
        .value(move || Some(value.get()))
        .on_change(move |t: &TimeOfDay| value.set(*t))
        .segment_class("px-1 rounded focus:bg-[#80808050]")
        .w(px(84.))
        .h(px(36.))
        .flex_row()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(move || palette(s).line)
        .rounded(px(8.))
        .bg(move || palette(s).soft)
        .text_color(move || palette(s).ink)
}

/// 主窗口弹窗和小窗内联表单使用相同的时分控件与转换规则。
#[derive(Clone, Copy)]
pub(crate) struct Times {
    timed: Signal<bool>,
    start: Signal<TimeOfDay>,
    end: Signal<TimeOfDay>,
}

impl Times {
    pub fn new(interval: Option<(Time, Time)>) -> Self {
        let (from, to) = interval
            .map(|(a, b)| {
                (
                    a.strftime("%H:%M:%S").to_string(),
                    b.strftime("%H:%M:%S").to_string(),
                )
            })
            .unwrap_or_else(|| ("09:00:00".into(), "10:00:00".into()));
        Self {
            timed: signal(interval.is_some()),
            start: signal(TimeOfDay(from.parse().expect("有效的开始时间"))),
            end: signal(TimeOfDay(to.parse().expect("有效的结束时间"))),
        }
    }

    pub fn interval(self) -> Option<(Time, Time)> {
        self.timed.get_untracked().then(|| {
            let time = |t: TimeOfDay| t.0.to_string().parse::<Time>().expect("有效的时分");
            (
                time(self.start.get_untracked()),
                time(self.end.get_untracked()),
            )
        })
    }

    pub fn clear(self) {
        self.timed.set(false);
    }

    pub fn fields(self, s: State, compact: bool) -> impl IntoElement {
        let Self { timed, start, end } = self;
        view()
            .when(!compact, |v| v.flex_row().items_center())
            .gap_2()
            .child(
                button()
                    .self_start()
                    .justify_center()
                    .h(px(if compact { 22. } else { 36. }))
                    .on_press(move || timed.set(!timed.get_untracked()))
                    .child(
                        text(move || {
                            if timed.get() {
                                "☑ 指定时间"
                            } else {
                                "☐ 指定时间"
                            }
                        })
                        .text_size(px(13.))
                        .text_color(move || palette(s).ink),
                    ),
            )
            .child(when(timed, move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(clock(s, "开始时间", start))
                    .child(text("至").text_color(move || palette(s).muted))
                    .child(clock(s, "结束时间", end))
            }))
    }
}

fn form(s: State, editing: Signal<Option<Todo>>, original: Todo) -> impl IntoElement {
    let title = if original.id == 0 {
        "新建待办"
    } else {
        "编辑待办"
    };
    let content = signal(original.content.clone());
    let times = Times::new(original.interval);
    let error = signal(String::new());
    let cancel = move || editing.set(None);
    let date = original.date;
    let save = move || {
        let mut todo = original.clone();
        todo.content = content.get_untracked();
        todo.interval = times.interval();
        match save_todo(&s.db.get(), &mut todo) {
            Ok(()) => {
                s.changed();
                cancel();
            }
            Err(message) => error.set(message),
        }
    };
    dialog().label(title).on_cancel(cancel).child(
        view()
            .flex_1()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.28))
            .child(
                view()
                    .w(px(420.))
                    .p_5()
                    .gap_4()
                    .rounded(px(16.))
                    .bg(move || palette(s).panel)
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(title)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(18.))
                                    .text_color(move || palette(s).ink),
                            )
                            .child(text(date.to_string()).text_color(move || palette(s).muted)),
                    )
                    .child(view().flex_row().child(field(s, content, "待办内容")))
                    .child(times.fields(s, false))
                    .child(when(
                        move || !error.get().is_empty(),
                        move || text(move || error.get()).text_color(move || palette(s).danger),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(action(s, "取消", cancel))
                            .child(primary(s, "保存", save)),
                    ),
            ),
    )
}

pub(crate) fn row(
    s: State,
    editing: Option<Signal<Option<Todo>>>,
    item: ReadSignal<Todo>,
) -> impl IntoElement {
    let done = move || item.with(|t| t.done);
    let toggle = move || {
        let mut t = item.get_untracked();
        t.done = !t.done;
        match s.db.get().upsert_todo(&mut t) {
            Ok(()) => s.changed(),
            Err(e) => s.notify(e.to_string()),
        }
    };
    let delete = move || match s.db.get().delete_todo(item.get_untracked().id) {
        Ok(()) => s.changed(),
        Err(e) => s.notify(e.to_string()),
    };
    view()
        .flex_row()
        .gap_3()
        .py_3()
        .items_center()
        .border_b_1()
        .border_color(move || palette(s).line)
        .child(
            button()
                .on_press(toggle)
                .accessibility_label(move || {
                    Some(SharedString::from(if done() {
                        "标为未完成"
                    } else {
                        "标为已完成"
                    }))
                })
                .size(px(23.))
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(move || {
                    if done() {
                        palette(s).accent
                    } else {
                        palette(s).muted
                    }
                })
                .style_when(done, |v| v.bg(move || palette(s).accent))
                .child(
                    text(move || if done() { "✓" } else { "" })
                        .text_color(move || palette(s).on_accent),
                ),
        )
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(
                    text(move || item.with(|t| t.content.clone()))
                        .text_size(move || {
                            px(s.settings.with(|v| {
                                if editing.is_some() {
                                    v.editor_font_px
                                } else {
                                    v.tile_font_px
                                }
                            }))
                        })
                        .text_color(move || {
                            if done() {
                                palette(s).muted
                            } else {
                                palette(s).ink
                            }
                        })
                        .style_when(done, |t| t.line_through()),
                )
                .child(
                    text(move || {
                        item.with(|t| match t.interval {
                            Some((a, b)) => {
                                format!("{} – {}", a.strftime("%H:%M"), b.strftime("%H:%M"))
                            }
                            None => "全天".to_string(),
                        })
                    })
                    .text_size(px(12.))
                    .text_color(move || palette(s).muted)
                    .style_when(done, |t| t.line_through()),
                ),
        )
        .children(
            editing.map(|editing| {
                action(s, "编辑", move || editing.set(Some(item.get_untracked())))
            }),
        )
        .child(
            button()
                .on_press(delete)
                .py_2()
                .px_1()
                .child(text("删除").text_color(move || palette(s).danger)),
        )
}

pub fn page(s: State) -> impl IntoElement {
    let compact = signal(false);
    let selected = signal(ZonedDateTime::now().date());
    let editing = signal(None::<Todo>);
    let reset = signal(0u64);
    let list = computed(move || {
        s.revision.get();
        let day = selected.get();
        s.db.get()
            .todos_between(day, day)
            .map_err(|e| e.to_string())
    });
    let today = move || {
        selected.set(ZonedDateTime::now().date());
        // 已选中今天但日历翻到别的月份时，也要切回当月。
        reset.update(|v| *v += 1);
    };
    view()
        .flex_1()
        .on_layout(move |frame: &Bounds<Points>| compact.set(frame.size.width.0 < 740.))
        .p(move || px(if compact.get() { 14. } else { 28. }))
        .gap_5()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(heading(s, "待办"))
                .child(view().flex_1())
                .child(action(s, "今天", today))
                .child(primary(s, "新建待办", move || {
                    editing.set(Some(new_todo(selected.get_untracked())))
                })),
        )
        .child(
            view()
                .flex_row()
                .flex_1()
                .gap(move || px(if compact.get() { 10. } else { 20. }))
                .child(
                    scroll()
                        .w(move || px(if compact.get() { 258. } else { 310. }))
                        .flex_none()
                        .child(
                            view()
                                .p(move || px(if compact.get() { 12. } else { 16. }))
                                .gap_4()
                                .rounded(px(14.))
                                .border_1()
                                .border_color(move || palette(s).line)
                                .bg(move || palette(s).panel)
                                .child(each(
                                    move || vec![reset.get()],
                                    |k| *k,
                                    move |_, _| month_view(s, selected),
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .justify_center()
                                        .gap_4()
                                        .child(
                                            text("●  未完成")
                                                .text_size(px(12.))
                                                .text_color(move || palette(s).accent),
                                        )
                                        .child(
                                            text("●  全部完成")
                                                .text_size(px(12.))
                                                .text_color(move || palette(s).muted),
                                        ),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .rounded(px(14.))
                        .border_1()
                        .border_color(move || palette(s).line)
                        .bg(move || palette(s).panel)
                        .p(move || px(if compact.get() { 12. } else { 20. }))
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(move || {
                                        selected.get().strftime("%Y年%m月%d日").to_string()
                                    })
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || palette(s).ink),
                                )
                                .child(
                                    text(move || {
                                        list.with(|result| match result {
                                            Ok(rows) if !rows.is_empty() => format!(
                                                "已完成 {} / {}",
                                                rows.iter().filter(|t| t.done).count(),
                                                rows.len()
                                            ),
                                            _ => String::new(),
                                        })
                                    })
                                    .text_color(move || palette(s).muted),
                                ),
                        )
                        .child(when(
                            move || list.with(|r| r.as_ref().is_ok_and(Vec::is_empty)),
                            move || {
                                view().flex_1().items_center().justify_center().child(
                                    text("这一天没有待办").text_color(move || palette(s).muted),
                                )
                            },
                        ))
                        .child(when(
                            move || list.with(Result::is_err),
                            move || {
                                view()
                                    .gap_2()
                                    .child(
                                        text(move || list.get().err().unwrap_or_default())
                                            .text_color(move || palette(s).danger),
                                    )
                                    .child(action(s, "重试", move || s.changed()))
                            },
                        ))
                        .child(scroll().flex_1().child(each(
                            move || list.get().unwrap_or_default(),
                            |t| t.id,
                            move |item, _| row(s, Some(editing), item),
                        ))),
                ),
        )
        .child(dynamic(move || {
            editing.get().map(|todo| form(s, editing, todo))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn PlannerScreen() -> impl IntoElement {
        let dir = engine_context::<std::path::PathBuf>().unwrap();
        let db = Db::open(&dir.join("fragmenta.db")).unwrap();
        page(State::new(
            db,
            Default::default(),
            dir.join("settings.json"),
        ))
    }

    #[test]
    fn create_edit_complete_and_remove_from_selected_day() -> Result<(), String> {
        use nsh_core::platform::{Idiom, Os};
        let temp = tempfile::tempdir().unwrap();
        let mut config =
            nsh_engine::EngineConfig::new(nsh_testing::windowed_root::<PlannerScreen>());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        config.viewport = size(px(940.), px(620.));
        config.context = config.context.with(temp.path().to_path_buf());
        let mut app = nsh_testing::Headless::start(config).unwrap();
        app.wait_for("这一天没有待办")?;
        let today = ZonedDateTime::now().date();
        let day = if today.day() == 1 {
            today.tomorrow()
        } else {
            today.yesterday()
        }
        .unwrap();
        app.press(&format!("label:{day}"))?;
        app.press("新建待办")?;
        app.press("保存")?;
        app.wait_for("请填写待办内容")?;
        app.type_text("text:待办内容", "检查库存")?;
        app.press("☐ 指定时间")?;
        app.press("保存")?;
        app.wait_for("检查库存")?;
        let db = Db::open(&temp.path().join("fragmenta.db")).unwrap();
        let list = || db.todos_between(day, day).unwrap();
        assert_eq!(
            list()[0].interval,
            Some((
                Time::new(9, 0, 0, 0).unwrap(),
                Time::new(10, 0, 0, 0).unwrap()
            ))
        );
        app.press("今天")?;
        app.wait_for("这一天没有待办")?;
        app.press(&format!("label:{day}"))?;
        app.press("label:标为已完成")?;
        app.wait_for("已完成 1 / 1")?;
        app.press("编辑")?;
        app.press("☑ 指定时间")?;
        app.press("保存")?;
        app.wait_for("全天")?;
        let tasks = list();
        assert!(tasks[0].done);
        assert!(tasks[0].interval.is_none());
        app.press("删除")?;
        app.wait_for("这一天没有待办")?;
        assert!(list().is_empty());
        Ok(())
    }

    #[test]
    fn rejects_blank_and_backwards_without_writing() {
        let db = Db::open_in_memory().unwrap();
        let day = Date::new(2026, 12, 30).unwrap();
        let mut t = new_todo(day);
        t.content = "   ".into();
        assert!(save_todo(&db, &mut t).is_err());
        t.content = "  晨会  ".into();
        let start = Time::new(9, 0, 0, 0).unwrap();
        for end in [start, Time::new(8, 30, 0, 0).unwrap()] {
            t.interval = Some((start, end));
            assert!(save_todo(&db, &mut t).is_err());
        }
        assert!(db.todos_between(day, day).unwrap().is_empty());
        t.interval = Some((start, Time::new(10, 0, 0, 0).unwrap()));
        save_todo(&db, &mut t).unwrap();
        assert_eq!(db.todos_between(day, day).unwrap()[0].content, "晨会");
    }

    #[test]
    fn calendar_includes_neighboring_days_and_combines_completion() {
        let db = Db::open_in_memory().unwrap();
        let month = Date::new(2027, 1, 1).unwrap();
        let day = month.yesterday().unwrap();
        let mut t = new_todo(day);
        t.content = "复盘".into();
        t.done = true;
        save_todo(&db, &mut t).unwrap();
        let mut other = new_todo(day);
        other.content = "收尾".into();
        save_todo(&db, &mut other).unwrap();
        assert!(!day_marks(&db, month)[&day]);
        other.done = true;
        save_todo(&db, &mut other).unwrap();
        assert!(day_marks(&db, month)[&day]);
        db.delete_todo(other.id).unwrap();
        db.delete_todo(t.id).unwrap();
        assert!(!day_marks(&db, month).contains_key(&day));
    }
}
