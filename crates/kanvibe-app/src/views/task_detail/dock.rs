//! 왼쪽 dock(TS `TaskDetailContent`의 `<aside>`). 보드 복귀 버튼, dock 항목, 아래쪽 사용량 버튼으로 이뤄진다.
//! 툴팁의 단축키 표기는 dock 항목 순서에서 나온 `Mod+{n}`을 지금 단축키 설정으로 표시한 값이다.

use gpui_kit::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_domain::i18n::Translator;
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::{ShortcutBindings, ShortcutCommandId};
use kanvibe_domain::shortcuts::notation::format_shortcut_for_display;
use kanvibe_domain::task_detail_dock::{TaskDetailDockItemId, resolve_task_detail_dock_label};

use super::icons::{DetailIcon, detail_icon};
use super::layout_state::DockEntry;
use crate::components::spinner::spinner_ring;
use crate::components::tooltip::text_tooltip;
use crate::components::{box_shadows, fade};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing};

/// `w-12`
pub const DOCK_WIDTH: f32 = 48.0;
const ICON_SIZE: f32 = 17.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DockLayout {
    Standard,
    MacWindowed,
    MacFullscreen,
}

/// dock이 그리는 데 필요한 값
pub struct DockModel<'a> {
    pub entries: &'a [DockEntry],
    pub is_usage_active: bool,
    pub bindings: &'a ShortcutBindings,
    pub platform: ShortcutPlatform,
    pub translator: &'a Translator,
    pub layout: DockLayout,
    /// 기다리는 자리의 고리를 돌릴지(QA 재생은 멈춘다)
    pub is_spinner_animated: bool,
}

/// 눌렀을 때 화면이 할 일
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockAction {
    BackToBoard,
    Activate(u8),
    ToggleUsage,
}

pub fn dock_icon_kind(id: TaskDetailDockItemId) -> DetailIcon {
    match id {
        TaskDetailDockItemId::Overview => DetailIcon::InformationCircle,
        TaskDetailDockItemId::Status => DetailIcon::AntennaSignal,
        TaskDetailDockItemId::Chat => DetailIcon::Chatting,
        TaskDetailDockItemId::PullRequest => DetailIcon::PullRequest,
        TaskDetailDockItemId::LiveSessions => DetailIcon::Activity,
        TaskDetailDockItemId::Vscode => DetailIcon::SourceCode,
    }
}

/// 툴팁 문구 `라벨 (단축키)`
pub fn dock_entry_title(entry: &DockEntry, model: &DockModel<'_>) -> String {
    let label = resolve_task_detail_dock_label(|key| model.translator.translate(key), entry.id);
    match ShortcutCommandId::task_detail_dock(entry.shortcut_position) {
        Some(command) => {
            let shortcut =
                format_shortcut_for_display(model.bindings.shortcut(command), model.platform);
            format!("{label} ({shortcut})")
        }
        None => label,
    }
}

pub fn render_dock(
    theme: &ThemeTokens,
    model: &DockModel<'_>,
    on_action: impl Fn(DockAction, &mut Window, &mut App) + Clone + 'static,
) -> gpui_kit::Div {
    let usage_title = format!(
        "{} ({})",
        model.translator.translate("aiUsage.title"),
        format_shortcut_for_display(
            model.bindings.shortcut(ShortcutCommandId::TaskDetailUsage),
            model.platform
        )
    );
    let mut aside = div()
        .absolute()
        .top(spacing(3.0))
        .bottom(spacing(3.0))
        .left(spacing(3.0))
        .w(px(DOCK_WIDTH))
        .flex()
        .flex_col()
        .items_center()
        .rounded(radius::LG)
        .border_1()
        .border_color(theme.border.default)
        .bg(fade(theme.background.surface, 0.95))
        .shadow(box_shadows(&theme.shadow.sm))
        .p(spacing(1.5));
    if model.layout == DockLayout::MacFullscreen {
        aside = aside.pt(spacing(10.0));
    }
    let back_label = model.translator.translate("backToBoard");
    let back = dock_button(
        theme,
        "dock-back",
        DockButtonLook::Plain,
        &back_label,
        back_label.clone(),
    )
    .on_click(click(on_action.clone(), DockAction::BackToBoard))
    .child(detail_icon(
        DetailIcon::BackChevron,
        theme.text.muted,
        px(ICON_SIZE),
    ));
    let entries = model
        .entries
        .iter()
        .map(|entry| render_dock_entry(theme, entry, model, on_action.clone()));
    let usage = render_usage_button(theme, model, usage_title, on_action.clone());

    if model.layout == DockLayout::MacWindowed {
        // 창 루트가 신호등 자리를 확보한다. 높이가 부족하면 버튼 사이 여백부터 줄인다.
        let gap = |steps| div().h(spacing(steps)).min_h_0();
        aside
            .child(back.flex_shrink_0())
            .child(gap(2.0))
            .children(entries.flat_map(|entry| {
                [
                    entry.flex_shrink_0().into_any_element(),
                    gap(1.0).into_any_element(),
                ]
            }))
            .child(usage.flex_shrink_0().mt_auto())
    } else {
        aside
            .child(back.mb(spacing(2.0)))
            .children(entries.map(|entry| entry.mb(spacing(1.0))))
            .child(div().mt_auto())
            .child(usage)
    }
}

