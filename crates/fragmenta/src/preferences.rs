//! 设置的修改先持久化，再通过共享信号同步主窗口和便笺。
use std::path::{Path, PathBuf};

use fragmenta_core::{
    export::{ExportFailure, export_notes},
    media::Images,
    model::NoteFilter,
    settings::{self, Settings, ThemeMode},
};
use nsh_base::{SelectItem, SliderValue, button, select, shortcut_input, slider};
use nsh_core::{LineHeight, prelude::*};

use crate::{
    State, desktop,
    ui::{action, heading, palette, primary},
};

#[path = "autostart.rs"]
mod autostart;
#[path = "settings/migrate.rs"]
mod migrate;

pub fn page(s: State) -> impl IntoElement {
    let fonts = installed_fonts();
    scroll().flex_1().child(
        view()
            .p(px(28.0))
            .gap(px(12.0))
            .child(heading(s, "设置"))
            .child(appearance(s))
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.0))
                    .child(typography(s, false, &fonts))
                    .child(typography(s, true, &fonts)),
            )
            .child(system(s))
            .child(storage(s)),
    )
}

fn save(s: State, change: impl FnOnce(&mut Settings)) {
    let mut next = s.settings.get_untracked();
    change(&mut next);
    if let Err(err) = s.save_settings(next) {
        s.notify(format!("保存设置失败，{err}"));
    }
}

fn section(s: State, title: &'static str) -> View {
    view()
        .bg(move || palette(s).panel)
        .border_1()
        .border_color(move || palette(s).line)
        .rounded(px(12.0))
        .p(px(14.0))
        .gap(px(8.0))
        .child(
            text(title)
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || palette(s).ink),
        )
}

fn row() -> View {
    view().flex_row().items_center().gap(px(12.0))
}

fn label(s: State, value: &'static str) -> impl IntoElement {
    text(value)
        .text_size(px(14.0))
        .text_color(move || palette(s).ink)
}

fn appearance(s: State) -> impl IntoElement {
    let modes = [
        (ThemeMode::Light, "浅色"),
        (ThemeMode::Dark, "深色"),
        (ThemeMode::LiteraryGreen, "文艺绿"),
        (ThemeMode::Ceramic, "陶瓷"),
        (ThemeMode::Auto, "跟随系统"),
    ];
    section(s, "外观").child(row().flex_wrap().children(modes.into_iter().map(
        move |(mode, name)| {
            let active = move || s.settings.with(|v| v.theme == mode);
            button()
                .cursor_pointer()
                .selected(active)
                .rounded(px(8.0))
                .px(px(16.0))
                .py(px(9.0))
                .bg(move || {
                    if active() {
                        palette(s).accent
                    } else {
                        palette(s).soft
                    }
                })
                .hover(|style| style.opacity(0.82))
                .on_press(move || save(s, |v| v.theme = mode))
                .child(text(name).text_size(px(14.0)).text_color(move || {
                    if active() {
                        palette(s).on_accent
                    } else {
                        palette(s).ink
                    }
                }))
        },
    )))
}

