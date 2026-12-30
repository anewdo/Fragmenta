//! 快捷便笺。窗口和输入状态由 NSH 分别持有，共享应用的数据库与编辑器登记表。

use std::time::Duration;

use jiff::ZonedDateTime;
use nsh_base::{button, input};
use nsh_core::{
    desktop::{
        Display, DisplayId, ResizeEdge, WindowAttributes, WindowFrameStyle, WindowKind,
        WindowLevel, WindowPosition,
    },
    element::desktop::{WindowRef, current_window, displays, open_window, window as tile_window},
    prelude::*,
};

use crate::{
    State, desktop, notebook, planner,
    store::{Editor, blank},
    ui::{notice, palette, primary},
};

const MIN_WIDTH: f32 = 240.;
const MIN_HEIGHT: f32 = 280.;

#[derive(Default, Clone)]
struct Tiles(Vec<WindowRef>);

/// Windows 返回物理像素。按当前显示器在 NSH 中的原点、缩放比例换成逻辑坐标。
#[cfg(windows)]
fn cursor(screens: &[Display]) -> Option<(DisplayId, Point<Points>)> {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{
            DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
            MONITORINFOEXW, MonitorFromPoint,
        },
        UI::WindowsAndMessaging::{EDD_GET_DEVICE_INTERFACE_NAME, GetCursorPos},
    };
    let mut pos = POINT::default();
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let mut device = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: 输出缓冲区均为栈上初始化的结构体，大小与 Win32 所需的扩展结构一致。
    let name: &[u16] = unsafe {
        if GetCursorPos(&mut pos) == 0 {
            return None;
        }
        let monitor = MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast()) == 0 {
            return None;
        }
        if EnumDisplayDevicesW(
            info.szDevice.as_ptr(),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        ) != 0
            && device.DeviceID[0] != 0
        {
            &device.DeviceID
        } else {
            &info.szDevice
        }
    };
    let name = String::from_utf16_lossy(name.split(|c| *c == 0).next()?);
    let screen = screens
        .iter()
        .find(|d| d.id == DisplayId::from_name(name.as_bytes()))?;
    let native = info.monitorInfo.rcMonitor;
    let at = point(
        screen.bounds.origin.x + px((pos.x - native.left) as f32 / screen.scale_factor),
        screen.bounds.origin.y + px((pos.y - native.top) as f32 / screen.scale_factor),
    );
    Some((screen.id, at))
}

#[cfg(not(windows))]
fn cursor(_: &[Display]) -> Option<(DisplayId, Point<Points>)> {
    None
}

fn fit(at: Point<Points>, tile: Size<Points>, area: Bounds<Points>) -> Point<Points> {
    let start = area.origin;
    let x = at.x.0.clamp(
        start.x.0,
        (start.x.0 + area.size.width.0 - tile.width.0).max(start.x.0),
    );
    let y = at.y.0.clamp(
        start.y.0,
        (start.y.0 + area.size.height.0 - tile.height.0).max(start.y.0),
    );
    point(px(x), px(y))
}

fn placement(tile: Size<Points>) -> Option<(DisplayId, Point<Points>)> {
    let screens = displays();
    let last =
        global::<Tiles>().with_untracked(|tiles| tiles.0.iter().rev().find_map(WindowRef::state));
    let (id, at) = if let Some(state) = last {
        let p = state.bounds.origin;
        (state.display?, point(p.x + px(26.), p.y + px(26.)))
    } else {
        let (id, p) = cursor(&screens)?;
        (
            id,
            point(p.x - px(tile.width.0 * 0.5), p.y - px(tile.height.0 * 0.5)),
        )
    };
    let screen = screens.iter().find(|d| d.id == id)?;
    Some((id, fit(at, tile, screen.visible_bounds)))
}

