#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nsh_platform_windows::{AppOptions, AppSource, Root, run_app};

fn main() -> impl std::process::Termination {
    let app_id = fragmenta::desktop::app_id();
    run_app(
        AppSource::Rust(Root::of::<fragmenta::App>().app_id(app_id.clone())),
        AppOptions {
            title: "Fragmenta".into(),
            app_id,
            size: (1180, 760),
            single_instance: true,
            ..Default::default()
        },
    )
}
