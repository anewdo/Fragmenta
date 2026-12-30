//! Windows frontend. One NSH engine owns the main window and all quick notes.
pub mod desktop;
mod notebook;
mod planner;
mod preferences;
mod shell;
mod store;
mod tags;
mod tiles;
mod ui;

use fragmenta_core::settings::ThemeMode;
use nsh_core::{desktop::WindowAttributes, element::desktop::window as app_window, prelude::*};
use store::State;

#[component]
pub fn App() -> impl IntoElement {
    let state = State::open();
    let visible = state.as_ref().ok().copied().map(desktop::install);
    if let Ok(s) = state {
        effect(move || {
            set_color_scheme(match s.settings.with(|cfg| cfg.theme) {
                ThemeMode::Auto => Appearance::System,
                ThemeMode::Dark => Appearance::Dark,
                _ => Appearance::Light,
            })
        });
    }
    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(size(px(920.), px(580.))));
    attrs.close_on_press = Some(state.is_err());
    app_window()
        .id("main")
        .title("Fragmenta")
        .restore_bounds(true)
        .attributes(attrs)
        .open(move || visible.is_none_or(|v| v.get()))
        .content(move || match &state {
            Ok(s) => {
                desktop::bind_main(*s);
                shell::main_view(*s).into_element()
            }
            Err(error) => view()
                .flex_1()
                .bg(rgb(0xffffff))
                .p_8()
                .gap_4()
                .child(
                    text("无法打开 Fragmenta")
                        .text_size(px(24.))
                        .text_color(rgb(0x202830)),
                )
                .child(text(error.clone()).text_color(rgb(0x8e3232)))
                .into_element(),
        })
}

#[cfg(test)]
mod flows;
