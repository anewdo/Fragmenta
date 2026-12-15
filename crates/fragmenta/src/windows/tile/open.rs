//! 磁贴窗口打开与级联定位

use std::sync::Mutex;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::settings::SettingsStore;
use crate::windows::monitor::{clamp_to_display, display_containing};

use super::{CASCADE, MIN_H, MIN_W, view::TileView};

/// 场上磁贴登记项：弱引用探测存活；窗口句柄供级联定位取当前位置。
struct TileEntry {
    view: gpui_kit::WeakEntity<TileView>,
    window: gpui_kit::AnyWindowHandle,
}

static TILES: Mutex<Vec<TileEntry>> = Mutex::new(Vec::new());

/// 关窗路径摘除登记项：磁贴关闭即刻移出登记表，不必等下一次呼出。
pub(super) fn forget(window: gpui_kit::AnyWindowHandle) {
    let mut tiles = TILES.lock().expect("磁贴登记表锁中毒");
    tiles.retain(|tile| tile.window.window_id() != window.window_id());
}

/// 打开新磁贴：每次呼出新开一个窗口，旧磁贴保留（D7 磁贴多开）。
pub fn open_new(cx: &mut App) {
    // 打开尺寸取自设置记忆（用户最近一次磁贴调整，默认 360×480）；
    // 手改 settings.json 可能给出低于最小尺寸的值，钳到 window_min_size 同款下限
    let (tile_w, tile_h) = cx.global::<SettingsStore>().0.read(cx).tile_size();
    let (tile_w, tile_h) = (tile_w.as_f32().max(MIN_W), tile_h.as_f32().max(MIN_H));

    let mut tiles = TILES.lock().expect("磁贴登记表锁中毒");
    // 清理已关磁贴；场上清空后下一次呼出自然回到首开定位（§5.8 重置规则）
    tiles.retain(|tile| tile.view.is_upgradable());

    // 级联参照：创建时机最新的现存磁贴的当前位置（被挪动后跟随），
    // 并反查其所在显示器，级联沿用同一坐标空间做钳制
    let cascade_from = tiles
        .last()
        .and_then(|tile| tile.window.update(cx, |_, window, _| window.bounds()).ok())
        .and_then(|b| {
            let center = point(
                b.origin.x + b.size.width * 0.5,
                b.origin.y + b.size.height * 0.5,
            );
            display_containing(cx, center).map(|(monitor, display_id)| {
                (
                    b.origin.x.as_f32(),
                    b.origin.y.as_f32(),
                    monitor,
                    display_id,
                )
            })
        });

    // 场上已有磁贴：相对其当前位置级联偏移；场上没有：窗口中心对准光标。
    // 空间不足时钳制，保证完整落在显示器内
    let cursor = crate::win32::cursor_placement();
    let (origin, display_id) = if let Some((x, y, monitor, display_id)) = cascade_from {
        (
            clamp_to_display(monitor, x + CASCADE, y + CASCADE, tile_w, tile_h),
            display_id,
        )
    } else if let Some(p) = cursor.as_ref() {
        (
            clamp_to_display(
                p.monitor,
                p.cursor.0 - tile_w * 0.5,
                p.cursor.1 - tile_h * 0.5,
                tile_w,
                tile_h,
            ),
            p.display_id,
        )
    } else {
        // 光标定位不可用：回退主显示器居中
        let bounds = Bounds::centered(None, size(px(tile_w), px(tile_h)), cx);
        let display_id = cx.primary_display().map(|d| u64::from(d.id())).unwrap_or(0);
        (
            (bounds.origin.x.as_f32(), bounds.origin.y.as_f32()),
            display_id,
        )
    };

    let bounds = Bounds {
        origin: point(px(origin.0), px(origin.1)),
        size: size(px(tile_w), px(tile_h)),
    };
    // display_id 绑定目标显示器：gpui 后端按目标显示器 scale 换算 bounds
    // 并校验中心点，缺失该 id 时窗口回退到主显示器默认居中（§9 条目 5）
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id: Some(DisplayId::new(display_id)),
        titlebar: None,
        kind: WindowKind::PopUp,
        // 最小尺寸：后端 WM_GETMINMAXINFO 原生钳制（api-notes §2 配套）
        window_min_size: Some(size(px(MIN_W), px(MIN_H))),
        ..Default::default()
    };
    drop(tiles);

    let task = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| TileView::new(window, cx))
    });
    cx.spawn(async move |_| match task.await {
        Ok((window, view)) => TILES.lock().expect("磁贴登记表锁中毒").push(TileEntry {
            view: view.downgrade(),
            window,
        }),
        Err(err) => eprintln!("[fragmenta] 打开磁贴失败: {err:?}"),
    })
    .detach();
}
