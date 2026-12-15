//! 队列与生命周期托管给 gpui-base 的 toast 设施：`ToastManager` 记录条目、
//! 驱动进出场阶段与逐条滞留计时（`ToastOptions::timeout`，悬停展开堆叠时暂停），
//! `ToastStack` 负责堆叠几何与展开动画。本模块提供卡片外观（图标 / 标题 /
//! 明细 / 关闭按钮）与 deferred 图层挂载：以 [`TOAST_LAYER`] 绘制在弹窗
//! （`10 + layer`）与弹层之上，卡片 `occlude` 保证点击不落入其下遮罩。
//!
//! 条目携带触发窗口句柄，仅在该窗口渲染；同一窗口至多同屏 [`MAX_ON_SCREEN`]
//! 条，超出时最老的存活条目立即进入退场腾出容量。滞留时长由条目自带
//! （notice 短 / report 长），关闭按钮可提前触发退场。

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    StyledExt as _, Toast as BaseToast, ToastManager, ToastMotion, ToastOptions, ToastStack,
    ToastStackState, ToastTransitionStatus,
};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::ui::tokens;

/// 短提示（单行成功 / 出错文案）滞留时长。
const NOTICE_DWELL: Duration = Duration::from_secs(2);
/// 报告（含明细行）滞留时长。
const REPORT_DWELL: Duration = Duration::from_secs(4);
/// 图层级次：弹窗为 `10 + layer`、弹层为 100，提示条位于二者之上；
/// tooltip（200）仍盖在提示条之上。
const TOAST_LAYER: usize = 150;
/// 入场动画时长：滑入 + 淡入。
const ENTER_DURATION: Duration = Duration::from_millis(240);
/// 退场动画时长：沿原路滑回 + 淡出。
const EXIT_DURATION: Duration = Duration::from_millis(180);
/// 滑动行程（逻辑像素）。
const SLIDE: Pixels = px(24.);
/// 同一触发窗口同屏可见的存活条目上限；超出时最老条目立即退场。
const MAX_ON_SCREEN: usize = 3;
/// 生命周期时钟步进：推进进出场阶段与自动隐藏计时。
const ADVANCE_INTERVAL: Duration = Duration::from_millis(50);

/// 堆叠运动参数：进出场时长与卡片动画一致，管理器据此决定
/// 退场条目何时卸载。
fn motion() -> ToastMotion {
    ToastMotion {
        duration: ENTER_DURATION,
        exit_duration: EXIT_DURATION,
        ..ToastMotion::sonner()
    }
}

/// toast 级别：决定状态图标与强调色。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastKind {
    /// 信息：中性说明文案。
    #[allow(dead_code)] // 待接入调用点
    Info,
    /// 成功：绿圈对勾。
    Success,
    /// 警告：黄色叹号。
    Warn,
    /// 错误：红圈叉号。
    Error,
}

impl ToastKind {
    fn icon(self) -> IconName {
        match self {
            ToastKind::Info => IconName::Info,
            ToastKind::Success => IconName::CircleCheck,
            ToastKind::Warn => IconName::CircleAlert,
            ToastKind::Error => IconName::CircleX,
        }
    }

    fn color(self, theme: &gpui_kit::component::Theme) -> Hsla {
        match self {
            ToastKind::Info => theme.info,
            ToastKind::Success => theme.success,
            ToastKind::Warn => theme.warning,
            ToastKind::Error => theme.danger,
        }
    }
}

/// 出现位置：决定堆叠锚点与入场滑动方向。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastPlacement {
    /// 右上角，沿水平方向滑入 / 滑出。
    TopRight,
    /// 顶部居中，沿垂直方向从上方滑入 / 滑出。
    TopCenter,
}

/// 一条 toast 的展示内容。
pub(crate) struct Toast {
    /// 主报告（一行），如保存结果或导出摘要。
    pub title: String,
    /// 明细（多行，可无），如失败项列表。
    pub detail: Option<String>,
    /// 级别：决定图标与强调色。
    pub kind: ToastKind,
    /// 滞留时长：到时自动关闭。
    pub dwell: Duration,
    /// 出现位置与动画方向，默认右上。
    pub placement: ToastPlacement,
}

