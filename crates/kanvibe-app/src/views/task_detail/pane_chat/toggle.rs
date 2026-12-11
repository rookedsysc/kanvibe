//! 터미널과 채팅 pane에서 공통으로 사용하는 상단 헤더와 전환 버튼.

use gpui_kit::{
    AnyElement, App, ClickEvent, Div, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_ai::providers::AiSessionProvider;

use super::super::ai_provider_icon::ai_provider_icon;
use super::super::icons::{DetailIcon, detail_icon};
use super::view::PaneChatView;
use crate::components::focus_ring;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, text_scale};
use crate::views::settings::controls::{make_pressable, native_checkbox_indicator, pressable};

pub(super) struct PaneHeader<'a> {
    pub id: &'a str,
    pub number: usize,
    /// 지금 터미널 탭의 이름. 선택한 pane 헤더 앞에 `탭 ›`으로 붙여 어느 탭 묶음인지 보인다
    pub tab_label: Option<&'a str>,
    /// 사용자가 붙인 pane 이름. 있으면 실행 중인 CLI 이름이나 작업 제목 대신 보인다
    pub name: Option<String>,
    pub title: String,
    pub mode: String,
    pub selected: bool,
    pub provider: Option<AiSessionProvider>,
    pub chat: Option<&'a Entity<PaneChatView>>,
}

pub(super) fn render_pane_header(
    pane: PaneHeader<'_>,
    theme: &ThemeTokens,
    cx: &App,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let colors = theme.task_tabs();
    let number = format!("Pane {}", pane.number);
    let marker = if pane.selected {
        theme.brand.accent_text
    } else {
        colors.muted
    };
    let select_ring = focus_ring(theme);
    let select_label = SharedString::from(format!("{number} · {}", pane.id));
    let is_chat = pane.chat.is_some();
    let display_name = pane.name.clone().unwrap_or_else(|| {
        pane.chat
            .map_or(pane.title.clone(), |view| view.read(cx).header_title())
    });
    let tab_prefix = pane
        .tab_label
        .filter(|_| pane.selected)
        .map(|label| format!("{label} ›"));
    let is_selected = pane.selected;
    let select = div()
        .id(SharedString::from(format!("pane-select-{}", pane.id)))
        .tab_index(0)
        .role(Role::Button)
        .aria_label(select_label.clone())
        .aria_selected(pane.selected)
        .focus_visible(move |style| style.shadow(select_ring))
        .flex()
        .relative()
        .items_center()
        .gap(px(6.))
        .h(px(26.))
        .min_w_0()
        .cursor_pointer()
        .child(
            div()
                .size(px(6.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(marker)
                .bg(if pane.selected { marker } else { colors.face }),
        )
        .children(
            is_chat
                .then_some(pane.provider)
                .flatten()
                .map(|provider| ai_provider_icon(provider, 16.0)),
        )
        .children(
            tab_prefix
                .clone()
                .map(|prefix| div().flex_none().text_color(colors.secondary).child(prefix)),
        )
        .child(div().truncate().child(display_name.clone()))
        .child(
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(colors.muted)
                .child(number.clone()),
        )
        .children(pane.chat.map(|view| {
            div()
                .truncate()
                .text_size(px(11.))
                .text_color(colors.muted)
                .child(view.read(cx).header_subtitle())
        }))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: select_label,
            text: number.into(),
        }))
        .children(tab_prefix.map(|prefix| {
            let heading = format!("{prefix} {display_name}");
            qa_target_layer(QaTargetDescription {
                role: "text",
                name: heading.clone().into(),
                text: heading.into(),
            })
        }))
        .on_click(on_select);
    let mode_label = SharedString::from(format!("{} · {}", pane.mode, pane.id));
    let mode = pane_header_control(
        theme,
        SharedString::from(format!("pane-mode-{}", pane.id)),
        "button",
        mode_label,
        pane.mode.clone(),
    )
    .role(Role::Button)
    .child(detail_icon(
        if is_chat {
            DetailIcon::Terminal
        } else {
            DetailIcon::Chatting
        },
        colors.secondary,
        px(14.),
    ))
    .child(pane.mode);
    let mode = make_pressable(mode, theme, false, on_toggle);
    let mut controls = div().ml_auto().flex().flex_none().gap(px(4.));
    if let Some(chat) = pane.chat {
        controls = controls
            .max_w_full()
            .flex_wrap()
            .justify_end()
            .children(chat_header_controls(chat, pane.id, theme, cx));
    }
    // 선택한 pane 헤더는 탭 바의 지금 탭 상자와 같은 brand 틴트로 칠해 두 자리를 잇는다
    let header = match is_selected {
        true => header_frame(theme).bg(theme.brand.subtle),
        false => header_frame(theme),
    };
    let header = if is_chat {
        chat_header_frame(header)
    } else {
        header.h_full()
    };
    let select = if is_chat {
        select.flex_1().flex_basis(px(140.))
    } else {
        select.h_full()
    };
    header
        .child(select)
        .children((pane.provider.is_some() || is_chat).then(|| controls.child(mode)))
        .into_any_element()
}

