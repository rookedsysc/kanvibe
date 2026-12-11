//! 탭 바의 pane 표시. 지금 탭 상자 안에는 pane 칩과 칩마다 닫기 버튼을, 다른 탭에는 pane 수를 그리고,
//! 탭 위에 마우스를 올리면 그 탭의 분할 미리보기를 띄운다. 칩과 미리보기 칸을 누르면 그 탭·pane으로 옮긴다.
//! pane 이름은 사용자가 붙인 이름이고, 이름이 없으면 탭 안 순서로 `Pane N`이라 부른다(실행 중인 명령은 보이지 않는다).

use std::collections::HashMap;

use gpui_kit::{
    AnyElement, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div, px, relative,
};
use kanvibe_ai::pane_chat::snapshot::PaneChatLayout;
use kanvibe_domain::i18n::Translator;
use kanvibe_terminal::pane_mirror::MirrorPane;

use super::{TerminalTabsController, TerminalTabsEvent};
use crate::components::{TailwindText, box_shadows, focus_ring};
use crate::fonts::MONO_FAMILY;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, text_scale};

/// 탭 하나에 속한 pane. 좌표는 멀티플렉서의 셀 단위다
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabPane {
    pub id: String,
    /// 탭 안에서 1부터 센 순서
    pub number: usize,
    /// 사용자가 붙인 이름. 멀티플렉서가 스스로 붙인 기본 이름이면 `None`이다
    pub name: Option<String>,
    pub left: i64,
    pub top: i64,
    pub width: i64,
    pub height: i64,
}

impl TabPane {
    pub fn label(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("Pane {}", self.number))
    }
}

/// 세션의 모든 탭 pane 목록을 탭별로 묶는다
pub fn group_panes_by_tab(panes: Vec<MirrorPane>) -> HashMap<String, Vec<TabPane>> {
    number_panes_within_tabs(panes.into_iter().map(|pane| {
        let tab_pane = TabPane {
            id: pane.id,
            number: 0,
            name: given_pane_name(pane.title),
            left: pane.left,
            top: pane.top,
            width: pane.width,
            height: pane.height,
        };
        (pane.tab_id, tab_pane)
    }))
}

/// pane 채팅이 읽은 지금 탭의 배치를 탭별로 묶는다. 좌표가 없는 배치는 나뉘지 않은 터미널 하나다
pub fn group_layout_panes_by_tab(layout: &PaneChatLayout) -> HashMap<String, Vec<TabPane>> {
    number_panes_within_tabs(layout.panes.iter().map(|pane| {
        let bounds = pane.bounds.as_ref();
        let tab_pane = TabPane {
            id: pane.id.clone(),
            number: 0,
            name: given_pane_name(pane.title.clone()),
            left: bounds.map_or(0, |bounds| bounds.left),
            top: bounds.map_or(0, |bounds| bounds.top),
            width: bounds.map_or(1, |bounds| bounds.width),
            height: bounds.map_or(1, |bounds| bounds.height),
        };
        (pane.tab_id.clone(), tab_pane)
    }))
}

/// 탭 안 순서대로 1부터 번호를 붙인다
fn number_panes_within_tabs(
    panes: impl IntoIterator<Item = (String, TabPane)>,
) -> HashMap<String, Vec<TabPane>> {
    let mut grouped: HashMap<String, Vec<TabPane>> = HashMap::new();
    for (tab_id, pane) in panes {
        let tab_panes = grouped.entry(tab_id).or_default();
        let number = tab_panes.len() + 1;
        tab_panes.push(TabPane { number, ..pane });
    }
    grouped
}

fn given_pane_name(title: Option<String>) -> Option<String> {
    title
        .map(|title| title.trim().to_owned())
        .filter(|title| !title.is_empty())
}

/// 탭 영역에 대한 pane의 비율 좌표(left, top, width, height). 미리보기와 분할 아이콘이 같은 배치를 줄여 그린다
pub fn pane_fractions(panes: &[TabPane]) -> Vec<(f32, f32, f32, f32)> {
    let columns = panes
        .iter()
        .map(|pane| pane.left + pane.width)
        .max()
        .unwrap_or(0)
        .max(1) as f32;
    let rows = panes
        .iter()
        .map(|pane| pane.top + pane.height)
        .max()
        .unwrap_or(0)
        .max(1) as f32;
    panes
        .iter()
        .map(|pane| {
            (
                pane.left as f32 / columns,
                pane.top as f32 / rows,
                pane.width as f32 / columns,
                pane.height as f32 / rows,
            )
        })
        .collect()
}

