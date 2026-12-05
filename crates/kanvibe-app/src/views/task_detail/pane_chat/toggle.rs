//! Pane selection and terminal/chat controls above the live terminal grid.
use super::super::icons::{DetailIcon, detail_icon};
use crate::components::focus_ring;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, text_scale};
use gpui_kit::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

pub(super) struct PaneHeader<'a> {
    pub id: &'a str,
    pub number: usize,
    pub title: String,
    pub mode: String,
    pub selected: bool,
    pub can_switch: bool,
    pub is_chat: bool,
}

pub(super) fn render_pane_header(
    pane: PaneHeader<'_>,
    theme: &ThemeTokens,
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
    let mode_ring = focus_ring(theme);
    let select_label = SharedString::from(format!("{number} · {}", pane.id));
    let mode_label = SharedString::from(format!("{} · {}", pane.mode, pane.id));
    let select = div()
        .id(SharedString::from(format!("pane-select-{}", pane.id)))
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .aria_label(select_label.clone())
        .aria_selected(pane.selected)
        .focus_visible(move |style| style.shadow(select_ring))
        .flex()
        .relative()
        .items_center()
        .gap(px(6.))
        .h_full()
        .cursor_pointer()
        .child(
            div()
                .size(px(6.))
                .rounded_full()
                .border_1()
                .border_color(marker)
                .bg(if pane.selected { marker } else { colors.face }),
        )
        .child(pane.title)
        .child(
            div()
                .text_size(px(11.))
                .text_color(colors.muted)
                .child(number.clone()),
        )
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: select_label,
            text: number.into(),
        }))
        .on_click(on_select);
    let mode = div()
        .id(SharedString::from(format!("pane-mode-{}", pane.id)))
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .aria_label(mode_label.clone())
        .focus_visible(move |style| style.shadow(mode_ring))
        .relative()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(26.))
        .px(px(7.))
        .rounded(radius::SM)
        .border_1()
        .border_color(colors.edge)
        .cursor_pointer()
        .hover(|s| s.bg(colors.selected))
        .child(detail_icon(
            if pane.is_chat {
                DetailIcon::Terminal
            } else {
                DetailIcon::Chatting
            },
            colors.secondary,
            px(14.),
        ))
        .child(pane.mode.clone())
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: mode_label,
            text: pane.mode.into(),
        }))
        .on_click(on_toggle);
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .size_full()
        .bg(colors.face)
        .occlude()
        .items_center()
        .justify_between()
        .px(px(9.))
        .gap(px(4.))
        .border_b_1()
        .border_r_1()
        .border_color(colors.divider)
        .text_size(text_scale::XS.font_size)
        .text_color(colors.foreground)
        .child(select)
        .children(pane.can_switch.then_some(mode))
        .into_any_element()
}
