//! 测试窗口装配：kit 1.0 的 `open_window` 异步且要求 `'static` 构建器，
//! 测试改走同步 `TestAppContext` 窗口并自行挂 `base::Root`（与 kit 官方 fixture 同法）。

use gpui_kit::{App, Context, Entity, Render, TestAppContext, Window, WindowHandle, base::Root};

/// 打开承载 `Root` 的同步测试窗口，返回窗口句柄与内容实体。
pub(crate) fn open_window<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (WindowHandle<Root>, Entity<V>) {
    let mut content = None;
    let window = cx.add_window(|window, cx: &mut Context<Root>| {
        let view = build(window, cx);
        content = Some(view.clone());
        Root::new(view, window, cx)
    });
    (window, content.expect("窗口构建器已执行"))
}
