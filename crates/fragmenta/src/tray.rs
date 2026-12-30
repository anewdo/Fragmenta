use nsh_core::element::desktop::{MenuItem, set_tray, tray};

use super::MainWindow;
use crate::State;

pub(super) fn install(s: State, main: MainWindow) {
    // 未指定 icon 时，Windows 后端自动读取 exe 的嵌入图标。
    set_tray(
        tray()
            .tooltip("Fragmenta")
            .on_click(move |_| main.show())
            .menu([
                MenuItem::new("打开主窗口").on_select(move || main.show()),
                MenuItem::new("新建便笺").on_select(move || {
                    s.new_tile();
                }),
                MenuItem::separator(),
                MenuItem::new("退出").on_select(move || main.exit(s)),
            ]),
    );
}