fn typography(s: State, tile: bool, fonts: &[String]) -> View {
    let title = if tile {
        "便笺排版"
    } else {
        "编辑器排版"
    };
    let family = move || {
        s.settings.with(|v| {
            if tile {
                v.tile_font_family.clone()
            } else {
                v.editor_font_family.clone()
            }
        })
    };
    let size = signal(s.settings.with_untracked(|v| {
        if tile {
            v.tile_font_px
        } else {
            v.editor_font_px
        }
    }));
    let height = signal(s.settings.with_untracked(|v| {
        if tile {
            v.tile_line_height
        } else {
            v.editor_line_height
        }
    }));

    let mut items = vec![SelectItem::new("", "系统默认")];
    for name in fonts {
        items.push(SelectItem::new(name.clone(), name.clone()));
    }
    let font_picker = select()
        .items(items)
        .searchable(true)
        .accessibility_label(title)
        .search_placeholder("搜索已安装的字体")
        .value(move || family().unwrap_or_default())
        .trigger(
            row()
                .h(px(36.0))
                .px(px(12.0))
                .cursor_pointer()
                .rounded(px(7.0))
                .bg(move || palette(s).soft)
                .child(
                    text(move || family().unwrap_or_else(|| "系统默认".to_string()))
                        .text_size(px(14.0))
                        .text_color(move || palette(s).ink)
                        .flex_1()
                        .truncate(),
                )
                .child(text("⌄").text_color(move || palette(s).muted)),
        )
        .popup_style(move |style| {
            style
                .bg(move || palette(s).panel)
                .border_1()
                .border_color(move || palette(s).line)
                .rounded(px(8.0))
                .p(px(6.0))
                .max_h(px(300.0))
        })
        .search_style(move |style| {
            style
                .h(px(34.0))
                .px(px(8.0))
                .text_color(move || palette(s).ink)
                .bg(move || palette(s).soft)
        })
        .item_class("focus:bg-[#7395b52b]")
        .item_style(move |style| {
            style
                .p(px(8.0))
                .text_size(px(14.0))
                .text_color(move || palette(s).ink)
                .selected(move |v| v.bg(move || palette(s).soft))
        })
        .empty(text("没有匹配的字体").text_color(move || palette(s).muted))
        .on_change(move |value: &Option<SharedString>| {
            save(s, |v| {
                let name = settings::normalize_font_family(value.as_ref().map(ToString::to_string));
                if let Some(name) = &name
                    && !v
                        .custom_font_families
                        .iter()
                        .any(|f| f.eq_ignore_ascii_case(name))
                {
                    v.custom_font_families.push(name.clone());
                }
                if tile {
                    v.tile_font_family = name
                } else {
                    v.editor_font_family = name
                }
            });
        });

    section(s, title)
        .flex_1()
        .min_w(px(285.0))
        .child(font_picker)
        .child(scale(s, tile, false, size))
        .child(scale(s, tile, true, height))
        .child(
            text(if tile { "便笺  Memo" } else { "笔记  Note" })
                .font_family(move || family().unwrap_or_default())
                .text_size(move || px(size.get()))
                .line_height(move || LineHeight::Multiple(height.get()))
                .text_color(move || palette(s).ink),
        )
}

fn scale(s: State, tile: bool, spacing: bool, value: Signal<f32>) -> impl IntoElement {
    let (name, min, max, step) = if spacing {
        (
            "行距",
            settings::LINE_HEIGHT_MIN,
            settings::LINE_HEIGHT_MAX,
            0.05,
        )
    } else {
        (
            "字号",
            settings::FONT_SIZE_MIN_PX,
            settings::FONT_SIZE_MAX_PX,
            1.0,
        )
    };
    row()
        .child(label(s, name))
        .child(
            slider()
                .flex_1()
                .accessibility_label(name)
                .min(f64::from(min))
                .max(f64::from(max))
                .step(step)
                .value(move || SliderValue::Single(f64::from(value.get())))
                .track_style(|v| v.h(px(24.0)).justify_center())
                .indicator_style(move |v| v.h(px(4.0)).rounded_full().bg(move || palette(s).line))
                .range_style(move |v| v.rounded_full().bg(move || palette(s).accent))
                .thumb_style(move |v| {
                    v.size(px(14.0))
                        .rounded_full()
                        .bg(move || palette(s).accent)
                })
                .on_change(move |v: &SliderValue| value.set(v.end() as f32))
                .on_change_end(move |v: &SliderValue| {
                    let mut next = s.settings.get_untracked();
                    let dest = match (tile, spacing) {
                        (true, true) => &mut next.tile_line_height,
                        (true, false) => &mut next.tile_font_px,
                        (false, true) => &mut next.editor_line_height,
                        (false, false) => &mut next.editor_font_px,
                    };
                    let old = *dest;
                    let raw = v.end() as f32;
                    *dest = if spacing {
                        settings::clamp_line_height(raw)
                    } else {
                        settings::clamp_font_px(raw)
                    };
                    value.set(*dest);
                    if let Err(err) = s.save_settings(next) {
                        value.set(old);
                        s.notify(format!("保存设置失败，{err}"));
                    }
                }),
        )
        .child(
            text(move || {
                if spacing {
                    format!("{:.2} 倍", value.get())
                } else {
                    format!("{:.0} px", value.get())
                }
            })
            .w(px(54.0))
            .text_size(px(13.0))
            .tabular_nums()
            .text_color(move || palette(s).muted),
        )
}

