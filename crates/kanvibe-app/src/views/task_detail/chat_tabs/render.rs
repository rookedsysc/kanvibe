//! 채팅 탭 줄과 채팅 본문. 탭은 터미널 탭과 같은 크기·색을 쓰고, 아이콘 색으로 CLI를 구분한다.
//! 첫 메시지 전에는 본문 위에 CLI 선택 줄을 두고, 대화가 시작되면 그 CLI에 묶는다.

use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_domain::chat_tabs::{ChatProvider, ChatTab};

use super::controller::ChatTabsController;
use super::registry::AVAILABLE_CHAT_PROVIDERS;
use crate::components::tooltip::text_tooltip;
use crate::components::{TailwindText, focus_ring};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, text_scale};

fn provider_color(theme: &ThemeTokens, provider: ChatProvider) -> Rgba {
    match provider {
        ChatProvider::Claude => theme.agent.claude,
        ChatProvider::Codex => theme.agent.codex,
    }
}

fn provider_name(provider: ChatProvider) -> &'static str {
    match provider {
        ChatProvider::Claude => "Claude",
        ChatProvider::Codex => "Codex",
    }
}

impl Render for ChatTabsController {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let selected = self.selected_tab().map(|tab| tab.id.clone());
        let mut strip = div()
            .id("chat-tab-strip")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(3.0));
        if !self.tabs().is_empty() {
            strip = strip.child(
                div()
                    .flex_none()
                    .w(px(1.0))
                    .h(px(16.0))
                    .mx(px(3.0))
                    .bg(theme.task_tabs().divider),
            );
        }
        for tab in self.tabs().to_vec() {
            let is_selected = selected.as_deref() == Some(tab.id.as_str());
            strip = strip.child(self.render_tab(&theme, &tab, is_selected, cx));
        }
        strip
    }
}

impl ChatTabsController {
    fn render_tab(
        &self,
        theme: &ThemeTokens,
        tab: &ChatTab,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme.task_tabs();
        let translator = self.translator();
        let title = match tab.title.is_empty() {
            true => translator.translate("newChat"),
            false => tab.title.clone(),
        };
        let ring = focus_ring(theme);
        let select_id = tab.id.clone();
        let close_id = tab.id.clone();
        let close_label = translator.translate("close");
        let mut element = div()
            .id(SharedString::from(format!("chat-tab-{}", tab.id)))
            .group("chat-tab")
            .tab_index(0)
            .role(gpui_kit::Role::Tab)
            .aria_selected(is_selected)
            .aria_label(title.clone())
            .focus_visible(move |style| style.shadow(ring))
            .relative()
            .flex()
            .flex_none()
            .h(px(28.0))
            .min_w(px(44.0))
            .max_w(px(200.0))
            .items_center()
            .gap(px(5.0))
            .rounded(px(5.0))
            .pl(px(7.0))
            .pr(px(3.0))
            .text_scale(text_scale::XS)
            .css_weight(if is_selected { 600 } else { 400 })
            .text_color(if is_selected {
                colors.foreground
            } else {
                colors.secondary
            })
            .tooltip(text_tooltip(format!(
                "{title} · {}",
                provider_name(tab.provider)
            )))
            .hover(move |style| style.bg(colors.selected).text_color(colors.foreground))
            .cursor_pointer();
        if is_selected {
            element = element.bg(colors.selected);
        }
        element
            .child(
                gpui_kit::svg()
                    .path(gpui_kit::assets::IconName::Bot.path())
                    .size(px(14.0))
                    .flex_none()
                    .text_color(provider_color(theme, tab.provider)),
            )
            .child(div().min_w_0().truncate().child(title.clone()))
            .child(
                div()
                    .id(SharedString::from(format!("chat-tab-close-{}", tab.id)))
                    .role(gpui_kit::Role::Button)
                    .aria_label(close_label.clone())
                    .relative()
                    .flex_none()
                    .size(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .text_color(colors.secondary)
                    .hover(move |style| style.text_color(colors.foreground))
                    .tooltip(text_tooltip(close_label.clone()))
                    .child("×")
                    .child(qa_target_layer(QaTargetDescription {
                        role: "button",
                        name: format!("{close_label} {title}").into(),
                        text: "×".into(),
                    }))
                    .on_click(cx.listener(move |controller, _, window, cx| {
                        cx.stop_propagation();
                        controller.close_tab(&close_id, window, cx);
                    })),
            )
            .child(qa_target_layer(QaTargetDescription {
                role: "tab",
                name: title.clone().into(),
                text: title.into(),
            }))
            .on_click(cx.listener(move |controller, _, _, cx| controller.select(&select_id, cx)))
            .into_any_element()
    }
}

/// 고른 채팅 탭의 본문. 고른 탭이 없거나 화면이 아직 없으면 `None`이라 작업 상세는 터미널을 그린다
pub fn render_chat_body(
    controller: &Entity<ChatTabsController>,
    theme: &ThemeTokens,
    cx: &App,
) -> Option<AnyElement> {
    let state = controller.read(cx);
    let view = state.selected_view()?;
    let tab = state.selected_tab()?.clone();
    let toolbar = ChatTabsController::is_draft(&tab)
        .then(|| render_provider_toolbar(controller, &tab, theme, state.translator()));
    Some(
        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .children(toolbar)
            .child(div().flex_1().min_h_0().child(view))
            .into_any_element(),
    )
}

/// 첫 메시지 전 CLI 선택 줄. 엔진이 없는 CLI는 이유를 툴팁으로 보이고 막는다
fn render_provider_toolbar(
    controller: &Entity<ChatTabsController>,
    tab: &ChatTab,
    theme: &ThemeTokens,
    translator: kanvibe_domain::i18n::Translator,
) -> AnyElement {
    let colors = theme.task_tabs();
    let mut row = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .px(px(12.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(colors.edge)
        .text_scale(text_scale::XS)
        .text_color(colors.secondary)
        .child(translator.translate("providerLabel"));
    for provider in ChatProvider::ALL {
        let is_current = tab.provider == provider;
        let is_available = AVAILABLE_CHAT_PROVIDERS.contains(&provider);
        let color = provider_color(theme, provider);
        let name = provider_name(provider);
        let mut chip = div()
            .id(SharedString::from(format!(
                "chat-provider-{}",
                provider.as_str()
            )))
            .role(gpui_kit::Role::Button)
            .aria_label(name)
            .aria_selected(is_current)
            .relative()
            .flex()
            .items_center()
            .gap(px(5.0))
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(5.0))
            .border_1()
            .border_color(if is_current {
                theme.brand.primary
            } else {
                colors.edge
            })
            .text_color(if is_current {
                colors.foreground
            } else {
                colors.secondary
            })
            .child(div().size(px(7.0)).rounded_full().bg(color))
            .child(name)
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: name.into(),
                text: name.into(),
            }));
        if !is_available {
            chip = chip
                .opacity(0.5)
                .tooltip(text_tooltip(translator.translate("providerUnavailable")));
        } else if !is_current {
            let controller = controller.clone();
            let tab_id = tab.id.clone();
            chip = chip
                .cursor_pointer()
                .hover(move |style| style.bg(colors.selected))
                .on_click(move |_, _, cx| {
                    controller.update(cx, |controller, cx| {
                        controller.set_provider(&tab_id, provider, cx)
                    });
                });
        }
        row = row.child(chip);
    }
    row.into_any_element()
}