pub fn open(s: State) {
    let tile = s.settings.with_untracked(|v| {
        size(
            px(v.layout.tile_width.max(MIN_WIDTH)),
            px(v.layout.tile_height.max(MIN_HEIGHT)),
        )
    });
    let mut attrs = WindowAttributes::default();
    attrs.frame = Some(WindowFrameStyle::None);
    attrs.min_size = Some(Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))));
    attrs.close_on_press = Some(false);
    attrs.activate = Some(true);
    attrs.level = Some(WindowLevel::Floating);
    let mut window = tile_window()
        .kind(WindowKind::Panel)
        .title("Fragmenta · 快捷便笺")
        .default_size(tile)
        .attributes(attrs)
        .content(move || content(s));
    if let Some((display, at)) = placement(tile) {
        window = window
            .display(display)
            .default_position(WindowPosition::At(at));
    }
    // 不指定 id，每次按热键都由 NSH 分配一个新窗口。
    if open_window(window).is_none() {
        s.notify("无法打开快捷便笺");
    }
}

fn track(s: State, window: &WindowRef) {
    let tiles = global::<Tiles>();
    tiles.update(|tiles| tiles.0.push(window.clone()));
    let id = window.id().to_owned();
    cleanup(move || {
        if let Some(mut live) = tiles.try_get() {
            live.0.retain(|t| t.id() != id);
            tiles.try_set(live);
        }
    });
    // NSH 在拖动停顿后报告边界。忽略仅改变位置的事件。
    let last = stored(
        s.settings
            .with_untracked(|v| (v.layout.tile_width, v.layout.tile_height)),
    );
    window.on_bounds_change(move |bounds| {
        let (w, h) = (bounds.size.width.0, bounds.size.height.0);
        if w < MIN_WIDTH || h < MIN_HEIGHT || last.get() == (w, h) {
            return;
        }
        let mut settings = s.settings.get_untracked();
        settings.layout.tile_width = w;
        settings.layout.tile_height = h;
        match s.save_settings(settings) {
            Ok(()) => {
                last.replace((w, h));
            }
            Err(e) => s.notify(e),
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Editor,
    Notes,
    Today,
}

fn tool(
    s: State,
    label: &'static str,
    hint: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .accessibility_label(hint)
        .on_press(press)
        .px_1()
        .h(px(26.))
        .rounded(px(6.))
        .items_center()
        .justify_center()
        .style_when(active, |v| v.bg(move || palette(s).accent))
        .hover(|v| v.opacity(0.72))
        .child(text(label).text_size(px(12.)).text_color(move || {
            if active() {
                palette(s).on_accent
            } else {
                palette(s).ink
            }
        }))
}

fn content(s: State) -> impl IntoElement {
    let window = current_window();
    track(s, &window);
    let ed = Editor::new(s, blank());
    let mode = signal(Mode::Editor);
    let todo = TodoInput::new();
    let pinned = signal(true);
    let pin_target = window.clone();
    let pin = move || {
        let next = !pinned.get_untracked();
        let mut attrs = WindowAttributes::default();
        attrs.level = Some(if next {
            WindowLevel::Floating
        } else {
            WindowLevel::Normal
        });
        pin_target.set(attrs);
        pinned.set(next);
    };
    let close_target = window.clone();
    let close = move || {
        if ed.flush(s) {
            close_target.close();
        } else {
            mode.set(Mode::Editor);
        }
    };
    let native_close = close.clone();
    window.on_close_press(move |_| native_close());
    let toggle = move |next| {
        if ed.flush(s) {
            mode.set(if mode.get_untracked() == next {
                Mode::Editor
            } else {
                next
            });
        }
    };
    let bar = view()
        .flex_row()
        .items_center()
        .px_1()
        .h(px(36.))
        .gap(px(2.))
        .bg(move || palette(s).soft)
        .child(tool(
            s,
            "＋",
            "新建笔记",
            || false,
            move || {
                if ed.switch(s, blank()) {
                    mode.set(Mode::Editor);
                }
            },
        ))
        .child(tool(
            s,
            "笔记",
            "笔记列表",
            move || mode.get() == Mode::Notes,
            move || toggle(Mode::Notes),
        ))
        .child(tool(
            s,
            "待办",
            "今日待办",
            move || mode.get() == Mode::Today,
            move || toggle(Mode::Today),
        ))
        .child(
            view()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .window_drag(true)
                .child(
                    text(move || {
                        if ed.failed.get() {
                            "保存失败"
                        } else if ed.dirty.get() {
                            "待保存"
                        } else if ed.note.with(|n| n.id != 0) {
                            "已保存"
                        } else {
                            "便笺"
                        }
                    })
                    .text_size(px(11.))
                    .text_color(move || {
                        if ed.failed.get() {
                            palette(s).danger
                        } else {
                            palette(s).muted
                        }
                    }),
                ),
        )
        .child(tool(s, "主窗", "打开主窗口", || false, desktop::show_main))
        .child(tool(s, "置顶", "切换置顶", move || pinned.get(), pin))
        .child(tool(s, "×", "关闭便笺", || false, close));
    view()
        .flex_1()
        .border_1()
        .border_color(move || palette(s).line)
        .bg(move || palette(s).panel)
        .child(bar)
        .child(when(
            move || mode.get() == Mode::Editor,
            move || notebook::editor(s, ed, true),
        ))
        .child(when(
            move || mode.get() == Mode::Notes,
            move || notebook::note_list(s, ed, true, move || mode.set(Mode::Editor)),
        ))
        .child(when(
            move || mode.get() == Mode::Today,
            move || today(s, todo),
        ))
        .child(notice(s))
        .children(resize_edges())
}

/// 无边框窗口由 NSH 将边缘命中传给系统，含四个角的斜向调整。
fn resize_edges() -> [View; 8] {
    use ResizeEdge::*;
    let edge = |side| view().absolute().window_resize(side);
    [
        edge(Top).left_0().right_0().top_0().h(px(4.)),
        edge(Bottom).left_0().right_0().bottom_0().h(px(4.)),
        edge(Left).top_0().bottom_0().left_0().w(px(4.)),
        edge(Right).top_0().bottom_0().right_0().w(px(4.)),
        edge(TopLeft).top_0().left_0().size(px(9.)),
        edge(TopRight).top_0().right_0().size(px(9.)),
        edge(BottomLeft).bottom_0().left_0().size(px(9.)),
        edge(BottomRight).bottom_0().right_0().size(px(9.)),
    ]
}

#[derive(Clone, Copy)]
struct TodoInput {
    content: Signal<String>,
    expanded: Signal<bool>,
    times: planner::Times,
}

impl TodoInput {
    fn new() -> Self {
        Self {
            content: signal(String::new()),
            expanded: signal(true),
            times: planner::Times::new(None),
        }
    }
}

fn today(s: State, form: TodoInput) -> impl IntoElement {
    let day = signal(ZonedDateTime::now().date());
    let timer = set_interval(Duration::from_secs(30), move || {
        day.set(ZonedDateTime::now().date())
    });
    cleanup(move || timer.cancel());
    let rows = computed(move || {
        s.revision.get();
        let date = day.get();
        s.db.get()
            .todos_between(date, date)
            .map_err(|e| e.to_string())
    });
    let add = move || {
        let mut todo = planner::new_todo(ZonedDateTime::now().date());
        day.set(todo.date);
        todo.content = form.content.get_untracked();
        todo.interval = form.times.interval();
        match planner::save_todo(&s.db.get(), &mut todo) {
            Ok(()) => {
                form.content.set(String::new());
                form.times.clear();
                s.changed();
            }
            Err(e) => s.notify(e),
        }
    };
    let input_area = move || {
        view()
            .gap_1()
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .child(
                        input()
                            .placeholder("待办内容")
                            .auto_focus(true)
                            .value(move || form.content.get())
                            .on_change(move |v: &str| form.content.set(v.to_owned()))
                            .on_submit(move |_: &str| add())
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(34.))
                            .px_2()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(move || palette(s).line)
                            .text_color(move || palette(s).ink)
                            .placeholder_color(move || palette(s).muted)
                            .caret_color(move || palette(s).accent),
                    )
                    .child(primary(s, "添加", add)),
            )
            .child(form.times.fields(s, true))
    };
    scroll().flex_1().child(
        view()
            .p_3()
            .gap_2()
            .child(
                button()
                    .self_start()
                    .on_press(move || form.expanded.set(!form.expanded.get_untracked()))
                    .child(
                        text(move || {
                            if form.expanded.get() {
                                "⌄ 新增待办"
                            } else {
                                "› 新增待办"
                            }
                        })
                        .text_size(px(13.))
                        .text_color(move || palette(s).ink),
                    ),
            )
            .child(when(form.expanded, input_area))
            .child(when(
                move || rows.with(|r| r.as_ref().is_ok_and(Vec::is_empty)),
                move || {
                    text("今天还没有待办")
                        .text_size(px(13.))
                        .text_color(move || palette(s).muted)
                },
            ))
            .child(when(
                move || rows.with(Result::is_err),
                move || {
                    button()
                        .on_press(move || s.changed())
                        .child(text("加载失败，点击重试").text_color(move || palette(s).danger))
                },
            ))
            .child(each(
                move || rows.get().unwrap_or_default(),
                |t| t.id,
                move |item, _| planner::row(s, None, item),
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn TileLauncher() -> impl IntoElement {
        let dir = engine_context::<std::path::PathBuf>().unwrap();
        let db = fragmenta_core::db::Db::open(&dir.join("fragmenta.db")).unwrap();
        let state = State::new(db, Default::default(), dir.join("settings.json"));
        tile_window()
            .id("main")
            .content(move || primary(state, "添加便笺", move || open(state)))
    }

    #[test]
    fn native_close_saves_just_the_dynamic_window() -> Result<(), String> {
        use nsh_core::{
            element::Root,
            platform::{Idiom, Os},
        };
        let temp = tempfile::tempdir().unwrap();
        let mut config = nsh_engine::EngineConfig::new(Root::of::<TileLauncher>());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        config.context = config.context.with(temp.path().to_path_buf());
        let mut app = nsh_testing::Headless::start(config).unwrap();
        app.wait_for("添加便笺")?;
        app.press("添加便笺")?;
        app.wait_for("笔记标题")?;
        let id = app
            .window_ids()?
            .into_iter()
            .find(|id| id != "main")
            .unwrap();
        app.type_text("text:笔记标题", "下班前")?;
        app.press_window_close(&id)?;
        assert!(app.settle());
        assert_eq!(app.window_ids()?, ["main"]);
        let db = fragmenta_core::db::Db::open(&temp.path().join("fragmenta.db")).unwrap();
        assert_eq!(db.notes(&Default::default()).unwrap()[0].title, "下班前");
        Ok(())
    }

    #[component]
    fn TileScreen() -> impl IntoElement {
        let db = fragmenta_core::db::Db::open_in_memory().unwrap();
        content(State::new(db, Default::default(), Default::default()))
    }

    #[test]
    fn switching_views_saves_the_note_and_keeps_the_todo_draft() -> Result<(), String> {
        use nsh_core::platform::{Idiom, Os};
        let mut config = nsh_engine::EngineConfig::new(nsh_testing::windowed_root::<TileScreen>());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        config.viewport = size(px(300.), px(360.));
        let mut app = nsh_testing::Headless::start(config).unwrap();
        app.wait_for("笔记标题")?;
        app.type_text("text:笔记标题", "试车记录")?;
        app.press("label:今日待办")?;
        app.type_text("text:待办内容", "确认时间")?;
        app.press("label:笔记列表")?;
        app.wait_for("试车记录")?;
        app.press("label:今日待办")?;
        app.press("添加")?;
        app.wait_for("确认时间")?;
        app.press("label:标为已完成")?;
        app.wait_for("label:标为未完成")?;
        app.press("删除")?;
        app.wait_for("今天还没有待办")?;
        Ok(())
    }
    #[test]
    fn fits_negative_origin_and_small_display() {
        let area = Bounds::new(point(px(-1000.), px(35.)), size(px(1000.), px(680.)));
        let tile = size(px(300.), px(360.));
        assert_eq!(
            fit(point(px(-20.), px(620.)), tile, area),
            point(px(-300.), px(355.))
        );
        assert_eq!(
            fit(point(px(-20.), px(620.)), size(px(1100.), px(700.)), area),
            area.origin
        );
    }
}