/// pane 헤더와 채팅 탭 헤더가 함께 쓰는 줄
fn header_frame(theme: &ThemeTokens) -> Div {
    let colors = theme.task_tabs();
    div()
        .flex()
        .w_full()
        .min_w_0()
        .bg(colors.face)
        .occlude()
        .items_center()
        .px(px(9.))
        .gap(px(4.))
        .border_b_1()
        .border_r_1()
        .border_color(colors.divider)
        .text_size(text_scale::XS.font_size)
        .text_color(colors.foreground)
}

/// 채팅 헤더는 조작이 많아 좁으면 줄을 바꾼다
fn chat_header_frame(header: Div) -> Div {
    header.flex_none().min_h(px(35.)).py(px(4.)).flex_wrap()
}

/// 채팅 탭의 상단 헤더. pane 채팅 헤더와 같은 모양으로 CLI 아이콘·제목·상태와 안내 표시·기록을 둔다.
/// 채팅 탭에는 pane 번호와 터미널 전환이 없다. `leading_controls`는 첫 메시지 전 CLI 선택처럼 탭이 앞에 더하는 조작이다
pub(in super::super) fn render_chat_tab_header(
    chat: &Entity<PaneChatView>,
    tab_id: &str,
    title: String,
    provider: AiSessionProvider,
    leading_controls: Vec<AnyElement>,
    theme: &ThemeTokens,
    cx: &App,
) -> AnyElement {
    let colors = theme.task_tabs();
    let heading = div()
        .flex()
        .flex_1()
        .flex_basis(px(140.))
        .items_center()
        .gap(px(6.))
        .h(px(26.))
        .min_w_0()
        .child(ai_provider_icon(provider, 16.0))
        .child(div().truncate().child(title))
        .child(
            div()
                .truncate()
                .text_size(px(11.))
                .text_color(colors.muted)
                .child(chat.read(cx).header_subtitle()),
        );
    let controls = div()
        .ml_auto()
        .flex()
        .flex_none()
        .max_w_full()
        .flex_wrap()
        .justify_end()
        .gap(px(4.))
        .children(leading_controls)
        .children(chat_header_controls(chat, tab_id, theme, cx));
    chat_header_frame(header_frame(theme))
        .child(heading)
        .child(controls)
        .into_any_element()
}

pub(in super::super) fn pane_header_control(
    theme: &ThemeTokens,
    id: SharedString,
    role: &'static str,
    label: SharedString,
    text: String,
) -> Stateful<Div> {
    let colors = theme.task_tabs();
    pressable(id, role, label.clone(), text)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .whitespace_nowrap()
        .gap(px(4.))
        .h(px(26.))
        .px(px(7.))
        .rounded(radius::SM)
        .border_1()
        .border_color(colors.edge)
        .hover(|style| style.bg(colors.selected))
}

fn chat_header_controls(
    chat: &Entity<PaneChatView>,
    pane_id: &str,
    theme: &ThemeTokens,
    cx: &App,
) -> [Stateful<Div>; 2] {
    let view = chat.read(cx);
    let (is_enabled, is_checked) = view.show_instructions_state(cx);
    let instructions_label = view.t("showInstructions");
    let history_label = view.t("history");
    let instructions = pane_header_control(
        theme,
        format!("pane-chat-show-instructions-{pane_id}").into(),
        "checkbox",
        instructions_label.clone().into(),
        instructions_label.clone(),
    )
    .role(Role::CheckBox)
    .aria_toggled(is_checked.into())
    .child(native_checkbox_indicator(theme, 13.0, is_checked))
    .child(instructions_label);
    let instructions_target = chat.downgrade();
    let instructions = make_pressable(instructions, theme, !is_enabled, move |_, _, cx| {
        let _ = instructions_target.update(cx, |view, cx| view.toggle_show_instructions(cx));
    });

    let history = pane_header_control(
        theme,
        format!("pane-chat-history-{pane_id}").into(),
        "button",
        history_label.clone().into(),
        history_label.clone(),
    )
    .role(Role::Button)
    .child(detail_icon(
        DetailIcon::Clock,
        theme.task_tabs().secondary,
        px(14.),
    ))
    .child(history_label);
    let history_target = chat.downgrade();
    let history = make_pressable(history, theme, false, move |_, _, cx| {
        let _ = history_target.update(cx, |view, cx| view.open_history(cx));
    });

    [instructions, history]
}
