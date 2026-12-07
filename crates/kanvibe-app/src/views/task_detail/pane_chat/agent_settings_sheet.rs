//! New chat 탭의 에이전트 설정 팝오버(Paseo의 에이전트 설정 시트). 모델 줄을 누르면 CLI별 모델 목록이 펼쳐지고,
//! 그 아래에 사고 강도·Fast·Ultracode·권한 모드가 이어진다. 고른 값은 서비스가 확인한 뒤에야 체크가 옮겨 가고,
//! 대화 중에 바꾼 값은 다음 메시지부터 적용된다.

use gpui_kit::{
    AnyElement, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Rgba, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_ai::chat_runtime::agent_settings::{
    ChatAgentCatalog, ChatAgentMode, ChatAgentModel, ChatAgentSettingsState, ChatEffortLevel,
};
use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider};

use super::model_picker::{
    StatefulDiv, check_icon, dialog_frame, effort_segment, fast_switch, model_footer,
    section_heading, status_text,
};
use super::view::PaneChatView;
use crate::components::TailwindText;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

pub struct AgentSettingsSheet {
    target_token: String,
    state: Option<ChatAgentSettingsState>,
    is_busy: bool,
    has_error: bool,
    /// 이 값이 바뀐 뒤 도착한 응답은 버린다
    generation: u64,
    is_model_list_open: bool,
    focus_handle: FocusHandle,
    needs_focus: bool,
}

/// 모델 목록 한 줄을 누르면 바꿀 값. 다른 CLI의 모델이면 CLI도 함께 바꾼다
#[derive(Clone)]
struct ModelChoice {
    provider: ChatProvider,
    model: Option<String>,
}

impl AgentSettingsSheet {
    pub fn new(target_token: String, cx: &mut Context<PaneChatView>) -> Self {
        Self {
            target_token,
            state: None,
            is_busy: false,
            has_error: false,
            generation: 0,
            is_model_list_open: false,
            focus_handle: cx.focus_handle(),
            needs_focus: true,
        }
    }
}

fn provider_name(provider: ChatProvider) -> &'static str {
    match provider {
        ChatProvider::Claude => "Claude",
        ChatProvider::Codex => "Codex",
    }
}

fn provider_color(theme: &ThemeTokens, provider: ChatProvider) -> Rgba {
    match provider {
        ChatProvider::Claude => theme.agent.claude,
        ChatProvider::Codex => theme.agent.codex,
    }
}

fn current_catalog(state: &ChatAgentSettingsState) -> Option<&ChatAgentCatalog> {
    state
        .catalogs
        .iter()
        .find(|catalog| catalog.provider == state.provider)
}

fn current_model(state: &ChatAgentSettingsState) -> Option<&ChatAgentModel> {
    let model = state.settings.model.as_deref()?;
    current_catalog(state)?
        .models
        .iter()
        .find(|candidate| candidate.id == model)
}

/// 고른 모델의 사고 강도 단계. 모델을 고르지 않았으면 CLI 기본 모델을 몰라 목록 모델들이 받는 단계를 모두 보인다
fn effort_levels(state: &ChatAgentSettingsState) -> Vec<ChatEffortLevel> {
    if let Some(model) = current_model(state) {
        return model.effort_levels.clone();
    }
    let mut levels: Vec<ChatEffortLevel> = Vec::new();
    for level in current_catalog(state)
        .into_iter()
        .flat_map(|catalog| &catalog.models)
        .flat_map(|model| &model.effort_levels)
    {
        if !levels.iter().any(|known| known.id == level.id) {
            levels.push(level.clone());
        }
    }
    levels
}

/// Fast·Ultracode를 보일지. 모델을 고르지 않았으면 목록의 어느 모델이든 받으면 보인다
fn supports(state: &ChatAgentSettingsState, is_supported: fn(&ChatAgentModel) -> bool) -> bool {
    match current_model(state) {
        Some(model) => is_supported(model),
        None => {
            current_catalog(state).is_some_and(|catalog| catalog.models.iter().any(is_supported))
        }
    }
}