fn toggle(
    s: State,
    title: &'static str,
    checked: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    row().justify_between().child(label(s, title)).child(
        nsh_base::switch()
            .checked(checked)
            .accessibility_label(title)
            .cursor_pointer()
            .track_style(move |v| {
                v.w(px(42.0))
                    .h(px(24.0))
                    .p(px(3.0))
                    .rounded_full()
                    .bg(move || {
                        if checked() {
                            palette(s).accent
                        } else {
                            palette(s).muted
                        }
                    })
            })
            .thumb_style(move |v| {
                v.size(px(18.0))
                    .rounded_full()
                    .bg(move || palette(s).panel)
                    .translate_x(move || px(if checked() { 18.0 } else { 0.0 }))
            })
            .on_change(move |&v: &bool| change(v)),
    )
}

fn system(s: State) -> impl IntoElement {
    let key = signal(s.settings.with_untracked(|v| v.tile_hotkey.clone()));
    let recording = signal(false);
    section(s, "系统")
        .child(toggle(
            s,
            "关闭主窗口时退出应用",
            move || s.settings.with(|v| v.close_to_quit),
            move |value| save(s, |v| v.close_to_quit = value),
        ))
        .child(toggle(
            s,
            "开机时在后台启动",
            move || s.settings.with(|v| v.autostart),
            move |value| update_autostart(s, value),
        ))
        .child(
            row()
                .flex_wrap()
                .child(label(s, "新建便笺快捷键"))
                .child(view().flex_1())
                .child(
                    shortcut_input()
                        .accessibility_label("录制新建便笺快捷键")
                        .placeholder("按下组合键")
                        .value(move || Some(SharedString::from(key.get())))
                        .on_change(move |v: &SharedString| key.set(v.to_string()))
                        .on_focus(move || recording.set(true))
                        .on_blur(move || recording.set(false))
                        .cursor_pointer()
                        .items_center()
                        .justify_center()
                        .h(px(34.0))
                        .min_w(px(160.0))
                        .px(px(14.0))
                        .rounded(px(7.0))
                        .bg(move || palette(s).soft)
                        .text_color(move || palette(s).ink)
                        .border_1()
                        .border_color(move || {
                            if recording.get() {
                                palette(s).accent
                            } else {
                                palette(s).soft
                            }
                        }),
                )
                .child(action(s, "应用快捷键", move || {
                    let binding = key.get();
                    if binding.is_empty() {
                        s.notify("请先录制组合键");
                        return;
                    }
                    spawn(async move {
                        if let Err(error) = update_hotkey(s, binding).await {
                            s.notify(error);
                        } else {
                            s.notify("快捷键已更新");
                        }
                        key.set(s.settings.with(|v| v.tile_hotkey.clone()));
                    });
                })),
        )
        .child(
            text(move || {
                if recording.get() {
                    "请按下组合键，按 Esc 结束录制".to_owned()
                } else {
                    format!(
                        "当前快捷键为 {}，点击上方按键框可重新录制",
                        s.settings.with(|v| v.tile_hotkey.to_uppercase())
                    )
                }
            })
            .text_size(px(13.0))
            .text_color(move || palette(s).muted),
        )
}

fn update_autostart(s: State, value: bool) {
    let apply = |v| {
        if v {
            autostart::enable()
        } else {
            autostart::disable()
        }
    };
    let mut next = s.settings.get_untracked();
    if let Err(err) = apply(value) {
        s.notify(err.to_string());
        return;
    }
    let previous = next.autostart;
    next.autostart = value;
    if let Err(err) = s.save_settings(next) {
        match apply(previous) {
            Ok(()) => s.notify(format!("保存设置失败，{err}")),
            Err(rollback) => s.notify(format!(
                "保存设置失败，{err}。恢复开机启动项失败，{rollback}"
            )),
        }
    }
}

