//! 主窗口 shell

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::animation::{EffectTransition, ease_in_out_cubic};
use gpui_kit::component::{ActiveTheme as _, Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::sync::Arc;
use std::time::Duration;

use crate::about::AboutPage;
use crate::notes::NotesPage;
use crate::settings::SettingsPage;
use crate::taxonomy::TaxonomyPage;
use crate::todos::TodosPage;
use crate::ui::layout::LayoutClass;
use crate::ui::tokens::{self, TextRole, TextRoleExt as _};
use crate::widgets::toast::{ToastState, ToastStore};
use crate::widgets::window_title_bar;
use crate::windows::monitor::{clamp_to_display, display_containing, persistable_origin};

/// 侧栏展开 / 收起宽度动画时长
const SIDEBAR_TRANSITION_DURATION: Duration = Duration::from_millis(200);

/// 标题栏应用图标边长：MainShell 局部特例，命名常量集中声明（ADR-0007）。
const TITLEBAR_ICON_SIZE: Pixels = px(32.);

/// 标题栏图标纹理边长：显示尺寸的 2 倍，覆盖 200% 缩放下的 1:1 采样。
const TITLEBAR_ICON_TEXTURE: u32 = 64;

/// 主窗口单例登记：窗口 handle 存于 App 全局，重复 `open` 激活既有窗口（D7）。
struct MainWindow {
    handle: AnyWindowHandle,
    _closed_sub: Subscription,
}

impl Global for MainWindow {}

/// 开窗落定后的回放回调；`None` 表示开窗失败。
type OpenWaiter = Box<dyn FnOnce(Option<AnyWindowHandle>, &mut App)>;

/// 开窗进行中：期间的打开请求排队，窗口落定后统一回放（D7 单例不重复开窗）。
#[derive(Default)]
struct MainWindowOpening {
    waiters: Vec<OpenWaiter>,
}

impl Global for MainWindowOpening {}

/// 页面路由；各页 Entity 常驻于 shell，切换保留页面状态（架构 §5.8）。
/// 当前页由侧栏菜单高亮指明，无需文字大标题。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Notes,
    Todos,
    Tags,
    Settings,
    About,
}

/// 侧栏拖宽的拖拽值：仅作 `on_drag` 类型标记，不带数据。
struct SidebarResizeDrag;

/// 拖宽发起时的幽灵视图：gpui 拖拽协议需要一个 `Render` 载体，渲染为空，
/// 拖动全程由 `on_drag_move` 承载。
struct SidebarResizeGhost;

impl Render for SidebarResizeGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 打开主窗口；已开则激活既有窗口（单例幂等，D7）。
pub fn open(cx: &mut App) {
    open_handle_with(cx, |_, _| {});
}

/// 打开或激活主窗口，窗口可用后回调；开窗飞行期间不再重复开窗。
pub(crate) fn open_handle_with(
    cx: &mut App,
    then: impl FnOnce(Option<AnyWindowHandle>, &mut App) + 'static,
) {
    if let Some(handle) = live_handle(cx) {
        then(Some(handle), cx);
        return;
    }
    if !cx.has_global::<MainWindowOpening>() {
        cx.set_global(MainWindowOpening::default());
    }
    cx.global_mut::<MainWindowOpening>()
        .waiters
        .push(Box::new(then));

    let (bounds, display_id) = initial_bounds(cx);
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id,
        window_min_size: Some(size(
            tokens::widths::MAIN_WINDOW_MIN,
            tokens::heights::MAIN_WINDOW_MIN,
        )),
        ..TitleBar::window_options()
    };
    // TitleBar 自绘不展示标题文字；任务栏 / Alt-Tab 仍显示应用名
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some("Fragmenta".into());
    }

    let task = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| MainShell::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| match opened {
            Ok((handle, _)) => register_main(cx, handle),
            Err(err) => {
                eprintln!("[fragmenta] 打开主窗口失败: {err:?}");
                replay_waiters(cx, None);
            }
        });
    })
    .detach();
}

