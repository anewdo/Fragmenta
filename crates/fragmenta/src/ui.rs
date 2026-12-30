//! Shared visual styles. Color bindings re-read the selected palette on theme changes.
use fragmenta_core::settings::ThemeMode;
use nsh_base::{button, input};
use nsh_core::prelude::*;

use crate::State;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub panel: Hsla,
    pub soft: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub danger: Hsla,
}

pub fn palette(s: State) -> Palette {
    use ThemeMode::*;
    let mut mode = s.settings.with(|v| v.theme);
    if mode == Auto && dark() {
        mode = Dark;
    }
    let colors = match mode {
        Dark => [
            0x191c21, 0x20242a, 0x303843, 0xf2f4f8, 0xb2bece, 0x373f4b, 0x99bcff, 0x142544,
            0xff938e,
        ],
        LiteraryGreen => [
            0xedf2eb, 0xfbfcf8, 0xdcece1, 0x213934, 0x536e65, 0xd5e2d8, 0x26604e, 0xffffff,
            0xac3a33,
        ],
        Ceramic => [
            0xf4efe9, 0xfffcf8, 0xf8e7dc, 0x312622, 0x806a61, 0xe9dfd6, 0xb94d2c, 0xffffff,
            0xb23231,
        ],
        Light | Auto => [
            0xf2f5fa, 0xffffff, 0xe5edff, 0x19243a, 0x5f708a, 0xdfe5ef, 0x315dc0, 0xffffff,
            0xb43c48,
        ],
    };
    from_colors(colors)
}

fn from_colors(colors: [u32; 9]) -> Palette {
    let [bg, panel, soft, ink, muted, line, accent, on_accent, danger] =
        colors.map(|c| rgb(c).into());
    Palette {
        bg,
        panel,
        soft,
        ink,
        muted,
        line,
        accent,
        on_accent,
        danger,
    }
}

pub fn action(s: State, label: &'static str, f: impl Fn() + 'static) -> impl IntoElement {
    control(s, label, false, f)
}

pub fn primary(s: State, label: &'static str, f: impl Fn() + 'static) -> impl IntoElement {
    control(s, label, true, f)
}

fn control(
    s: State,
    label: &'static str,
    filled: bool,
    f: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .px(px(12.))
        .h(px(34.))
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(move || {
            if filled {
                palette(s).accent
            } else {
                palette(s).bg
            }
        })
        .hover(|v| v.opacity(0.83))
        .active(|v| v.opacity(0.65))
        .on_press(f)
        .child(
            text(label)
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if filled {
                        palette(s).on_accent
                    } else {
                        palette(s).ink
                    }
                }),
        )
}

pub fn field(s: State, value: Signal<String>, hint: &'static str) -> impl IntoElement {
    input()
        .value(move || value.get())
        .placeholder(hint)
        .on_change(move |v: &str| value.set(v.to_owned()))
        .flex_1()
        .min_w(px(0.))
        .h(px(36.))
        .px_3()
        .rounded(px(7.))
        .border_1()
        .border_color(move || palette(s).line)
        .bg(move || palette(s).panel)
        .text_color(move || palette(s).ink)
        .placeholder_color(move || palette(s).muted)
        .caret_color(move || palette(s).accent)
        .text_size(px(14.))
}

pub fn heading(s: State, title: &'static str) -> impl IntoElement {
    text(title)
        .text_size(px(23.))
        .font_weight(FontWeight::BOLD)
        .text_color(move || palette(s).ink)
}

pub fn caption(s: State, label: &'static str) -> impl IntoElement {
    text(label)
        .text_size(px(13.))
        .text_color(move || palette(s).muted)
}

pub fn notice(s: State) -> impl IntoElement {
    when(
        move || !s.message.with(String::is_empty),
        move || {
            button()
                .px_4()
                .py_2()
                .bg(move || palette(s).soft)
                .on_press(move || s.message.set(String::new()))
                .child(
                    text(move || s.message.get())
                        .text_color(move || palette(s).ink)
                        .text_size(px(13.)),
                )
        },
    )
}