async fn update_hotkey(s: State, binding: String) -> Result<(), String> {
    desktop::rebind(&binding).await?;
    // 注册等待期间可能修改了其他设置，必须在系统应答后读取最新配置。
    let mut next = s.settings.get_untracked();
    let old = std::mem::replace(&mut next.tile_hotkey, binding);
    if let Err(error) = s.save_settings(next) {
        desktop::rebind(&old)
            .await
            .map_err(|rollback| format!("保存设置失败，{error}。恢复快捷键失败，{rollback}"))?;
        return Err(format!("保存设置失败，{error}"));
    }
    Ok(())
}

fn storage(s: State) -> impl IntoElement {
    section(s, "数据与导出")
        .child(
            text(move || s.settings.with(|v| v.data_dir.display().to_string()))
                .text_size(px(14.0))
                .text_color(move || palette(s).ink),
        )
        .child(
            text("迁移请选择空文件夹。原目录会保留一份副本，之后的修改仅写入新目录。")
                .text_size(px(13.0))
                .text_color(move || palette(s).muted),
        )
        .child(
            row()
                .flex_wrap()
                .child(action(s, "打开当前目录", move || {
                    spawn(async move {
                        if let Err(err) = open_path(s.settings.get().data_dir).await {
                            s.notify(format!("打开目录失败，{err}"));
                        }
                    });
                }))
                .child(action(s, "更改存储路径", move || {
                    spawn(async move {
                        match file_dialog()
                            .title("选择空文件夹存放数据")
                            .button_label("迁移到这里")
                            .open_folder()
                            .await
                        {
                            Ok(Some(dir)) => relocate(s, dir),
                            Ok(None) => {}
                            Err(err) => s.notify(err),
                        }
                    });
                }))
                .child(action(s, "恢复默认位置", move || {
                    relocate(s, Settings::default().data_dir)
                }))
                .child(primary(s, "导出全部笔记为 Markdown", move || {
                    spawn(export(s));
                })),
        )
}

fn relocate(s: State, target: PathBuf) {
    let mut next = s.settings.get_untracked();
    if target == next.data_dir {
        s.notify("已经在使用这个目录");
        return;
    }
    if !s.flush() {
        s.notify("还有未能保存的内容，已取消迁移");
        return;
    }
    let old = std::mem::replace(&mut next.data_dir, target.clone());
    match migrate::switch_directory(&s.db.get(), &old, &target, || s.save_settings(next)) {
        Ok(()) => {
            s.changed();
            s.notify("已切换数据目录，旧数据已保留");
        }
        Err(err) => s.notify(err.to_string()),
    }
}

// 在空文件夹内直接导出。非空目录下创建独立目录，绝不覆盖上一次的导出。
fn export_directory(parent: &Path) -> std::io::Result<PathBuf> {
    if std::fs::read_dir(parent)?.next().is_none() {
        return Ok(parent.to_owned());
    }
    let folder = parent.join(format!(
        "Fragmenta-{}",
        jiff::Timestamp::now().as_millisecond()
    ));
    std::fs::create_dir(&folder)?;
    Ok(folder)
}

async fn export(s: State) {
    let dir = match file_dialog()
        .title("选择 Markdown 导出位置")
        .button_label("导出到这里")
        .open_folder()
        .await
    {
        Ok(Some(dir)) => dir,
        Ok(None) => return,
        Err(err) => return s.notify(err),
    };
    if !s.flush() {
        return s.notify("还有未能保存的内容，已取消导出");
    }
    let notes = match s.db.get().notes(&NoteFilter::default()) {
        Ok(notes) if notes.is_empty() => return s.notify("暂无可导出的笔记"),
        Ok(notes) => notes,
        Err(err) => return s.notify(err.to_string()),
    };
    let images = Images::new(s.settings.get().data_dir.join("imgs"));
    let result = blocking(move || {
        let folder = export_directory(&dir)?;
        let report = export_notes(&notes, &folder, &images)?;
        Ok::<_, fragmenta_core::export::ExportError>((folder, report))
    })
    .await;
    match result {
        Ok(Ok((folder, report))) => {
            let mut message = format!(
                "已导出 {} 篇笔记、{} 张图片到 {}",
                report.notes,
                report.assets,
                folder.display()
            );
            if let Some(failure) = report.failures.first() {
                let detail = match failure {
                    ExportFailure::Note { title, error, .. } => format!("《{title}》 {error}"),
                    ExportFailure::Asset { reference, error } => format!("{reference} {error}"),
                };
                message.push_str(&format!(
                    "。{} 项失败，其中一项为 {detail}",
                    report.failures.len()
                ));
            }
            s.notify(message);
        }
        Ok(Err(error)) => s.notify(format!("导出失败，{error}")),
        Err(error) => s.notify(format!("导出中断，{error}")),
    }
}