/// 存活窗口才激活并返回；已关闭时登记表过期。
fn live_handle(cx: &mut App) -> Option<AnyWindowHandle> {
    let handle = cx.try_global::<MainWindow>()?.handle;
    if !cx.windows().contains(&handle) {
        return None;
    }
    let typed = handle.downcast::<gpui_kit::base::Root>()?;
    typed
        .update(cx, |_, window, _| window.activate_window())
        .ok()?;
    Some(handle)
}

/// 窗口落定：登记单例与关闭订阅。
fn register_main(cx: &mut App, handle: AnyWindowHandle) {
    let closed_sub = cx.on_window_closed(move |cx, closed_id| {
        let is_current = cx
            .try_global::<MainWindow>()
            .is_some_and(|main| main.handle.window_id() == closed_id);
        if is_current && closed_id == handle.window_id() {
            cx.remove_global::<MainWindow>();
        }
    });
    cx.set_global(MainWindow {
        handle,
        _closed_sub: closed_sub,
    });
    replay_waiters(cx, Some(handle));
}

/// 回放开窗期间排队的请求；`handle` 为 `None` 表示开窗失败。
fn replay_waiters(cx: &mut App, handle: Option<AnyWindowHandle>) {
    let waiters = if cx.has_global::<MainWindowOpening>() {
        std::mem::take(&mut cx.global_mut::<MainWindowOpening>().waiters)
    } else {
        Vec::new()
    };
    if cx.has_global::<MainWindowOpening>() {
        cx.remove_global::<MainWindowOpening>();
    }
    for waiter in waiters {
        waiter(handle, cx);
    }
}

/// 主窗口初始 bounds：有记忆位置则沿用，并按所在显示器钳制（同时绑定
/// 该显示器 id，后端才按目标显示器 scale 换算坐标）；无记录、或记录点
/// 已不在任何显示器上（显示器布局变化）时居中主显示器。
fn initial_bounds(cx: &App) -> (Bounds<Pixels>, Option<DisplayId>) {
    let window_size = size(tokens::widths::MAIN_WINDOW, tokens::heights::MAIN_WINDOW);
    let origin = cx
        .try_global::<crate::settings::SettingsStore>()
        .and_then(|store| store.0.read(cx).main_window_origin());
    let Some(origin) = origin else {
        return (Bounds::centered(None, window_size, cx), None);
    };
    let Some((display, display_id)) = display_containing(cx, origin) else {
        return (Bounds::centered(None, window_size, cx), None);
    };
    let (x, y) = clamp_to_display(
        display,
        origin.x.as_f32(),
        origin.y.as_f32(),
        window_size.width.as_f32(),
        window_size.height.as_f32(),
    );
    (
        Bounds {
            origin: point(px(x), px(y)),
            size: window_size,
        },
        Some(DisplayId::new(display_id)),
    )
}

/// 主窗口 shell：自绘标题栏 + 侧栏导航（可拖宽 / 可收起，带动画）+
/// 五页常驻 Entity 路由。
struct MainShell {
    page: Page,
    /// 标题栏应用图标：与 exe 资源、托盘、关于页同源的内嵌 `.ico` 解码所得。
    app_icon: Option<Arc<RenderImage>>,
    sidebar_collapsed: bool,
    /// 侧栏拖宽进行中：提示线转深蓝；随拖拽结束（on_drop）复位。
    sidebar_resizing: bool,
    /// 侧栏展开宽度（180–420px 钳制）：自持于 shell，收起 / 展开不丢失。
    sidebar_width: Pixels,
    /// 宽度动画起点：仅在收起状态切换时记录当前可见宽度。
    sidebar_anim_from: Pixels,
    /// 宽度动画标识：切换收起状态时递增，拖宽时不重启动画。
    sidebar_anim_seq: u64,
    notes: Entity<NotesPage>,
    todos: Entity<TodosPage>,
    tags: Entity<TaxonomyPage>,
    settings: Entity<SettingsPage>,
    about: Entity<AboutPage>,
    /// toast 浮层（如导出结果报告）：toast 状态变化时重绘 shell。
    toast: Entity<ToastState>,
    _appearance_sub: Subscription,
    _toast_sub: Subscription,
    _bounds_sub: Subscription,
}