impl PaneChatView {
    pub(super) fn toggle_agent_settings_sheet(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.agent_settings_sheet.take().is_some() {
            cx.notify();
            return;
        }
        let Some(token) = self
            .session
            .snapshot()
            .and_then(|snapshot| snapshot.target_token.clone())
        else {
            return;
        };
        self.agent_settings_sheet = Some(AgentSettingsSheet::new(token, cx));
        self.load_agent_settings(window, cx);
    }

    /// 열 때와 다시 시도할 때 설정과 선택지를 새로 읽는다
    fn load_agent_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.agent_settings_sheet.as_mut() else {
            return;
        };
        sheet.generation += 1;
        sheet.has_error = false;
        let (generation, token) = (sheet.generation, sheet.target_token.clone());
        let request = self
            .client
            .get_agent_settings(&self.session.task_id, &token, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                view.finish_agent_settings_request(generation, result.ok(), cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// 바꾼 설정을 보내고, 확인된 값을 받으면 모델 버튼 글도 새로 읽는다
    fn change_agent_settings(
        &mut self,
        settings: ChatAgentSettings,
        provider: Option<ChatProvider>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = self
            .agent_settings_sheet
            .as_mut()
            .filter(|sheet| !sheet.is_busy)
        else {
            return;
        };
        sheet.generation += 1;
        sheet.is_busy = true;
        sheet.has_error = false;
        let (generation, token) = (sheet.generation, sheet.target_token.clone());
        let request =
            self.client
                .set_agent_settings(&self.session.task_id, &token, &settings, provider, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |view, window, cx| {
                let is_changed = result.is_ok();
                view.finish_agent_settings_request(generation, result.ok(), cx);
                if is_changed {
                    view.refresh(window, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_agent_settings_request(
        &mut self,
        generation: u64,
        state: Option<ChatAgentSettingsState>,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = self
            .agent_settings_sheet
            .as_mut()
            .filter(|sheet| sheet.generation == generation)
        else {
            return;
        };
        sheet.is_busy = false;
        match state {
            Some(state) => sheet.state = Some(state),
            None => sheet.has_error = true,
        }
        cx.notify();
    }

    /// 팝오버를 닫는다. 키보드로 닫았으면 모델 버튼으로 포커스를 돌린다
    fn close_agent_settings_sheet(
        &mut self,
        should_restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.agent_settings_sheet.take().is_none() {
            return;
        }
        if should_restore_focus {
            window.focus(&self.composer.model_trigger_focus, cx);
        }
        cx.notify();
    }

    fn toggle_agent_model_list(&mut self, cx: &mut Context<Self>) {
        if let Some(sheet) = self.agent_settings_sheet.as_mut() {
            sheet.is_model_list_open = !sheet.is_model_list_open;
            cx.notify();
        }
    }

    fn choose_agent_model(
        &mut self,
        choice: ModelChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.agent_settings_sheet.as_mut().and_then(|sheet| {
            sheet.is_model_list_open = false;
            sheet.state.clone()
        }) else {
            return;
        };
        let is_other_provider = choice.provider != state.provider;
        // 다른 CLI로 바꾸면 그 CLI의 사고 강도·모드가 달라 고른 모델만 남긴다
        let settings = match is_other_provider {
            true => ChatAgentSettings {
                model: choice.model,
                ..ChatAgentSettings::default()
            },
            false => ChatAgentSettings {
                model: choice.model,
                effort: None,
                ..state.settings
            },
        };
        let provider = is_other_provider.then_some(choice.provider);
        self.change_agent_settings(settings, provider, window, cx);
    }

    /// 지금 설정 하나를 고쳐 보낸다
    fn update_agent_settings(
        &mut self,
        update: impl FnOnce(&mut ChatAgentSettings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut settings) = self
            .agent_settings_sheet
            .as_ref()
            .and_then(|sheet| sheet.state.as_ref())
            .map(|state| state.settings.clone())
        else {
            return;
        };
        update(&mut settings);
        self.change_agent_settings(settings, None, window, cx);
    }

    pub(super) fn render_agent_settings_sheet(
        &mut self,
        theme: &ThemeTokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.agent_settings_sheet.as_mut()?;
        if sheet.needs_focus {
            sheet.needs_focus = false;
            window.focus(&sheet.focus_handle, cx);
        }
        let sheet = self.agent_settings_sheet.as_ref()?;
        let body = match sheet.state.as_ref() {
            None if sheet.has_error => Vec::new(),
            None => vec![status_text(theme, self.t("agentSettingsLoading"))],
            Some(state) => self.render_agent_settings_body(theme, sheet, state, cx),
        };
        let footer = match sheet.is_busy {
            true => self.t("savingModel"),
            false => self.t("agentSettingsAppliesNext"),
        };
        let dialog = with_sheet_events(dialog_frame(theme, &sheet.focus_handle), cx)
            .child(self.render_sheet_header(theme, cx))
            .children(body)
            .child(model_footer(theme, footer))
            .children(
                sheet
                    .has_error
                    .then(|| self.render_sheet_error(theme, sheet.is_busy, cx)),
            );
        Some(dialog.into_any_element())
    }

    fn render_agent_settings_body(
        &self,
        theme: &ThemeTokens,
        sheet: &AgentSettingsSheet,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut blocks = vec![self.render_model_row(theme, sheet, state, cx)];
        if sheet.is_model_list_open {
            blocks.push(self.render_model_groups(theme, sheet.is_busy, state, cx));
        }
        let levels = effort_levels(state);
        if !levels.is_empty() {
            blocks.push(self.render_thinking(theme, sheet.is_busy, state, &levels, cx));
        }
        let toggles = self.render_toggles(theme, sheet.is_busy, state, cx);
        blocks.extend(toggles);
        if let Some(catalog) = current_catalog(state).filter(|catalog| !catalog.modes.is_empty()) {
            blocks.push(self.render_modes(theme, sheet.is_busy, state, &catalog.modes, cx));
        }
        blocks
    }

    fn render_sheet_header(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> AnyElement {
        let close_label = self.t("closeModel");
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(spacing(4.0))
            .pb(spacing(1.0))
            .pt(spacing(3.0))
            .child(
                div()
                    .text_scale(text_scale::SM)
                    .css_weight(600)
                    .child(self.t("agentSettings")),
            )
            .child(
                div()
                    .id("chat-agent-settings-close")
                    .relative()
                    .flex()
                    .size(px(32.0))
                    .items_center()
                    .justify_center()
                    .rounded(radius::MD)
                    .text_scale(text_scale::LG)
                    .text_color(theme.text.secondary)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.background.page))
                    .child("×")
                    .child(qa_target_layer(QaTargetDescription {
                        role: "button",
                        name: close_label.into(),
                        text: "×".into(),
                    }))
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.close_agent_settings_sheet(true, window, cx)
                    })),
            )
            .into_any_element()
    }

    /// 모델 줄. 지금 CLI 색 점과 모델 이름을 보이고, 누르면 목록을 펼치거나 접는다
    fn render_model_row(
        &self,
        theme: &ThemeTokens,
        sheet: &AgentSettingsSheet,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let model_label = current_model(state)
            .map(|model| model.label.clone())
            .or_else(|| state.settings.model.clone())
            .unwrap_or_else(|| self.t("agentDefaultModel"));
        let title = self.t("agentModel");
        let chevron = match sheet.is_model_list_open {
            true => "⌃",
            false => "⌄",
        };
        let row = div()
            .id("chat-agent-model-row")
            .relative()
            .mx(spacing(2.0))
            .flex()
            .min_h(px(44.0))
            .items_center()
            .gap(spacing(2.0))
            .rounded(radius::LG)
            .border_1()
            .border_color(theme.border.subtle)
            .bg(theme.background.page)
            .px(spacing(3.0))
            .text_scale(text_scale::SM)
            .child(
                div()
                    .flex_none()
                    .text_color(theme.text.secondary)
                    .child(title.clone()),
            )
            .child(div().flex_1())
            .child(provider_dot(theme, state.provider))
            .child(div().min_w_0().truncate().child(model_label.clone()))
            .child(div().text_color(theme.text.secondary).child(chevron))
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: title.into(),
                text: model_label.into(),
            }));
        match sheet.is_busy {
            true => row.opacity(0.5).into_any_element(),
            false => row
                .cursor_pointer()
                .on_click(cx.listener(|view, _, _, cx| view.toggle_agent_model_list(cx)))
                .into_any_element(),
        }
    }