#[cfg(windows)]
fn installed_fonts() -> Vec<String> {
    use std::{collections::BTreeSet, ptr};
    use windows_sys::Win32::Graphics::Gdi::{
        DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW,
    };

    unsafe extern "system" fn collect(
        font: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        data: isize,
    ) -> i32 {
        // EnumFontFamiliesExW 在当前线程同步调用，LOGFONTW 与调用者的集合都在有效期内。
        let face = unsafe { &(*font).lfFaceName };
        let end = face.iter().position(|&c| c == 0).unwrap_or(face.len());
        let name = String::from_utf16_lossy(&face[..end]);
        if !name.is_empty() && !name.starts_with('@') {
            let names = unsafe { &mut *(data as *mut BTreeSet<String>) };
            names.insert(name);
        }
        1
    }

    let mut names = BTreeSet::<String>::new();
    let request = LOGFONTW {
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    // 同一个线程获取并释放屏幕 DC，names 在枚举返回前不会移动。
    unsafe {
        let dc = GetDC(ptr::null_mut());
        if !dc.is_null() {
            EnumFontFamiliesExW(
                dc,
                &request,
                Some(collect),
                ptr::from_mut(&mut names) as isize,
                0,
            );
            ReleaseDC(ptr::null_mut(), dc);
        }
    }
    names.into_iter().collect()
}

#[cfg(not(windows))]
fn installed_fonts() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, PartialEq, Props)]
    struct SettingsProps {
        file: String,
    }

    #[component]
    fn SettingsScreen(props: SettingsProps) -> impl IntoElement {
        let file = PathBuf::from(props.file);
        let s = State::new(
            fragmenta_core::db::Db::open_in_memory().unwrap(),
            Settings::load(&file).unwrap(),
            file,
        );
        page(s)
    }

    #[test]
    fn controls_save_only_the_changed_preferences() {
        use nsh_core::{
            Size,
            platform::{Idiom, Os},
        };
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings.json");
        let mut expected = Settings {
            data_dir: root.path().join("旧数据"),
            editor_font_px: 21.0,
            ..Settings::default()
        };
        expected.save(&path).unwrap();
        let file = path.display().to_string();
        let mut cfg =
            nsh_engine::EngineConfig::new(nsh_testing::windowed_root_with::<SettingsScreen>(
                move || SettingsProps { file: file.clone() },
            ));
        cfg.viewport = Size::new(px(980.0), px(1000.0));
        cfg.environment.os = Os::Windows;
        cfg.environment.idiom = Idiom::Desktop;
        let mut app = nsh_testing::Headless::start(cfg).unwrap();
        app.first_render().unwrap();
        app.press("text:文艺绿").unwrap();
        app.press("label:关闭主窗口时退出应用").unwrap();
        expected.theme = ThemeMode::LiteraryGreen;
        expected.close_to_quit = true;
        assert_eq!(Settings::load(&path).unwrap(), expected);
    }

    #[test]
    fn existing_export_is_never_overwritten() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(export_directory(tmp.path()).unwrap(), tmp.path());
        let note = tmp.path().join("笔记.md");
        std::fs::write(&note, "原文").unwrap();
        let dir = export_directory(tmp.path()).unwrap();
        assert_eq!(dir.parent(), Some(tmp.path()));
        assert_eq!(std::fs::read_to_string(note).unwrap(), "原文");
    }
}
