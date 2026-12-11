//! 목록을 고르는 팝업(커맨드 팔레트·작업 빠른 검색·프로젝트 필터·알림 센터)이 함께 쓰는 틀.
//! 제목줄과 닫기 아이콘 버튼은 작업 정렬 대화상자와 같은 모양이고, 고른 행은 brand 배경과 왼쪽 막대로,
//! 마우스가 올라간 행은 회색으로 따로 보인다. 안내 줄은 번역 문구를 "키 설명" 묶음으로 나눠 키를 칩으로 그린다.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::components::TailwindText;
use crate::fonts::MONO_FAMILY;
use crate::qa::targets::{qa_button_layer, qa_text_layer};
use crate::theme::{ThemeTokens, radius};
use crate::views::board::icons::{BoardIcon, board_icon};

/// 제목줄 높이(작업 정렬 대화상자와 같다)
const HEADER_HEIGHT: f32 = 57.0;
/// 닫기·설정 아이콘 버튼 한 변
const ICON_BUTTON_SIZE: f32 = 32.0;
/// 검색칸 높이(작은 팝오버는 `COMPACT_SEARCH_HEIGHT`)
const SEARCH_HEIGHT: f32 = 36.0;
const COMPACT_SEARCH_HEIGHT: f32 = 32.0;
/// 안내 줄 높이
const FOOTER_HEIGHT: f32 = 36.0;
/// 고른 행 왼쪽 막대의 폭과 위아래 들임
const SELECTION_BAR_WIDTH: f32 = 3.0;
const SELECTION_BAR_INSET: f32 = 7.0;
/// 안내 문구에서 "키 설명" 묶음을 가르는 글자
const HINT_GROUP_SEPARATOR: &str = " · ";
/// 고른 행 오른쪽 칩이 보여 주는 실행 키
pub const ENTER_KEY_SYMBOL: &str = "↵";

/// 57px 제목줄: 제목(16px 굵게)과 보조 줄, 오른쪽에 `actions`와 닫기 아이콘 버튼
pub fn popup_header(
    theme: &ThemeTokens,
    title: String,
    subtitle: Option<String>,
    actions: Vec<AnyElement>,
    close: Stateful<Div>,
) -> Div {
    let title_block = div()
        .relative()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(22.))
                .css_weight(700)
                .text_color(theme.text.primary)
                .truncate()
                .child(title.clone()),
        )
        .children(subtitle.map(|subtitle| {
            div()
                .text_scale(crate::theme::text_scale::XS)
                .text_color(theme.text.muted)
                .child(subtitle)
        }))
        .child(qa_text_layer("heading", &title));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(HEADER_HEIGHT))
        .pl(px(17.))
        .pr(px(12.))
        .border_b_1()
        .border_color(theme.border.default)
        .child(title_block)
        .children(actions)
        .child(close)
}

/// 32px 아이콘 버튼. 마우스를 올리면 바탕색으로 칠하고, `label`이 QA·접근성 이름이 된다
pub fn popup_icon_button(
    theme: &ThemeTokens,
    id: impl Into<ElementId>,
    icon: impl IntoElement,
    label: &str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_background = theme.background.page;
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(ICON_BUTTON_SIZE))
        .rounded(radius::LG)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background))
        .on_click(on_click)
        .child(icon)
        .child(qa_button_layer(label, ""))
}

/// 제목줄 오른쪽 닫기 버튼
pub fn popup_close_button(
    theme: &ThemeTokens,
    id: impl Into<ElementId>,
    label: &str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let icon = board_icon(BoardIcon::Close, theme.text.muted, 16.);
    popup_icon_button(theme, id, icon, label, on_click)
}

/// 검색 아이콘이 앞에 붙은 입력칸 틀. 큰 팝업은 오른쪽에 Esc 칩을 둔다
pub fn popup_search_field(theme: &ThemeTokens, field: impl IntoElement, is_compact: bool) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.brand.primary)
        .bg(theme.background.page)
        .text_scale(crate::theme::text_scale::SM)
        .child(board_icon(BoardIcon::Search, theme.text.muted, 15.))
        .child(div().flex_1().min_w_0().child(field));
    if is_compact {
        frame
            .h(px(COMPACT_SEARCH_HEIGHT))
            .mx(px(8.))
            .mt(px(8.))
            .mb(px(4.))
    } else {
        frame
            .h(px(SEARCH_HEIGHT))
            .mx(px(16.))
            .mt(px(14.))
            .mb(px(6.))
            .child(key_chip(theme, "Esc"))
    }
}