    /// CLI별 모델 목록. 대화를 시작한 탭은 그 CLI의 목록만 보인다
    fn render_model_groups(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = div()
            .id("chat-agent-model-list")
            .mx(spacing(2.0))
            .mt(spacing(1.0))
            .flex()
            .flex_col()
            .rounded(radius::LG)
            .border_1()
            .border_color(theme.border.subtle);
        let visible = state
            .catalogs
            .iter()
            .filter(|catalog| state.can_change_provider || catalog.provider == state.provider);
        for catalog in visible {
            list = list.child(provider_heading(theme, catalog.provider));
            let is_current_provider = catalog.provider == state.provider;
            let default_choice = ModelChoice {
                provider: catalog.provider,
                model: None,
            };
            let is_default_checked = is_current_provider && state.settings.model.is_none();
            list = list.child(self.render_model_choice(
                theme,
                (
                    self.t("agentDefaultModel"),
                    self.t("agentDefaultModelDescription"),
                ),
                default_choice,
                is_default_checked,
                is_busy,
                cx,
            ));
            for model in &catalog.models {
                let is_checked = is_current_provider
                    && state.settings.model.as_deref() == Some(model.id.as_str());
                let choice = ModelChoice {
                    provider: catalog.provider,
                    model: Some(model.id.clone()),
                };
                list = list.child(self.render_model_choice(
                    theme,
                    (model.label.clone(), model.description.clone()),
                    choice,
                    is_checked,
                    is_busy,
                    cx,
                ));
            }
        }
        list.into_any_element()
    }