impl Toast {
    /// 短提示：单行文案，短滞留。
    pub(crate) fn notice(title: impl Into<String>, kind: ToastKind) -> Self {
        Self {
            title: title.into(),
            detail: None,
            kind,
            dwell: NOTICE_DWELL,
            placement: ToastPlacement::TopCenter,
        }
    }

    /// 报告：标题 + 可选明细，滞留较长时间。
    pub(crate) fn report(
        title: impl Into<String>,
        detail: Option<String>,
        kind: ToastKind,
    ) -> Self {
        Self {
            title: title.into(),
            detail,
            kind,
            dwell: REPORT_DWELL,
            placement: ToastPlacement::TopRight,
        }
    }

    /// 指定出现位置（默认右上）。
    #[allow(dead_code)] // 待接入调用点
    pub(crate) fn placement(mut self, placement: ToastPlacement) -> Self {
        self.placement = placement;
        self
    }
}

/// 信息提示：中性说明文案。
#[allow(dead_code)] // 待接入调用点
pub(crate) fn info(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    push(Toast::notice(message, ToastKind::Info), window, cx);
}

/// 成功提示：触发窗口的右上角浮层，短滞留后自动关闭。
pub(crate) fn success(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    push(Toast::notice(message, ToastKind::Success), window, cx);
}

/// 警告提示：非致命的校验或部分失败。
pub(crate) fn warn(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    push(Toast::notice(message, ToastKind::Warn), window, cx);
}

/// 失败提示：状态图标与强调色标红。
pub(crate) fn error(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    push(Toast::notice(message, ToastKind::Error), window, cx);
}

/// 推送一条自定义 toast（如需指定出现位置，经 [`Toast::placement`]）。
pub(crate) fn push(toast: Toast, window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    let store = cx.global::<ToastStore>().0.clone();
    store.update(cx, |state, cx| state.show(toast, handle, cx));
}

/// App 级共享 toast store：任意功能可推报，各窗口 shell 挂载浮层渲染。
pub(crate) struct ToastStore(pub(crate) Entity<ToastState>);

impl Global for ToastStore {}

/// 单个窗口的 toast 生命周期与堆叠状态：队列、计时与展开状态按窗口隔离。
struct WindowToasts {
    manager: ToastManager<u64, Toast>,
    stacks: Vec<(Anchor, ToastStackState)>,
}

impl WindowToasts {
    fn new() -> Self {
        Self {
            manager: ToastManager::new(motion()),
            stacks: Vec::new(),
        }
    }

    /// 取该锚点对应的堆叠状态（首次使用时登记）；`ToastStackState` 内部
    /// 共享测量与展开状态，克隆后交给渲染元素持有。
    fn stack_state(&mut self, anchor: Anchor) -> ToastStackState {
        if let Some((_, state)) = self
            .stacks
            .iter()
            .find(|(registered, _)| *registered == anchor)
        {
            return state.clone();
        }
        let state = ToastStackState::default();
        self.stacks.push((anchor, state.clone()));
        state
    }

    /// 堆叠是否被悬停 / 聚焦展开：展开期间暂停自动隐藏计时。
    fn is_expanded(&self) -> bool {
        self.stacks.iter().any(|(_, state)| state.is_expanded())
    }
}

/// toast 状态：按窗口持有堆叠队列，驱动统一的生命周期时钟。
pub(crate) struct ToastState {
    windows: HashMap<WindowId, WindowToasts>,
    next_id: u64,
    is_advancing: bool,
}

impl ToastState {
    pub(crate) fn new() -> Self {
        Self {
            windows: HashMap::new(),
            next_id: 0,
            is_advancing: false,
        }
    }