/// 지금 탭 상자 안의 pane 칩 줄. 탭 이름보다 한 단계 어두운 홈에 넣어 탭의 일부로 읽히게 한다.
/// 칩을 누르면 그 pane으로 포커스를 옮기고, 칩 안의 닫기는 그 pane만 닫는다
pub(super) struct PaneChips<'a> {
    pub tab_id: &'a str,
    pub panes: &'a [TabPane],
    pub active_pane_id: Option<&'a str>,
    pub closing_pane_id: Option<&'a str>,
    pub translator: &'a Translator,
}

pub(super) fn render_pane_chips(
    theme: &ThemeTokens,
    chips: PaneChips<'_>,
    cx: &mut Context<TerminalTabsController>,
) -> AnyElement {
    let rendered = chips.panes.iter().map(|pane| {
        let is_active = chips.active_pane_id == Some(pane.id.as_str());
        let is_closing = chips.closing_pane_id == Some(pane.id.as_str());
        render_pane_chip(theme, chips.tab_id, pane, is_active, cx).child(render_pane_close_button(
            theme,
            chips.translator,
            pane,
            PaneCloseState {
                is_active,
                is_closing,
            },
            cx,
        ))
    });
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .ml(px(2.0))
        .p(px(2.0))
        .rounded(px(7.0))
        .bg(theme.background.page)
        .children(rendered)
        .into_any_element()
}

fn render_pane_chip(
    theme: &ThemeTokens,
    tab_id: &str,
    pane: &TabPane,
    is_active: bool,
    cx: &mut Context<TerminalTabsController>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let colors = theme.task_tabs();
    let label = pane.label();
    let ring = focus_ring(theme);
    let (tab, pane_id) = (tab_id.to_owned(), pane.id.clone());
    let mut chip = div()
        .id(SharedString::from(format!(
            "terminal-pane-chip-{}",
            pane.id
        )))
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .aria_selected(is_active)
        .aria_label(label.clone())
        .focus_visible(move |style| style.shadow(ring))
        .relative()
        .flex()
        .flex_none()
        .max_w(px(180.0))
        .h(px(22.0))
        .items_center()
        .gap(px(5.0))
        .pl(px(7.0))
        .pr(px(3.0))
        .rounded(px(5.0))
        .text_scale(text_scale::XS)
        // 칩은 굵게 그리는 지금 탭 안에 있어, 굵기를 물려받지 않게 보통 굵기로 둔다
        .css_weight(if is_active { 600 } else { 400 })
        .text_color(colors.secondary)
        .cursor_pointer();
    // 활성 칩은 brand로 채워 어두운 홈 안에서 바로 보이게 하고, 나머지는 마우스를 올릴 때만 밝힌다
    chip = match is_active {
        true => chip.bg(theme.brand.primary).text_color(theme.text.inverse),
        false => {
            let hover_background = theme.border.subtle;
            chip.hover(move |style| style.bg(hover_background).text_color(colors.foreground))
        }
    };
    let number_color = match is_active {
        true => gpui_kit::Rgba {
            a: 0.75,
            ..theme.text.inverse
        },
        false => colors.muted,
    };
    chip.children(
        pane.name
            .is_some()
            .then(|| render_pane_number(pane.number, number_color)),
    )
    .child(div().min_w_0().truncate().child(label.clone()))
    .child(qa_target_layer(QaTargetDescription {
        role: "button",
        name: label.clone().into(),
        text: label.into(),
    }))
    .on_click(cx.listener(move |_, _, _, cx| {
        // 칩은 탭 안에 있다. 탭의 클릭(두 번 누르면 이름 바꾸기)이 같이 돌지 않게 여기서 멈춘다
        cx.stop_propagation();
        cx.emit(TerminalTabsEvent::PaneSelected {
            tab_id: tab.clone(),
            pane_id: pane_id.clone(),
        })
    }))
}

#[derive(Clone, Copy)]
struct PaneCloseState {
    is_active: bool,
    is_closing: bool,
}