impl MainShell {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
        let appearance_sub =
            settings.update(cx, |state, cx| state.attach_appearance_bridge(window, cx));
        // 设置项 close_to_quit 开 → 统一退出路径
        // 关（默认）→ 窗口关闭但进程托盘驻留
        // （QuitMode::Explicit），热键照常呼出磁贴，托盘可再开主窗口。
        // TitleBar 关闭按钮在 Windows 经原生关闭路径，同样走到这里。
        window.on_window_should_close(cx, |window, cx| {
            // 关闭决策时 hwnd 仍有效：显式提交最终位置，避免只依赖销毁期
            // 的 bounds 观察（那时 `window_bounds()` 已退化成无效值）。
            if let Some(origin) = persistable_origin(window.window_bounds()) {
                let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
                settings.update(cx, |state, cx| state.set_main_window_origin(origin, cx));
            }
            let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
            if settings.read(cx).close_to_quit() || crate::app::quit::is_pending(cx) {
                cx.defer(crate::app::quit::request_quit);
                return false;
            }
            true
        });
        // 位置记忆：拖动 / resize / 跨屏后把左上角提交设置层（防抖落盘）。
        // 取 `window_bounds` 的客户区坐标（与打开时写入的值同一坐标系）；
        // 最大化 / 全屏与窗口销毁期产出的无效 bounds 一律跳过。
        let bounds_sub = cx.observe_window_bounds(window, |_, window, cx| {
            let Some(origin) = persistable_origin(window.window_bounds()) else {
                return;
            };
            let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
            settings.update(cx, |state, cx| state.set_main_window_origin(origin, cx));
        });
        let toast = cx.global::<ToastStore>().0.clone();
        let toast_sub = cx.observe(&toast, |_, _, cx| cx.notify());
        let sidebar_width = settings
            .read(cx)
            .sidebar_width()
            .clamp(tokens::widths::SIDEBAR_MIN, tokens::widths::SIDEBAR_MAX);
        // 紧凑档首次进入自动收起一次；此后窗口缩放不再改写用户状态。
        let compact = LayoutClass::from_width(window.viewport_size().width) == LayoutClass::Compact;
        Self {
            page: Page::Notes,
            app_icon: crate::utils::app_icon::decode_render_image(TITLEBAR_ICON_TEXTURE),
            sidebar_collapsed: compact,
            sidebar_resizing: false,
            sidebar_width,
            // 首次渲染不走动画：起点即当前可见宽度
            sidebar_anim_from: if compact {
                tokens::widths::SIDEBAR_COLLAPSED
            } else {
                sidebar_width
            },
            sidebar_anim_seq: 0,
            notes: cx.new(|cx| NotesPage::new(window, cx)),
            todos: cx.new(|cx| TodosPage::new(window, cx)),
            tags: cx.new(|cx| TaxonomyPage::new(window, cx)),
            settings: cx.new(|cx| SettingsPage::new(window, cx)),
            about: cx.new(|cx| AboutPage::new(window, cx)),
            toast,
            _appearance_sub: appearance_sub,
            _toast_sub: toast_sub,
            _bounds_sub: bounds_sub,
        }
    }

    /// 侧栏导航项：图标 + 标题（控件标签角色）+ 激活态，点击切换路由。
    /// 收起时隐藏标题，图标在栏内居中。
    fn nav_item(
        &self,
        page: Page,
        label: &'static str,
        icon: IconName,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.page == page;
        let accent = cx.theme().sidebar_accent;
        let accent_fg = cx.theme().sidebar_accent_foreground;
        let hover = cx.theme().accent;
        let foreground = cx.theme().sidebar_foreground;
        h_flex()
            .id(("sidebar-nav", page as usize))
            .w_full()
            .h(tokens::heights::NAV_ITEM)
            .px(tokens::spacing::MD)
            .gap_x(tokens::spacing::SM)
            .rounded(tokens::radius::SM)
            .items_center()
            .cursor_pointer()
            .when(collapsed, |this| this.justify_center())
            .when(active, |this| {
                this.font_medium().bg(accent).text_color(accent_fg)
            })
            .when(!active, |this| {
                this.hover(move |style| style.bg(hover).text_color(foreground))
            })
            .child(Icon::new(icon).size_5())
            .when(!collapsed, |this| {
                this.child(div().text_role(TextRole::ControlLabel).child(label))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.page = page;
                cx.notify();
            }))
    }
}

