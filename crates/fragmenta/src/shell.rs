use crate::{
    State, notebook, planner, preferences, tags,
    ui::{caption, heading, notice, palette},
};
use nsh_base::button;
use nsh_core::{element::ImageSrc, prelude::*};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Notes,
    Todos,
    Tags,
    Settings,
    About,
}

fn logo(size: f32) -> impl IntoElement {
    let icon = image::load_from_memory(include_bytes!("../../../assets/readme/app.png"))
        .expect("embedded app.png")
        .into_rgba8();
    image(ImageSrc::rgba(icon.width(), icon.height(), icon.into_raw()))
        .w(px(size))
        .h(px(size))
}

fn link(
    s: State,
    page: Signal<Page>,
    collapsed: Signal<bool>,
    item: Page,
    glyph: &'static str,
    label: &'static str,
) -> impl IntoElement {
    let active = move || page.get() == item;
    button()
        .flex_row()
        .items_center()
        .gap_3()
        .h(px(44.))
        .rounded(px(9.))
        .px_3()
        .accessibility_label(label)
        .style_when(active, |b| b.bg(move || palette(s).soft))
        .hover(|b| b.bg(move || palette(s).soft))
        .on_press(move || {
            if s.flush() {
                page.set(item);
            }
        })
        .child(
            text(glyph)
                .font_family("Segoe MDL2 Assets")
                .text_size(px(17.))
                .text_color(move || {
                    if active() {
                        palette(s).accent
                    } else {
                        palette(s).muted
                    }
                }),
        )
        .child(when(
            move || !collapsed.get(),
            move || {
                text(label)
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if active() {
                            palette(s).accent
                        } else {
                            palette(s).ink
                        }
                    })
            },
        ))
}

pub fn main_view(s: State) -> impl IntoElement {
    use Page::*;
    let page = signal(Notes);
    let collapsed = signal(false);
    on_key("ctrl+s", move |_| {
        if s.flush() {
            s.notify("已保存");
        }
    });
    let width = signal(
        s.settings
            .with_untracked(|v| v.layout.sidebar_width.clamp(176., 245.)),
    );
    let start = stored(width.get_untracked());
    let resize = move |offset: &Points| width.set((start.get() + offset.0).clamp(176., 245.));
    let nav = view()
        .w(move || px(if collapsed.get() { 66. } else { width.get() }))
        .flex_none()
        .px_3()
        .py_5()
        .gap_2()
        .bg(move || palette(s).bg)
        .border_r_1()
        .border_r_color(move || palette(s).line)
        .child(when(
            move || !collapsed.get(),
            move || {
                nsh_base::resize_handle()
                    .edge(nsh_base::HandleEdge::Trailing)
                    .on_drag_start(move || {
                        start.replace(width.get_untracked());
                    })
                    .on_drag_move(resize)
                    .on_drag_end(move |offset: &Points| {
                        resize(offset);
                        s.layout(|v| v.sidebar_width = width.get_untracked());
                    })
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_4()
                .px_1()
                .child(logo(34.))
                .child(when(
                    move || !collapsed.get(),
                    move || {
                        text("Fragmenta")
                            .text_color(move || palette(s).ink)
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(19.))
                    },
                )),
        )
        .child(link(s, page, collapsed, Notes, "\u{e70f}", "笔记"))
        .child(link(s, page, collapsed, Todos, "\u{e73a}", "待办"))
        .child(link(s, page, collapsed, Tags, "\u{e8ec}", "标签"))
        .child(
            button()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .h(px(44.))
                .rounded(px(9.))
                .hover(|b| b.bg(move || palette(s).soft))
                .on_press(move || s.new_tile())
                .accessibility_label("新建便笺")
                .child(
                    text("\u{e710}")
                        .font_family("Segoe MDL2 Assets")
                        .text_color(move || palette(s).accent),
                )
                .child(when(
                    move || !collapsed.get(),
                    move || text("新建便笺").text_color(move || palette(s).accent),
                )),
        )
        .child(view().flex_1())
        .child(link(s, page, collapsed, Settings, "\u{e713}", "设置"))
        .child(link(s, page, collapsed, About, "\u{e946}", "关于"))
        .child(
            button()
                .h(px(36.))
                .px_3()
                .justify_center()
                .on_press(move || collapsed.update(|b| *b = !*b))
                .accessibility_label("收起或展开侧栏")
                .child(
                    text(move || {
                        if collapsed.get() {
                            "\u{e76c}"
                        } else {
                            "\u{e76b}"
                        }
                    })
                    .font_family("Segoe MDL2 Assets")
                    .text_color(move || palette(s).muted),
                ),
        );
    // A hidden page retains its inputs, filters and scrolling position.
    let pane = move |p: Page| {
        view()
            .flex_1()
            .min_w(px(0.))
            .style_when(move || page.get() != p, |v| v.hidden())
    };
    view()
        .flex_1()
        .flex_row()
        .bg(move || palette(s).panel)
        .child(nav)
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .child(pane(Notes).child(notebook::page(s, move || page.get() == Notes)))
                .child(pane(Todos).child(planner::page(s)))
                .child(pane(Tags).child(tags::page(s)))
                .child(pane(Settings).child(preferences::page(s)))
                .child(pane(About).child(about(s)))
                .child(notice(s)),
        )
}

fn about(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .child(logo(80.))
        .child(heading(s, "Fragmenta"))
        .child(caption(
            s,
            concat!(
                "版本 ",
                env!("CARGO_PKG_VERSION"),
                "   ·   Native Shell   ·   Windows"
            ),
        ))
        .child(text("用 Markdown 记录想法，按日期安排待办。").text_color(move || palette(s).ink))
        .child(
            text(move || {
                format!(
                    "新建便笺    {}     /     保存    Ctrl+S",
                    s.settings.with(|v| v.tile_hotkey.to_uppercase())
                )
            })
            .text_color(move || palette(s).muted)
            .text_size(px(13.)),
        )
        .child(caption(s, "原项目开发者 anewdo"))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(web_link(
                    s,
                    "项目主页",
                    "https://github.com/anewdo/Fragmenta",
                ))
                .child(web_link(
                    s,
                    "上游发布记录",
                    "https://github.com/anewdo/Fragmenta/releases",
                )),
        )
}

fn web_link(s: State, label: &'static str, url: &'static str) -> impl IntoElement {
    crate::ui::action(s, label, move || {
        spawn(async move {
            if !open_url(url).await {
                s.notify(format!("无法打开 {url}"));
            }
        });
    })
}