fn click(
    on_action: impl Fn(DockAction, &mut Window, &mut App) + 'static,
    action: DockAction,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| on_action(action, window, cx)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DockButtonLook {
    Plain,
    Active,
    PullRequestLink,
}

/// `rounded-md p-2`, 활성이면 `bg-brand-subtle`. PR 링크는 `h-8 w-8 border border-tag-pr-text/30 bg-tag-pr-bg`
fn dock_button(
    theme: &ThemeTokens,
    id: &'static str,
    look: DockButtonLook,
    label: &str,
    title: String,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover_background = theme.background.page;
    let base = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::MD)
        .cursor_pointer()
        .tooltip(text_tooltip(title))
        .child(qa_target_layer(QaTargetDescription {
            // PR 링크는 TS에서 `<a href>`였다
            role: match look {
                DockButtonLook::PullRequestLink => "link",
                _ => "button",
            },
            name: label.to_string().into(),
            text: String::new().into(),
        }));
    match look {
        DockButtonLook::Plain => base
            .p(spacing(2.0))
            .hover(move |style| style.bg(hover_background)),
        DockButtonLook::Active => base.p(spacing(2.0)).bg(theme.brand.subtle),
        DockButtonLook::PullRequestLink => base
            .size(spacing(8.0))
            .border_1()
            .border_color(fade(theme.tag.pull_request.text, 0.3))
            .bg(theme.tag.pull_request.background),
    }
}

/// 외부 명령을 기다리는 자리는 아이콘 대신 도는 고리(`h-[17px] w-[17px] … motion-safe:animate-spin`)를 보인다
fn render_dock_entry(
    theme: &ThemeTokens,
    entry: &DockEntry,
    model: &DockModel<'_>,
    on_action: impl Fn(DockAction, &mut Window, &mut App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label = resolve_task_detail_dock_label(|key| model.translator.translate(key), entry.id);
    let look = match (entry.href.is_some(), entry.is_active) {
        (true, _) => DockButtonLook::PullRequestLink,
        (false, true) => DockButtonLook::Active,
        (false, false) => DockButtonLook::Plain,
    };
    let color: Rgba = match look {
        DockButtonLook::PullRequestLink => theme.tag.pull_request.text,
        DockButtonLook::Active => theme.text.brand,
        DockButtonLook::Plain => theme.text.muted,
    };
    let content: AnyElement = match entry.is_busy {
        true => div()
            .size(px(ICON_SIZE))
            .child(spinner_ring(color, model.is_spinner_animated))
            .into_any_element(),
        false => detail_icon(dock_icon_kind(entry.id), color, px(ICON_SIZE)).into_any_element(),
    };
    let title = dock_entry_title(entry, model);
    dock_button(theme, dock_element_id(entry.id), look, &label, title)
        .on_click(click(
            on_action,
            DockAction::Activate(entry.shortcut_position),
        ))
        .child(content)
}

fn dock_element_id(id: TaskDetailDockItemId) -> &'static str {
    match id {
        TaskDetailDockItemId::Overview => "dock-overview",
        TaskDetailDockItemId::Status => "dock-status",
        TaskDetailDockItemId::Chat => "dock-chat",
        TaskDetailDockItemId::PullRequest => "dock-pull-request",
        TaskDetailDockItemId::LiveSessions => "dock-live-sessions",
        TaskDetailDockItemId::Vscode => "dock-vscode",
    }
}