    /// 展示一条 toast（入队），同屏超出上限时最老的存活条目立即进入退场。
    pub(crate) fn show(&mut self, toast: Toast, window: AnyWindowHandle, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        let timeout = toast.dwell;
        let now = cx.background_executor().now();
        let window_toasts = self
            .windows
            .entry(window.window_id())
            .or_insert_with(WindowToasts::new);
        window_toasts.manager.push(
            id,
            toast,
            ToastOptions {
                timeout: Some(timeout),
            },
            now,
        );

        // 同屏容量按存活条目计；超出时让最老的存活条目立即退场。
        let alive: Vec<u64> = window_toasts
            .manager
            .iter()
            .filter(|(_, _, status)| *status != ToastTransitionStatus::Ending)
            .map(|(id, _, _)| *id)
            .collect();
        if alive.len() > MAX_ON_SCREEN {
            window_toasts.manager.dismiss(&alive[0], now);
        }

        self.start_advancing(cx);
        cx.notify();
    }

    /// 提前退场（关闭按钮）：进入退场阶段，动画结束时由管理器移除。
    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let mut changed = false;
        for window in self.windows.values_mut() {
            changed |= window.manager.dismiss(&id, now);
        }
        if changed {
            self.start_advancing(cx);
            cx.notify();
        }
    }

    /// 推进所有窗口的生命周期时钟；堆叠展开时暂停该窗口的隐藏计时。
    fn advance(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let mut changed = false;
        for window in self.windows.values_mut() {
            let paused = window.is_expanded();
            changed |= window.manager.advance(now, paused).changed;
        }
        if changed {
            cx.notify();
        }
    }

    /// 是否仍有条目在过渡或倒数：无条目时时钟空转即退出。
    fn needs_clock(&self) -> bool {
        self.windows
            .values()
            .any(|window| !window.manager.is_empty())
    }

    /// 启动生命周期时钟；已有循环在跑时不重复启动。
    fn start_advancing(&mut self, cx: &mut Context<Self>) {
        if self.is_advancing {
            return;
        }
        self.is_advancing = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ADVANCE_INTERVAL).await;
                let running = this.update(cx, |state, cx| {
                    state.advance(cx);
                    state.is_advancing = state.needs_clock();
                    state.is_advancing
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// 当前窗口待渲染的卡片：管理器按入队顺序给出条目与阶段。
    fn visible_cards(&self, window_id: WindowId) -> Vec<CardSpec> {
        self.windows
            .get(&window_id)
            .map(|window| {
                window
                    .manager
                    .iter()
                    .map(|(id, toast, status)| CardSpec {
                        id: *id,
                        status,
                        kind: toast.kind,
                        placement: toast.placement,
                        title: toast.title.clone(),
                        detail: toast.detail.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 单条卡片：icon 居左、文本居右、关闭按钮收尾。
    /// 卡片 `relative` 定位，滑动动画以 inset 偏移实现，堆叠互不干扰。
    fn render_card(spec: &CardSpec, cx: &mut Context<Self>) -> AnyElement {
        let (foreground, muted, border, popover) = {
            let theme = cx.theme();
            (
                theme.foreground,
                theme.muted_foreground,
                theme.border,
                theme.tokens.popover,
            )
        };
        let icon_color = spec.kind.color(cx.theme());
        let icon = spec.kind.icon();
        let title = spec.title.clone();
        let detail = spec.detail.clone();
        let id = spec.id;
        let closing = spec.status == ToastTransitionStatus::Ending;
        let placement = spec.placement;

        // occlude：卡片区域遮挡其下图层的命中测试，点击（含关闭按钮）
        // 不会穿透到弹窗遮罩。卡片在堆叠容器流内 `relative` 定位，
        // 动画偏移不改变其占位。
        BaseToast::new(ElementId::NamedInteger("toast-card".into(), id))
            .transition_status(spec.status)
            .relative()
            .w_full()
            .occlude()
            .h_flex()
            .items_start()
            .gap(tokens::spacing::SM)
            .p(tokens::spacing::SM)
            .rounded(tokens::radius::MD)
            .border_1()
            .border_color(border)
            .bg(popover)
            .shadow_sm()
            .child(Icon::new(icon).size_4().text_color(icon_color))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(foreground)
                            .child(title),
                    )
                    .when_some(detail, |el, detail| {
                        el.child(div().text_sm().text_color(muted).child(detail))
                    }),
            )
            .child(
                Button::new(ElementId::NamedInteger("toast-close".into(), id))
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
            )
            .with_animation(
                ElementId::NamedInteger(format!("toast-slide-{id}").into(), closing as u64),
                Animation::new(if closing {
                    EXIT_DURATION
                } else {
                    ENTER_DURATION
                })
                .with_easing(ease_in_out),
                move |this, delta| match placement {
                    // 右上：沿水平滑入 / 滑出。
                    ToastPlacement::TopRight => {
                        if closing {
                            this.opacity(1. - delta).left(delta * SLIDE)
                        } else {
                            this.opacity(delta).left((1. - delta) * SLIDE)
                        }
                    }
                    // 顶部居中：沿垂直从上方滑入 / 滑出。
                    ToastPlacement::TopCenter => {
                        if closing {
                            this.opacity(1. - delta).top(-delta * SLIDE)
                        } else {
                            this.opacity(delta).top(-(1. - delta) * SLIDE)
                        }
                    }
                },
            )
            .into_any_element()
    }

    /// 单个锚点的堆叠：kit 负责层间偏移、展开与重排动画。
    fn render_stack(
        id: ElementId,
        anchor: Anchor,
        state: ToastStackState,
        specs: Vec<CardSpec>,
        anchor_top: Pixels,
        center_left: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stack = specs
            .into_iter()
            .fold(ToastStack::new(id, state), |stack, spec| {
                let item_id = ElementId::NamedInteger("toast".into(), spec.id);
                let card = Self::render_card(&spec, cx);
                stack.item(item_id, card)
            })
            .placement(anchor)
            .w(tokens::widths::TOAST)
            .absolute();
        let stack = match anchor {
            Anchor::TopCenter => stack.top(anchor_top).left(center_left),
            _ => stack.top(anchor_top).right(tokens::spacing::LG),
        };
        stack.into_any_element()
    }
}

/// 单条卡片的渲染数据：从队列条目拷贝，避免渲染期间持有状态借用。
struct CardSpec {
    id: u64,
    status: ToastTransitionStatus,
    kind: ToastKind,
    placement: ToastPlacement,
    title: String,
    detail: Option<String>,
}

impl Render for ToastState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window_id = window.window_handle().window_id();
        let cards = self.visible_cards(window_id);
        if cards.is_empty() {
            // 无内容时仅占 absolute 定位，不参与 flex 布局
            return div().absolute().into_any_element();
        }

        let viewport = window.viewport_size();
        // 顶部居中锚点：水平居中（窗口窄于卡片时贴左缘防溢出）
        let center_left =
            px(((viewport.width.as_f32() - tokens::widths::TOAST.as_f32()) / 2.).max(0.));
        let anchor_top = tokens::heights::TITLE_BAR + tokens::spacing::LG;

        let (top_right, top_center): (Vec<CardSpec>, Vec<CardSpec>) = cards
            .into_iter()
            .partition(|spec| spec.placement == ToastPlacement::TopRight);

        let window_toasts = self
            .windows
            .get_mut(&window_id)
            .expect("有卡片即已登记窗口状态");
        let right_state =
            (!top_right.is_empty()).then(|| window_toasts.stack_state(Anchor::TopRight));
        let center_state =
            (!top_center.is_empty()).then(|| window_toasts.stack_state(Anchor::TopCenter));

        // 与弹窗同构的 deferred 图层宿主：卡片窗口坐标定位；宿主自身无
        // 鼠标处理，卡片之外的点击照常到达其下的弹窗遮罩。
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(viewport.width)
                    .h(viewport.height)
                    .when_some(right_state, |this, state| {
                        this.child(Self::render_stack(
                            ElementId::NamedInteger("toast-stack".into(), 0),
                            Anchor::TopRight,
                            state,
                            top_right,
                            anchor_top,
                            center_left,
                            cx,
                        ))
                    })
                    .when_some(center_state, |this, state| {
                        this.child(Self::render_stack(
                            ElementId::NamedInteger("toast-stack".into(), 1),
                            Anchor::TopCenter,
                            state,
                            top_center,
                            anchor_top,
                            center_left,
                            cx,
                        ))
                    }),
            ),
        )
        .with_priority(TOAST_LAYER)
        .into_any_element()
    }
}