impl Render for MainShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.sidebar_collapsed;
        // 收起开关驻留侧栏头部；展开时贴右，收起时居中
        let toggle_icon = if collapsed {
            IconName::PanelLeftOpen
        } else {
            IconName::PanelLeftClose
        };
        let toggle = div()
            .id("sidebar-toggle")
            .flex()
            .items_center()
            .justify_center()
            // 收起态与下方导航项保持相同的命中 / 悬停区域；
            // 展开态用更大的命中区，同时压缩顶部留白，保持该行高度不变。
            .when(collapsed, |this| this.w_full().h(tokens::heights::NAV_ITEM))
            .when(!collapsed, |this| this.size(tokens::heights::CONTROL_LARGE))
            .rounded(tokens::radius::SM)
            .cursor_pointer()
            .hover(|this| this.bg(cx.theme().sidebar_accent.opacity(0.8)))
            .child(Icon::new(toggle_icon).size_5())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.sidebar_anim_from = if this.sidebar_collapsed {
                    tokens::widths::SIDEBAR_COLLAPSED
                } else {
                    this.sidebar_width
                };
                this.sidebar_collapsed = !this.sidebar_collapsed;
                this.sidebar_anim_seq = this.sidebar_anim_seq.wrapping_add(1);
                cx.notify();
            }));
        // 自绘侧栏骨架：kit 侧栏的收起宽度写死 48px，这里由
        // tokens::widths::SIDEBAR_COLLAPSED 决定。锚定左缘，宽度动画在
        // 展开宽 ↔ 收起宽之间过渡；展开期间宽度即拖宽结果。
        let sidebar = v_flex()
            .id("main-sidebar")
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .bg(cx.theme().tokens.sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                h_flex()
                    .w_full()
                    .when(collapsed, |this| this.pt(tokens::spacing::MD))
                    .when(!collapsed, |this| this.pt(tokens::spacing::XS))
                    .px(tokens::spacing::MD)
                    .when(!collapsed, |this| this.justify_end())
                    .when(collapsed, |this| this.justify_center())
                    .child(toggle),
            )
            .child(
                v_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .pt(tokens::spacing::MD)
                    .px(tokens::spacing::MD)
                    .gap_y(tokens::spacing::SM)
                    .children([
                        self.nav_item(Page::Notes, "笔记", IconName::NotebookPen, collapsed, cx),
                        self.nav_item(Page::Todos, "待办", IconName::SquareCheckBig, collapsed, cx),
                        self.nav_item(Page::Tags, "标签", IconName::Tags, collapsed, cx),
                        self.nav_item(Page::Settings, "设置", IconName::Settings, collapsed, cx),
                        self.nav_item(Page::About, "关于", IconName::Info, collapsed, cx),
                    ]),
            );
        let target_width = if collapsed {
            tokens::widths::SIDEBAR_COLLAPSED
        } else {
            self.sidebar_width
        };
        let sidebar = EffectTransition::new(SIDEBAR_TRANSITION_DURATION)
            .ease(ease_in_out_cubic)
            .width(self.sidebar_anim_from, target_width)
            .apply(sidebar, ("sidebar-width", self.sidebar_anim_seq))
            .into_any_element();

        // 拖宽手柄：骑缝式命中带——absolute 横跨接缝两侧（各 4px），不占
        // 布局空间，菜单栏与内容区零间隙衔接；拖动期间宽度跟随指针 x
        // （侧栏锚定窗口左缘），180–420px 钳制。
        // 提示线为命中带的兄弟元素（content 相对坐标），2px 骑缝（盖住
        // 侧栏边框像素 + 1px），与视觉边缘严丝合缝：平时隐形，悬停浅蓝，
        // 拖拽中深蓝
        let handle = div()
            .id("sidebar-resize-events")
            .absolute()
            .top_0()
            .left_0()
            .w_0()
            .h_full()
            .child(
                gpui_kit::base::resize_handle("sidebar-resize", Axis::Horizontal)
                    .with_appearance(gpui_kit::component::resize_handle_appearance())
                    .on_drag(SidebarResizeDrag, |_, _, _, cx| {
                        cx.new(|_| SidebarResizeGhost)
                    }),
            )
            .on_drag_move::<SidebarResizeDrag>(cx.listener(
                |this, ev: &DragMoveEvent<SidebarResizeDrag>, _, cx| {
                    this.sidebar_resizing = true;
                    let x = ev.event.position.x;
                    let width = if x < tokens::widths::SIDEBAR_MIN {
                        tokens::widths::SIDEBAR_MIN
                    } else if x > tokens::widths::SIDEBAR_MAX {
                        tokens::widths::SIDEBAR_MAX
                    } else {
                        x
                    };
                    this.sidebar_width = width;
                    cx.notify();
                },
            ))
            // 拖拽结束检测：带内 `on_mouse_up` 与带外 `on_mouse_up_out`
            // 条件互补，任意左键释放必触其一（on_drop 需要下层 hitbox
            // 未被本带 occlude 遮蔽，不可靠，故弃用）
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.sidebar_resizing {
                        this.sidebar_resizing = false;
                        let width = this.sidebar_width;
                        let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
                        settings.update(cx, |state, _| state.set_sidebar_width(width));
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.sidebar_resizing {
                        this.sidebar_resizing = false;
                        let width = this.sidebar_width;
                        let settings = cx.global::<crate::settings::SettingsStore>().0.clone();
                        settings.update(cx, |state, _| state.set_sidebar_width(width));
                        cx.notify();
                    }
                }),
            );

        let content = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .child(div().flex_1().min_h_0().child(match self.page {
                Page::Notes => self.notes.clone().into_any_element(),
                Page::Todos => self.todos.clone().into_any_element(),
                Page::Tags => self.tags.clone().into_any_element(),
                Page::Settings => self.settings.clone().into_any_element(),
                Page::About => self.about.clone().into_any_element(),
            }))
            // 骑缝手柄与提示线挂在内容列左缘（absolute，不占布局空间），
            // 仅展开态
            .when(!collapsed, |this| this.child(handle));

        v_flex()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            // 顶部通栏 client-side 标题栏：应用图标 + 应用名；最右 = 窗口控制
            .child(window_title_bar::window_title_bar(
                h_flex()
                    .items_center()
                    .gap(tokens::spacing::SM)
                    .when_some(self.app_icon.clone(), |el, icon| {
                        el.child(img(icon).size(TITLEBAR_ICON_SIZE))
                    })
                    .child(
                        div()
                            .text_role(TextRole::ControlLabel)
                            .font_weight(FontWeight::BOLD)
                            .child("Fragmenta"),
                    ),
                window,
                cx,
            ))
            // 中段：侧栏（收起 / 展开带 kit 宽度动画）与内容区紧密衔接，
            // 分隔 / 拖宽由骑缝手柄承担
            .child(h_flex().flex_1().min_h_0().child(sidebar).child(content))
            // toast 浮层最后挂载：后绘制的 absolute 浮层盖在页面内容之上
            .child(self.toast.clone())
    }
}