    fn render_model_choice(
        &self,
        theme: &ThemeTokens,
        (label, description): (String, String),
        choice: ModelChoice,
        is_checked: bool,
        is_busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = format!(
            "chat-agent-model-{}-{}",
            choice.provider.as_str(),
            choice.model.as_deref().unwrap_or("default")
        );
        let row = labelled_row(theme, id, &label, &description, is_checked, None).child(
            qa_target_layer(QaTargetDescription {
                role: "menuitemradio",
                name: label.clone().into(),
                text: label.into(),
            }),
        );
        if is_busy || is_checked {
            return row.into_any_element();
        }
        row.cursor_pointer()
            .on_click(cx.listener(move |view, _, window, cx| {
                view.choose_agent_model(choice.clone(), window, cx)
            }))
            .into_any_element()
    }

    /// 사고 강도. "기본"은 CLI가 정한 단계로 되돌린다
    fn render_thinking(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        levels: &[ChatEffortLevel],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let default_label = self.t("defaultEffort");
        let mut segments = vec![self.render_thinking_segment(
            theme,
            ("default".to_string(), default_label),
            None,
            state.settings.effort.is_none(),
            is_busy,
            cx,
        )];
        for level in levels {
            let is_selected = state.settings.effort.as_deref() == Some(level.id.as_str());
            segments.push(self.render_thinking_segment(
                theme,
                (level.id.clone(), level.label.clone()),
                Some(level.id.clone()),
                is_selected,
                is_busy,
                cx,
            ));
        }
        div()
            .px(spacing(4.0))
            .pt(spacing(3.0))
            .child(section_heading(theme, self.t("agentThinking")))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(spacing(1.0))
                    .rounded(radius::LG)
                    .bg(theme.background.page)
                    .p(spacing(1.0))
                    .children(segments),
            )
            .into_any_element()
    }

    fn render_thinking_segment(
        &self,
        theme: &ThemeTokens,
        (id, label): (String, String),
        effort: Option<String>,
        is_selected: bool,
        is_busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let segment = effort_segment(theme, &id, &label, is_selected);
        if is_busy || is_selected {
            return segment.into_any_element();
        }
        segment
            .cursor_pointer()
            .on_click(cx.listener(move |view, _, window, cx| {
                let effort = effort.clone();
                view.update_agent_settings(|settings| settings.effort = effort, window, cx)
            }))
            .into_any_element()
    }

    /// Fast·Ultracode 스위치. 지금 모델이 받지 않으면 줄을 감춘다
    fn render_toggles(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        if supports(state, |model| model.supports_fast) {
            let is_on = state.settings.is_fast;
            rows.push(self.render_toggle(
                theme,
                (
                    "chat-agent-fast",
                    self.t("agentFast"),
                    self.t("agentFastDescription"),
                ),
                is_on,
                is_busy,
                cx.listener(move |view, _, window, cx| {
                    view.update_agent_settings(|settings| settings.is_fast = !is_on, window, cx)
                }),
            ));
        }
        if supports(state, |model| model.supports_ultracode) {
            let is_on = state.settings.is_ultracode;
            rows.push(self.render_toggle(
                theme,
                (
                    "chat-agent-ultracode",
                    self.t("agentUltracode"),
                    self.t("agentUltracodeDescription"),
                ),
                is_on,
                is_busy,
                cx.listener(move |view, _, window, cx| {
                    view.update_agent_settings(
                        |settings| settings.is_ultracode = !is_on,
                        window,
                        cx,
                    )
                }),
            ));
        }
        rows
    }

    fn render_toggle(
        &self,
        theme: &ThemeTokens,
        (id, label, description): (&'static str, String, String),
        is_on: bool,
        is_busy: bool,
        on_toggle: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> AnyElement {
        let switch = fast_switch(theme, id, is_on, label.clone());
        let switch = match is_busy {
            true => switch.opacity(0.4),
            false => switch.cursor_pointer().on_click(on_toggle),
        };
        div()
            .flex()
            .items_center()
            .gap(spacing(3.0))
            .px(spacing(4.0))
            .pt(spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_scale(text_scale::SM).child(label))
                    .child(
                        div()
                            .text_scale(text_scale::XS)
                            .text_color(theme.text.secondary)
                            .child(description),
                    ),
            )
            .child(switch)
            .into_any_element()
    }

    /// 권한 모드 목록. 고르지 않았으면 CLI 설정의 기본 모드를 따른다. 위험한 모드는 경고 색으로 그린다
    fn render_modes(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        modes: &[ChatAgentMode],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = div()
            .px(spacing(2.0))
            .pt(spacing(3.0))
            .pb(spacing(2.0))
            .child(
                div()
                    .px(spacing(2.0))
                    .child(section_heading(theme, self.t("agentMode"))),
            );
        for mode in modes {
            let is_checked = state.settings.mode.as_deref() == Some(mode.id.as_str());
            let accent = mode.is_dangerous.then_some(theme.text.warning);
            let row = labelled_row(
                theme,
                format!("chat-agent-mode-{}", mode.id),
                &mode.label,
                &mode.description,
                is_checked,
                accent,
            )
            .child(qa_target_layer(QaTargetDescription {
                role: "menuitemradio",
                name: mode.label.clone().into(),
                text: mode.label.clone().into(),
            }));
            if is_busy || is_checked {
                list = list.child(row);
                continue;
            }
            let mode_id = mode.id.clone();
            list = list.child(row.cursor_pointer().on_click(cx.listener(
                move |view, _, window, cx| {
                    let mode = Some(mode_id.clone());
                    view.update_agent_settings(|settings| settings.mode = mode, window, cx)
                },
            )));
        }
        list.into_any_element()
    }

    fn render_sheet_error(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let retry = self.t("retry");
        let mut button = div()
            .id("chat-agent-settings-retry")
            .relative()
            .rounded(radius::BASE)
            .px(spacing(2.0))
            .text_color(theme.text.primary)
            .child(retry.clone())
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: retry.clone().into(),
                text: retry.into(),
            }));
        if !is_busy {
            button = button
                .cursor_pointer()
                .on_click(cx.listener(|view, _, window, cx| view.load_agent_settings(window, cx)));
        }
        div()
            .flex()
            .items_center()
            .gap(spacing(2.0))
            .px(spacing(4.0))
            .pb(spacing(3.0))
            .text_scale(text_scale::XS)
            .text_color(theme.status.error)
            .child(self.t("agentSettingsError"))
            .child(button)
            .into_any_element()
    }
}