/// 칩 안 오른쪽의 pane 닫기. 그 pane에만 속한 것이 보이도록 칩 안에 두고, 마우스를 올리면 닫기 색으로 바뀐다
fn render_pane_close_button(
    theme: &ThemeTokens,
    translator: &Translator,
    pane: &TabPane,
    state: PaneCloseState,
    cx: &mut Context<TerminalTabsController>,
) -> AnyElement {
    let label = translator.translate_with("closeTerminalPane", &[("name", &pane.label())]);
    let glyph = if state.is_closing { "…" } else { "×" };
    let color = match state.is_active {
        true => gpui_kit::Rgba {
            a: 0.85,
            ..theme.text.inverse
        },
        false => theme.text.muted,
    };
    let danger = gpui_kit::Rgba {
        a: 0.28,
        ..theme.status.error
    };
    let inverse = theme.text.inverse;
    let ring = focus_ring(theme);
    let pane_id = pane.id.clone();
    let mut button = div()
        .id(SharedString::from(format!(
            "terminal-pane-close-{}",
            pane.id
        )))
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .focus_visible(move |style| style.shadow(ring))
        .relative()
        .flex()
        .flex_none()
        .size(px(16.0))
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .text_color(color)
        .child(glyph)
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.clone().into(),
            text: glyph.into(),
        }));
    if !state.is_closing {
        button = button
            .cursor_pointer()
            .hover(move |style| style.bg(danger).text_color(inverse))
            .tooltip(crate::components::tooltip::text_tooltip(label))
            .on_click(cx.listener(move |tabs, _, window, cx| {
                // 칩과 탭의 클릭(pane 고르기·이름 바꾸기)이 같이 돌지 않게 여기서 멈춘다
                cx.stop_propagation();
                tabs.close_pane(&pane_id, window, cx);
            }));
    }
    button.into_any_element()
}

fn render_pane_number(number: usize, color: gpui_kit::Rgba) -> impl IntoElement {
    div()
        .flex_none()
        .font_family(MONO_FAMILY)
        .text_color(color)
        .child(number.to_string())
}

/// 탭 위에 올린 마우스가 띄우는 분할 미리보기. 칸을 누르면 그 탭·pane으로 옮긴다
#[derive(Clone)]
pub(super) struct TabPanePreview {
    pub controller: WeakEntity<TerminalTabsController>,
    pub tab_id: String,
    /// 탭 이름과 이동 단축키
    pub title: String,
    pub panes: Vec<TabPane>,
    pub active_pane_id: Option<String>,
}

/// `.hoverable_tooltip()`에 넘기는 생성 함수. 띄울 때마다 새 미리보기 화면을 만든다
pub(super) fn pane_preview_tooltip(
    preview: TabPanePreview,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    move |_, cx| {
        let preview = preview.clone();
        cx.new(|_| preview).into()
    }
}

const PREVIEW_WIDTH: f32 = 300.0;
const PREVIEW_MAP_HEIGHT: f32 = 150.0;
/// 미리보기 칸 사이 틈. 칸마다 안쪽으로 이만큼 줄여 그린다
const PREVIEW_CELL_GAP: f32 = 2.0;

impl Render for TabPanePreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let colors = theme.task_tabs();
        let count = format!("{} panes", self.panes.len());
        let header = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                gpui_kit::svg()
                    .path(gpui_kit::assets::IconName::SquareTerminal.path())
                    .size(px(12.0))
                    .flex_none()
                    .text_color(colors.secondary),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .css_weight(600)
                    .child(self.title.clone()),
            )
            .child(div().flex_none().text_color(colors.muted).child(count));
        let cells: Vec<AnyElement> = self
            .panes
            .iter()
            .zip(pane_fractions(&self.panes))
            .map(|(pane, frame)| self.render_cell(&theme, pane, frame, cx))
            .collect();
        div()
            .w(px(PREVIEW_WIDTH))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(8.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .shadow(box_shadows(&theme.shadow.md))
            .text_scale(text_scale::XS)
            .text_color(theme.text.primary)
            .child(header)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(PREVIEW_MAP_HEIGHT))
                    .rounded(px(6.0))
                    .bg(theme.background.page)
                    .overflow_hidden()
                    .children(cells),
            )
    }
}

