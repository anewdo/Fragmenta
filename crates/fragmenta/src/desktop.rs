//! 在 NSH 应用根上安装桌面服务，主窗口隐藏时托盘和快捷键仍然有效。

use nsh_core::{
    desktop::{QuitMode, QuitRequestOptions},
    element::desktop::{
        WindowRef, cancel_quit_request, current_window, on_app_quit, on_quit_request, quit,
        set_quit_mode, set_quit_request_options,
    },
    prelude::*,
};

use crate::State;

#[path = "hotkey.rs"]
mod hotkey;
#[path = "single_instance.rs"]
mod single_instance;
#[path = "tray.rs"]
mod tray;

pub(crate) use hotkey::rebind;
pub use single_instance::app_id;

#[derive(Clone, Copy)]
struct MainWindow {
    open: Signal<bool>,
    handle: Stored<Option<WindowRef>>,
}

impl MainWindow {
    fn show(self) {
        if let Some(window) = self.handle.get() {
            window.focus();
        } else {
            // --silent 启动时还没有创建主窗口。
            self.open.set(true);
        }
    }

    fn exit(self, s: State) {
        if s.flush() {
            quit();
        } else {
            cancel_quit_request();
            self.show();
        }
    }
}

/// 返回绑定到声明式主窗口的 open 信号。
pub(crate) fn install(s: State) -> Signal<bool> {
    set_quit_mode(QuitMode::Explicit);
    let main = MainWindow {
        open: signal(single_instance::visible_at_launch()),
        handle: stored(None),
    };
    global::<Option<MainWindow>>().set(Some(main));
    single_instance::listen(main);
    tray::install(s, main);
    hotkey::install(s);

    set_quit_request_options(QuitRequestOptions::default().system(true));
    on_quit_request(move || main.exit(s));
    // Windows 上 run_app 直接退出进程，不能依靠 main 返回后的析构保存。
    on_app_quit(move || {
        s.flush();
        std::future::ready(())
    });
    main.open
}

/// open_window 打开的便笺与主窗口在不同的组件树中，共用引擎级信号。
pub(crate) fn show_main() {
    if let Some(main) = global::<Option<MainWindow>>().get_untracked() {
        main.show();
    }
}

/// 在 window().content() 内调用。NSH 的 main_window() 是不可见的应用宿主。
pub(crate) fn bind_main(s: State) {
    let main = global::<Option<MainWindow>>()
        .get_untracked()
        .expect("需要先安装桌面服务");
    let window = current_window();
    main.handle.replace(Some(window.clone()));
    cleanup(move || {
        main.handle.try_with(|handle| *handle = None);
    });

    let target = window.clone();
    window.on_close_press(move |_| {
        if s.settings.with_untracked(|settings| settings.close_to_quit) {
            main.exit(s);
        } else if s.flush() {
            target.hide();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Editor, blank};
    use fragmenta_core::{db::Db, settings::Settings};
    use nsh_core::{
        EventKind, ROOT_ID,
        desktop::WindowAttributes,
        element::{Root, desktop::window as app_window},
        platform::{Idiom, Os},
        single_instance::SecondInstance,
    };
    use nsh_engine::EngineConfig;
    use nsh_testing::Headless;
    use std::path::PathBuf;

    #[component]
    fn DesktopTest() -> impl IntoElement {
        let dir = engine_context::<PathBuf>().unwrap();
        let db = Db::open(&dir.join("fragmenta.db")).unwrap();
        let s = State::new(db, Settings::default(), dir.join("settings.json"));
        let open = install(s);
        let mut attrs = WindowAttributes::default();
        attrs.close_on_press = Some(false);
        app_window()
            .id("main")
            .open(open)
            .attributes(attrs)
            .content(move || {
                bind_main(s);
                let editor = Editor::new(s, blank());
                crate::ui::action(s, "保存并退出", move || {
                    editor.edit(s, |n| n.content = "写入草稿".into());
                    s.settings.update(|v| v.close_to_quit = true);
                })
            })
    }

    #[test]
    fn close_to_tray_reopen_and_flush_on_exit() -> Result<(), String> {
        let dir = tempfile::tempdir().unwrap();
        let mut config = EngineConfig::new(Root::of::<DesktopTest>());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        config.context = config.context.with(dir.path().to_path_buf());
        let mut app = Headless::start(config).unwrap();
        app.wait_for("保存并退出")?;
        app.press_window_close("main")?;
        assert!(!app.quit());
        assert!(!app.window_state("main")?.unwrap().visible);

        for (args, visible) in [(vec!["--silent".into()], false), (vec![], true)] {
            app.engine().control().dispatch_event(
                ROOT_ID,
                EventKind::SecondInstance,
                SecondInstance::new(args, "").to_payload(),
            );
            assert!(app.settle());
            assert_eq!(app.window_state("main")?.unwrap().visible, visible);
        }
        app.press("保存并退出")?;
        app.press_window_close("main")?;
        assert!(app.quit());
        let db = Db::open(&dir.path().join("fragmenta.db")).unwrap();
        assert_eq!(
            db.notes(&Default::default()).unwrap()[0].content,
            "写入草稿"
        );
        Ok(())
    }
}