/// Esc로 닫기(모델 버튼으로 포커스를 돌린다), 바깥(모델 버튼 빼고)을 누르면 닫기
fn with_sheet_events(element: StatefulDiv, cx: &mut Context<PaneChatView>) -> StatefulDiv {
    element
        .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                view.close_agent_settings_sheet(true, window, cx);
                cx.stop_propagation();
            }
        }))
        .on_mouse_down_out(
            cx.listener(|view, event: &gpui_kit::MouseDownEvent, window, cx| {
                if !view.composer.is_model_trigger_at(event.position) {
                    view.close_agent_settings_sheet(false, window, cx);
                }
            }),
        )
}

fn provider_dot(theme: &ThemeTokens, provider: ChatProvider) -> AnyElement {
    div()
        .flex_none()
        .size(px(8.0))
        .rounded(radius::FULL)
        .bg(provider_color(theme, provider))
        .into_any_element()
}

fn provider_heading(theme: &ThemeTokens, provider: ChatProvider) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .px(spacing(3.0))
        .pt(spacing(2.0))
        .pb(spacing(1.0))
        .text_scale(text_scale::XS)
        .css_weight(600)
        .text_color(theme.text.secondary)
        .child(provider_dot(theme, provider))
        .child(provider_name(provider))
        .into_any_element()
}

/// 이름과 설명 두 줄에 체크를 붙인 한 줄. `accent`가 있으면 이름을 그 색으로 그린다(위험한 모드)
fn labelled_row(
    theme: &ThemeTokens,
    id: String,
    label: &str,
    description: &str,
    is_checked: bool,
    accent: Option<Rgba>,
) -> StatefulDiv {
    let row = div()
        .id(SharedString::from(id))
        .relative()
        .flex()
        .min_h(px(44.0))
        .w_full()
        .items_center()
        .gap(spacing(3.0))
        .rounded(radius::LG)
        .px(spacing(3.0))
        .py(spacing(1.5))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_scale(text_scale::SM)
                        .text_color(accent.unwrap_or(theme.text.primary))
                        .truncate()
                        .child(label.to_string()),
                )
                .children((!description.is_empty()).then(|| {
                    div()
                        .text_scale(text_scale::XS)
                        .text_color(theme.text.secondary)
                        .truncate()
                        .child(description.to_string())
                })),
        )
        .children(is_checked.then(|| check_icon(theme)));
    match is_checked {
        true => row.bg(theme.brand.subtle),
        false => row.hover(|style| style.bg(theme.background.page)),
    }
}