impl TabPanePreview {
    fn render_cell(
        &self,
        theme: &ThemeTokens,
        pane: &TabPane,
        (left, top, width, height): (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme.task_tabs();
        let is_active = self.active_pane_id.as_deref() == Some(pane.id.as_str());
        let label = pane.label();
        let controller = self.controller.clone();
        let (tab_id, pane_id) = (self.tab_id.clone(), pane.id.clone());
        let mut cell = div()
            .id(SharedString::from(format!(
                "terminal-pane-preview-{}",
                pane.id
            )))
            .role(gpui_kit::Role::Button)
            .aria_label(label.clone())
            .aria_selected(is_active)
            .size_full()
            .flex()
            .items_start()
            .gap(px(5.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .text_color(colors.secondary)
            .hover(move |style| style.bg(colors.selected).text_color(colors.foreground))
            .cursor_pointer();
        if is_active {
            cell = cell
                .border_color(theme.brand.primary)
                .text_color(colors.foreground);
        }
        let cell = cell
            .children(
                pane.name
                    .is_some()
                    .then(|| render_pane_number(pane.number, colors.muted)),
            )
            .child(div().min_w_0().truncate().child(label.clone()))
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: format!("preview {label}").into(),
                text: label.into(),
            }))
            .on_click(cx.listener(move |_, _, _, cx| {
                let (tab_id, pane_id) = (tab_id.clone(), pane_id.clone());
                let _ = controller.update(cx, |_, cx| {
                    cx.emit(TerminalTabsEvent::PaneSelected { tab_id, pane_id })
                });
            }));
        div()
            .absolute()
            .left(relative(left))
            .top(relative(top))
            .w(relative(width))
            .h(relative(height))
            .p(px(PREVIEW_CELL_GAP))
            .child(cell)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mirror_pane(
        id: &str,
        tab_id: &str,
        left: i64,
        width: i64,
        title: Option<&str>,
    ) -> MirrorPane {
        MirrorPane {
            id: id.into(),
            tab_id: tab_id.into(),
            tab_name: String::new(),
            command: "claude".into(),
            left,
            top: 0,
            width,
            height: 30,
            title: title.map(str::to_owned),
        }
    }

    #[test]
    fn panes_are_numbered_within_their_own_tab_and_named_or_called_pane_n() {
        let grouped = group_panes_by_tab(vec![
            mirror_pane("%1", "@1", 0, 50, None),
            mirror_pane("%2", "@1", 51, 49, Some("work")),
            mirror_pane("%3", "@2", 0, 100, Some("  ")),
        ]);

        let labels = |tab: &str| -> Vec<(usize, String)> {
            grouped[tab]
                .iter()
                .map(|pane| (pane.number, pane.label()))
                .collect()
        };
        assert_eq!(labels("@1"), vec![(1, "Pane 1".into()), (2, "work".into())]);
        assert_eq!(labels("@2"), vec![(1, "Pane 1".into())]);
    }

    #[test]
    fn the_running_command_never_becomes_a_pane_label() {
        let grouped = group_panes_by_tab(vec![mirror_pane("%1", "@1", 0, 100, None)]);

        assert_eq!(grouped["@1"][0].label(), "Pane 1");
    }

    #[test]
    fn fractions_scale_a_side_by_side_split_to_the_tab_area() {
        let grouped = group_panes_by_tab(vec![
            mirror_pane("%1", "@1", 0, 50, None),
            mirror_pane("%2", "@1", 50, 50, None),
        ]);

        assert_eq!(
            pane_fractions(&grouped["@1"]),
            vec![(0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 0.5, 1.0)]
        );
    }

    #[test]
    fn the_current_tab_follows_the_pane_chat_layout_with_names_and_bounds() {
        use kanvibe_ai::pane_chat::snapshot::{PaneChatBounds, PaneChatLayoutPane};
        let pane = |id: &str, left: i64, title: Option<&str>| PaneChatLayoutPane {
            id: id.into(),
            tab_id: "@1".into(),
            provider: None,
            bounds: Some(PaneChatBounds {
                left,
                top: 0,
                width: 50,
                height: 30,
            }),
            title: title.map(str::to_owned),
        };
        let layout = PaneChatLayout {
            active_pane_id: Some("%2".into()),
            panes: vec![pane("%1", 0, None), pane("%2", 50, Some("work"))],
        };

        let grouped = group_layout_panes_by_tab(&layout);

        let labels: Vec<String> = grouped["@1"].iter().map(TabPane::label).collect();
        assert_eq!(labels, vec!["Pane 1", "work"]);
        assert_eq!(pane_fractions(&grouped["@1"])[1], (0.5, 0.0, 0.5, 1.0));
    }
}
