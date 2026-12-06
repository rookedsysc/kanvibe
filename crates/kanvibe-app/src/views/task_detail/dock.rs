//! 작업 탭과 보드 복귀 버튼을 한 줄에 표시한다.
//! 툴팁의 단축키 표기는 dock 항목 순서에서 나온 `Mod+Alt+{n}`을 지금 단축키 설정으로 표시한 값이다.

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
use crate::components::TailwindText;
use crate::components::spinner::spinner_ring;
use crate::components::tooltip::text_tooltip;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, spacing};

const ICON_SIZE: f32 = 14.0;

/// dock이 그리는 데 필요한 값
pub struct DockModel<'a> {
    pub show_back: bool,
    pub entries: &'a [DockEntry],
    pub bindings: &'a ShortcutBindings,
    pub platform: ShortcutPlatform,
    pub translator: &'a Translator,
    /// 기다리는 자리의 고리를 돌릴지(QA 재생은 멈춘다)
    pub is_spinner_animated: bool,
}

/// 눌렀을 때 화면이 할 일
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockAction {
    BackToBoard,
    Activate(u8),
}

pub fn dock_icon_kind(id: TaskDetailDockItemId) -> DetailIcon {
    match id {
        TaskDetailDockItemId::Overview => DetailIcon::InformationCircle,
        TaskDetailDockItemId::Status => DetailIcon::AntennaSignal,
        TaskDetailDockItemId::Chat => DetailIcon::Chatting,
        TaskDetailDockItemId::PullRequest => DetailIcon::PullRequest,
        TaskDetailDockItemId::LiveSessions => DetailIcon::Activity,
        TaskDetailDockItemId::Terminal => DetailIcon::Terminal,
        TaskDetailDockItemId::Changes => DetailIcon::FileDiff,
        TaskDetailDockItemId::Usage => DetailIcon::ChartHistogram,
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
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let bar = div()
        .id("task-dock-tabs")
        .w_full()
        .h(px(37.0))
        .flex_none()
        .flex()
        .items_center()
        .px(px(8.0))
        .gap(px(1.0))
        .overflow_x_scroll()
        .border_b_1()
        .border_color(theme.task_tabs().divider)
        .bg(theme.task_tabs().background);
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
        theme.task_tabs().muted,
        px(ICON_SIZE),
    ));
    let entries = model
        .entries
        .iter()
        .map(|entry| render_dock_entry(theme, entry, model, on_action.clone()));
    bar.children(model.show_back.then(|| back.flex_none()))
        .children(entries)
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
}

/// 모든 탭은 스크롤 영역 전체 높이를 사용한다.
fn dock_button(
    theme: &ThemeTokens,
    id: &'static str,
    look: DockButtonLook,
    label: &str,
    title: String,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover_background = theme.task_tabs().selected;
    let base = div()
        .id(id)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(px(36.0))
        .px(spacing(2.0))
        .border_b_2()
        .border_color(gpui_kit::transparent_black())
        .css_weight(400)
        .text_size(px(12.0))
        .line_height(px(18.0))
        .cursor_pointer()
        .tooltip(text_tooltip(title))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.to_string().into(),
            text: String::new().into(),
        }));
    match look {
        DockButtonLook::Plain => base.hover(move |style| style.bg(hover_background)),
        DockButtonLook::Active => base.border_color(theme.brand.accent_text),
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
    let (look, color): (_, Rgba) = if entry.is_active {
        (DockButtonLook::Active, theme.task_tabs().foreground)
    } else {
        (DockButtonLook::Plain, theme.task_tabs().muted)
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
        .text_color(color)
        .gap(px(6.0))
        .child(content)
        .child(label)
}

fn dock_element_id(id: TaskDetailDockItemId) -> &'static str {
    match id {
        TaskDetailDockItemId::Overview => "dock-overview",
        TaskDetailDockItemId::Status => "dock-status",
        TaskDetailDockItemId::Chat => "dock-chat",
        TaskDetailDockItemId::PullRequest => "dock-pull-request",
        TaskDetailDockItemId::LiveSessions => "dock-live-sessions",
        TaskDetailDockItemId::Terminal => "dock-terminal",
        TaskDetailDockItemId::Changes => "dock-changes",
        TaskDetailDockItemId::Usage => "dock-usage",
    }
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
            let usage_position = entries.last().unwrap().shortcut_position;
            let dock = render_dock(
                &ThemeTokens::for_mode(ThemeMode::Dark),
                &DockModel {
                    show_back: true,
                    entries: &entries,
                    bindings: &ShortcutBindings::defaults(),
                    platform: ShortcutPlatform::Mac,
                    translator: &Translator::new(Locale::En, "taskDetail"),
                    is_spinner_animated: false,
                },
                move |action, _, _| {
                    if action == DockAction::Activate(usage_position) {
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
                            .child(dock),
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
            name: Some(Translator::new(Locale::En, "taskDetail").translate("dockTabs.usage")),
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
        assert!(target.bounds.size.height >= px(24.0));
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