fn render_usage_button(
    theme: &ThemeTokens,
    model: &DockModel<'_>,
    title: String,
    on_action: impl Fn(DockAction, &mut Window, &mut App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label = model.translator.translate("aiUsage.title");
    let (look, color) = match model.is_usage_active {
        true => (DockButtonLook::Active, theme.text.brand),
        false => (DockButtonLook::Plain, theme.text.muted),
    };
    dock_button(theme, "dock-usage", look, &label, title)
        .on_click(click(on_action, DockAction::ToggleUsage))
        .child(detail_icon(
            DetailIcon::ChartHistogram,
            color,
            px(ICON_SIZE),
        ))
}

/// 상태 패널 제목(`상태 변경 · Hooks 상태`). dock 라벨과 같은 문구다
pub fn status_panel_label(translator: &Translator) -> String {
    resolve_task_detail_dock_label(
        |key| translator.translate(key),
        TaskDetailDockItemId::Status,
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::base::TextSelectionLayer;
    use gpui_kit::{
        AppContext, Bounds, Context, Modifiers, Render, TestAppContext, VisualTestContext,
        WindowBounds, WindowOptions, gpui, point, size,
    };
    use kanvibe_domain::i18n::Locale;

    use super::*;
    use crate::qa::targets::{DescribedTarget, QaTargetRegistry, TargetQuery};
    use crate::theme::ThemeMode;
    use crate::views::task_detail::layout_state::{DockBusyState, LayoutState};

    struct WindowedMacDock {
        pr_url: Option<&'static str>,
        usage_clicks: Rc<Cell<usize>>,
    }

    impl Render for WindowedMacDock {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            cx.global_mut::<QaTargetRegistry>()
                .begin_frame(window.window_handle().window_id());
            let entries =
                LayoutState::default().dock_entries(true, self.pr_url, DockBusyState::default());
            let usage_clicks = self.usage_clicks.clone();
            let dock = render_dock(
                &ThemeTokens::for_mode(ThemeMode::Dark),
                &DockModel {
                    entries: &entries,
                    is_usage_active: false,
                    bindings: &ShortcutBindings::defaults(),
                    platform: ShortcutPlatform::Mac,
                    translator: &Translator::new(Locale::En, "taskDetail"),
                    layout: DockLayout::MacWindowed,
                    is_spinner_animated: false,
                },
                move |action, _, _| {
                    if action == DockAction::ToggleUsage {
                        usage_clicks.set(usage_clicks.get() + 1);
                    }
                },
            )
            .debug_selector(|| "task-detail-dock".into());
            div()
                .size_full()
                .pt(px(32.0))
                .child(TextSelectionLayer)
                .child(
                    div().size_full().child(
                        div()
                            .relative()
                            .size_full()
                            .overflow_hidden()
                            .p(spacing(3.0))
                            .child(dock)
                            .child(
                                div()
                                    .ml(px(super::super::MAIN_LEFT_MARGIN))
                                    .h_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col(),
                            ),
                    ),
                )
        }
    }

    fn assert_usage_hitbox(cx: &mut TestAppContext, pr_url: Option<&'static str>) {
        let viewport = Bounds::new(point(px(0.0), px(0.0)), size(px(900.0), px(350.0)));
        let usage_clicks = Rc::new(Cell::new(0));
        let (window, _) = cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(QaTargetRegistry::default());
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(viewport)),
                    ..Default::default()
                },
                cx,
                |_, cx| {
                    cx.new(|_| WindowedMacDock {
                        pr_url,
                        usage_clicks: usage_clicks.clone(),
                    })
                },
            )
            .unwrap()
        });
        let mut cx = VisualTestContext::from_window(window, cx);
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let query = TargetQuery::Described(DescribedTarget {
            role: Some("button".into()),
            name: Some(Translator::new(Locale::En, "taskDetail").translate("aiUsage.title")),
            exact: Some(true),
            ..Default::default()
        });
        let target = cx.update(|window, cx| {
            assert_eq!(window.viewport_size(), viewport.size);
            cx.global::<QaTargetRegistry>()
                .find_hit(window.window_handle().window_id(), &query)
                .expect("Usage button")
        });

        eprintln!(
            "PR link={}: Usage bounds {:?}, clip {:?}, dock {:?}",
            pr_url.is_some(),
            target.bounds,
            target.clip_bounds,
            cx.debug_bounds("task-detail-dock")
        );
        assert_eq!(target.bounds.size, size(px(33.0), px(33.0)));
        assert_eq!(
            target
                .bounds
                .intersect(&target.clip_bounds)
                .intersect(&viewport),
            target.bounds,
            "Usage button must fit entirely in the viewport and its content mask"
        );
        for click_position in [
            target.bounds.center(),
            target.bounds.origin + point(px(1.0), px(1.0)),
            target.bounds.bottom_right() - point(px(1.0), px(1.0)),
        ] {
            cx.simulate_click(click_position, Modifiers::none());
        }
        assert_eq!(usage_clicks.get(), 3);
    }

    #[gpui::test]
    fn windowed_mac_usage_hitbox_at_350_without_pr(cx: &mut TestAppContext) {
        assert_usage_hitbox(cx, None);
    }

    #[gpui::test]
    fn windowed_mac_usage_hitbox_at_350_with_pr(cx: &mut TestAppContext) {
        assert_usage_hitbox(cx, Some("https://example.com/pull/1"));
    }
}