/// 행 목록을 감싸는 안쪽 여백. 행이 패널 가장자리에서 떨어져 둥근 선택 배경이 보인다
pub fn popup_list_padding(list: Stateful<Div>) -> Stateful<Div> {
    list.pt(px(4.)).px(px(6.)).pb(px(6.))
}

/// 고를 수 있는 행의 공통 모양. 고른 행은 brand 배경과 왼쪽 막대, 나머지 행은 마우스를 올리면 회색이 된다
pub fn selectable_row(theme: &ThemeTokens, row: Stateful<Div>, is_selected: bool) -> Stateful<Div> {
    let hover_background = theme.background.page;
    let row = row.relative().rounded(radius::MD).px(px(12.)).py(px(8.));
    if is_selected {
        row.bg(theme.brand.muted).child(
            div()
                .absolute()
                .left_0()
                .top(px(SELECTION_BAR_INSET))
                .bottom(px(SELECTION_BAR_INSET))
                .w(px(SELECTION_BAR_WIDTH))
                .rounded(radius::SM)
                .bg(theme.brand.primary),
        )
    } else {
        row.hover(move |style| style.bg(hover_background))
    }
}

/// 고른 행의 오른쪽 끝에만 보이는 실행 키 칩. 고르지 않은 행에도 자리를 남겨 행 폭이 흔들리지 않는다
pub fn selected_row_key(theme: &ThemeTokens, key: &str, is_selected: bool) -> Div {
    div()
        .ml_auto()
        .flex_none()
        .child(key_chip(theme, key))
        .when(!is_selected, |chip| chip.invisible())
}

/// 키 하나를 그리는 칩(`<kbd>`)
pub fn key_chip(theme: &ThemeTokens, key: &str) -> Div {
    div()
        .flex_none()
        .min_w(px(18.))
        .px(px(5.))
        .rounded(radius::BASE)
        .border_1()
        .border_color(theme.border.strong)
        .bg(theme.button_neutral.base)
        .font_family(MONO_FAMILY)
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(theme.text.inverse)
        .flex()
        .justify_center()
        .child(SharedString::from(key.to_string()))
}

/// 번역된 안내 문구("↑↓ 이동 · Enter 실행")를 (키, 설명) 묶음으로 나눈다. 묶음마다 첫 공백 앞이 키다
pub fn hint_groups(hint: &str) -> Vec<(&str, &str)> {
    hint.split(HINT_GROUP_SEPARATOR)
        .map(|group| group.split_once(' ').unwrap_or((group, "")))
        .collect()
}

/// 패널 아래 36px 안내 줄. 묶음마다 키를 칩으로, 설명을 글자로 그린다
pub fn shortcut_hint_footer(theme: &ThemeTokens, hint: &str) -> Div {
    let groups = hint_groups(hint).into_iter().map(|(key, label)| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(key_chip(theme, key))
            .child(label.to_string())
    });
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(14.))
        .h(px(FOOTER_HEIGHT))
        .px(px(16.))
        .overflow_hidden()
        .border_t_1()
        .border_color(theme.border.default)
        .text_scale(crate::theme::text_scale::XS)
        .text_color(theme.text.muted)
        .children(groups)
        .child(qa_text_layer("note", hint))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_domain::i18n::{Locale, Translator};

    #[test]
    fn a_hint_splits_into_key_and_label_groups() {
        assert_eq!(
            hint_groups("↑↓ 이동 · Enter 실행 · Shift+Enter 새 창"),
            [("↑↓", "이동"), ("Enter", "실행"), ("Shift+Enter", "새 창")]
        );
    }

    #[test]
    fn every_translated_popup_hint_starts_each_group_with_a_key() {
        let hint_keys = [
            ("commandPalette", "hint"),
            ("taskSearch", "hint"),
            ("common", "notificationHint"),
            ("board", "projectFilterHint"),
        ];
        let known_keys = ["↑↓", "Enter", "Shift+Enter", "Space", "Esc"];
        for locale in [Locale::Ko, Locale::En, Locale::Zh] {
            for (namespace, key) in hint_keys {
                let hint = Translator::new(locale, namespace).translate(key);
                for (chip, label) in hint_groups(&hint) {
                    assert!(
                        known_keys.contains(&chip) && !label.is_empty(),
                        "{locale:?} {namespace}.{key}: {hint}"
                    );
                }
            }
        }
    }
}
