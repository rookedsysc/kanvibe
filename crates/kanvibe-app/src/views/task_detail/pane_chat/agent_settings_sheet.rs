//! New chat 탭의 에이전트 설정 팝오버(Paseo의 에이전트 설정 시트). 제목 줄 아래에 모델·사고·Fast·Ultracode·모드
//! 카드가 이어지고, 모델 카드를 누르면 CLI별 모델 페이지(접히는 CLI 카드와 아래 고정 검색창)로 넘어간다.
//! 고른 값은 서비스가 확인한 뒤에야 체크가 옮겨 가고, 대화 중에 바꾼 값은 다음 메시지부터 적용된다.

use gpui_kit::assets::IconName;
use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px, svg,
};
use kanvibe_ai::chat_runtime::agent_settings::{
    ChatAgentCatalog, ChatAgentMode, ChatAgentModel, ChatAgentSettingsState, ChatEffortLevel,
};
use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider};

use super::model_picker::{StatefulDiv, check_icon, fast_switch, status_text};
use super::view::PaneChatView;
use crate::assets::provider_icon_paths;
use crate::components::TailwindText;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

/// 팝오버 너비. 모델 줄에 이름과 설명을 한 줄로 이어 붙이므로 모델 선택 팝오버보다 넓다
pub(super) const AGENT_SETTINGS_WIDTH: f32 = 360.0;

pub struct AgentSettingsSheet {
    target_token: String,
    state: Option<ChatAgentSettingsState>,
    is_busy: bool,
    has_error: bool,
    /// 이 값이 바뀐 뒤 도착한 응답은 버린다
    generation: u64,
    /// 모델 페이지가 열려 있으면 그 페이지의 접힌 CLI와 검색창
    model_page: Option<ModelPage>,
    focus_handle: FocusHandle,
    needs_focus: bool,
}

struct ModelPage {
    collapsed_providers: Vec<ChatProvider>,
    search: Entity<InputState>,
    _search_events: Subscription,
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
            model_page: None,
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

fn provider_icon_path(provider: ChatProvider) -> &'static str {
    match provider {
        ChatProvider::Claude => provider_icon_paths::CLAUDE,
        ChatProvider::Codex => provider_icon_paths::CODEX_MONO,
    }
}

/// 모드 ID별 lucide 방패 아이콘(Paseo와 같은 짝). 모르는 모드는 위험 여부로 고른다
fn mode_icon(mode: &ChatAgentMode) -> IconName {
    match mode.id.as_str() {
        "plan" => IconName::ShieldEllipsis,
        "default" => IconName::Shield,
        "acceptEdits" => IconName::ShieldPlus,
        "auto" => IconName::ShieldCheck,
        _ if mode.is_dangerous => IconName::ShieldOff,
        _ => IconName::Shield,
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

    /// 모델 페이지를 연다. 처음에는 지금 CLI만 펼치고, 검색창은 비어 있다
    fn open_agent_model_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = self.t("agentSearchModels");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let search_events = cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify());
        let Some(sheet) = self.agent_settings_sheet.as_mut() else {
            return;
        };
        let current = sheet.state.as_ref().map(|state| state.provider);
        let collapsed_providers = sheet
            .state
            .iter()
            .flat_map(|state| &state.catalogs)
            .map(|catalog| catalog.provider)
            .filter(|provider| Some(*provider) != current)
            .collect();
        sheet.model_page = Some(ModelPage {
            collapsed_providers,
            search,
            _search_events: search_events,
        });
        cx.notify();
    }

    fn close_agent_model_page(&mut self, cx: &mut Context<Self>) {
        if let Some(sheet) = self.agent_settings_sheet.as_mut() {
            sheet.model_page = None;
            sheet.needs_focus = true;
        }
        cx.notify();
    }

    fn toggle_agent_provider_group(&mut self, provider: ChatProvider, cx: &mut Context<Self>) {
        let Some(page) = self
            .agent_settings_sheet
            .as_mut()
            .and_then(|sheet| sheet.model_page.as_mut())
        else {
            return;
        };
        match page
            .collapsed_providers
            .iter()
            .position(|known| *known == provider)
        {
            Some(index) => {
                page.collapsed_providers.remove(index);
            }
            None => page.collapsed_providers.push(provider),
        }
        cx.notify();
    }

    fn choose_agent_model(
        &mut self,
        choice: ModelChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.agent_settings_sheet.as_mut().and_then(|sheet| {
            sheet.model_page = None;
            sheet.needs_focus = true;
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
        let page = sheet.state.as_ref().and(sheet.model_page.as_ref());
        let title = match page {
            Some(_) => self.t("agentModel"),
            None => self.t("agentSettings"),
        };
        let mut body = div()
            .id("chat-agent-settings-body")
            .min_h_0()
            .flex()
            .flex_col()
            .gap(spacing(3.0))
            .p(spacing(3.0))
            .overflow_y_scroll();
        body = match (sheet.state.as_ref(), page) {
            (None, _) if sheet.has_error => body,
            (None, _) => body.child(status_text(theme, self.t("agentSettingsLoading"))),
            (Some(state), Some(page)) => {
                body.children(self.render_model_page(theme, sheet.is_busy, state, page, cx))
            }
            (Some(state), None) => {
                body.children(self.render_agent_settings_home(theme, sheet.is_busy, state, cx))
            }
        };
        if sheet.has_error {
            body = body.child(self.render_sheet_error(theme, sheet.is_busy, cx));
        }
        let dialog = with_sheet_events(sheet_frame(theme, &sheet.focus_handle), cx)
            .child(self.render_sheet_header(theme, title, page.is_some(), cx))
            .child(body)
            .children(page.map(|page| search_bar(theme, &page.search)));
        Some(dialog.into_any_element())
    }

    /// 홈 페이지 카드: 모델 → 사고 → Fast·Ultracode → 모드, 맨 아래 적용 시점 안내
    fn render_agent_settings_home(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut blocks = vec![
            card(theme)
                .child(self.render_model_row(theme, is_busy, state, cx))
                .into_any_element(),
        ];
        let levels = effort_levels(state);
        if !levels.is_empty() {
            blocks.push(self.render_thinking(theme, is_busy, state, &levels, cx));
        }
        let toggles = self.render_toggles(theme, is_busy, state, cx);
        if !toggles.is_empty() {
            blocks.push(
                card(theme)
                    .children(divided(theme, toggles))
                    .into_any_element(),
            );
        }
        if let Some(catalog) = current_catalog(state).filter(|catalog| !catalog.modes.is_empty()) {
            blocks.push(self.render_modes(theme, is_busy, state, &catalog.modes, cx));
        }
        let note = match is_busy {
            true => self.t("savingModel"),
            false => self.t("agentSettingsAppliesNext"),
        };
        blocks.push(
            div()
                .px(spacing(1.0))
                .text_scale(text_scale::XS)
                .text_color(theme.text.secondary)
                .child(note)
                .into_any_element(),
        );
        blocks
    }

    /// 제목 줄. 모델 페이지에서는 왼쪽에 뒤로 버튼이 붙고, 오른쪽 닫기 버튼은 늘 있다
    fn render_sheet_header(
        &self,
        theme: &ThemeTokens,
        title: String,
        has_back: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let back = has_back.then(|| {
            icon_button(
                theme,
                "chat-agent-settings-back",
                IconName::ArrowLeft,
                self.t("agentBack"),
            )
            .on_click(cx.listener(|view, _, _, cx| view.close_agent_model_page(cx)))
        });
        let close = icon_button(
            theme,
            "chat-agent-settings-close",
            IconName::X,
            self.t("closeModel"),
        )
        .on_click(
            cx.listener(|view, _, window, cx| view.close_agent_settings_sheet(true, window, cx)),
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(spacing(1.0))
            .border_b_1()
            .border_color(theme.border.subtle)
            .pl(spacing(if has_back { 2.0 } else { 4.0 }))
            .pr(spacing(2.0))
            .py(spacing(2.0))
            .children(back)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_scale(text_scale::BASE)
                    .css_weight(600)
                    .child(title),
            )
            .child(close)
            .into_any_element()
    }

    /// 모델 카드. 오른쪽에 지금 CLI 아이콘과 모델 이름을 보이고, 누르면 모델 페이지로 넘어간다
    fn render_model_row(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let model_label = current_model(state)
            .map(|model| model.label.clone())
            .or_else(|| state.settings.model.clone())
            .unwrap_or_else(|| self.t("agentDefaultModel"));
        let title = self.t("agentModel");
        let row = card_row(theme, "chat-agent-model-row".to_string())
            .child(div().flex_1().child(title.clone()))
            .child(provider_icon(theme, state.provider))
            .child(
                div()
                    .min_w_0()
                    .max_w(px(180.0))
                    .truncate()
                    .text_color(theme.text.secondary)
                    .child(model_label.clone()),
            )
            .child(line_icon(IconName::ChevronRight, theme.text.secondary))
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: title.into(),
                text: model_label.into(),
            }));
        match is_busy {
            true => row.opacity(0.5).into_any_element(),
            false => row
                .cursor_pointer()
                .hover(|style| style.bg(theme.background.surface))
                .on_click(cx.listener(|view, _, window, cx| view.open_agent_model_page(window, cx)))
                .into_any_element(),
        }
    }

    /// 모델 페이지. CLI마다 접히는 카드가 이어지고, 검색 중에는 맞는 모델이 없는 CLI를 숨기고 맞는 CLI는 펼친다.
    /// 대화를 시작한 탭은 그 CLI의 모델만 보인다
    fn render_model_page(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        page: &ModelPage,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let query = page.search.read(cx).value().trim().to_lowercase();
        let matches = |label: &str, description: &str| {
            query.is_empty()
                || label.to_lowercase().contains(&query)
                || description.to_lowercase().contains(&query)
        };
        let default_label = self.t("agentDefaultModel");
        let default_description = self.t("agentDefaultModelDescription");
        let mut cards = Vec::new();
        let visible = state
            .catalogs
            .iter()
            .filter(|catalog| state.can_change_provider || catalog.provider == state.provider);
        for catalog in visible {
            let is_current_provider = catalog.provider == state.provider;
            let mut rows = Vec::new();
            for model in &catalog.models {
                if !matches(&model.label, &model.description) {
                    continue;
                }
                let is_checked = is_current_provider
                    && state.settings.model.as_deref() == Some(model.id.as_str());
                let choice = ModelChoice {
                    provider: catalog.provider,
                    model: Some(model.id.clone()),
                };
                rows.push(self.render_model_choice(
                    theme,
                    (model.label.clone(), model.description.clone()),
                    choice,
                    is_checked,
                    is_busy,
                    cx,
                ));
            }
            if matches(&default_label, &default_description) {
                let choice = ModelChoice {
                    provider: catalog.provider,
                    model: None,
                };
                let is_checked = is_current_provider && state.settings.model.is_none();
                rows.push(self.render_model_choice(
                    theme,
                    (default_label.clone(), default_description.clone()),
                    choice,
                    is_checked,
                    is_busy,
                    cx,
                ));
            }
            if !query.is_empty() && rows.is_empty() {
                continue;
            }
            let is_collapsed =
                query.is_empty() && page.collapsed_providers.contains(&catalog.provider);
            let mut group =
                vec![self.render_provider_heading(theme, catalog.provider, is_collapsed, cx)];
            if !is_collapsed {
                group.extend(rows);
            }
            cards.push(
                card(theme)
                    .children(divided(theme, group))
                    .into_any_element(),
            );
        }
        cards
    }

    fn render_provider_heading(
        &self,
        theme: &ThemeTokens,
        provider: ChatProvider,
        is_collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = provider_name(provider);
        let label = self
            .translator
            .translate_with("paneChat.agentProviderModels", &[("provider", name)]);
        let chevron = match is_collapsed {
            true => IconName::ChevronDown,
            false => IconName::ChevronUp,
        };
        card_row(theme, format!("chat-agent-provider-{}", provider.as_str()))
            .child(provider_icon(theme, provider))
            .child(div().flex_1().child(name))
            .child(line_icon(chevron, theme.text.secondary))
            .child(qa_target_layer(QaTargetDescription {
                role: "button",
                name: label.into(),
                text: name.into(),
            }))
            .cursor_pointer()
            .hover(|style| style.bg(theme.background.surface))
            .on_click(
                cx.listener(move |view, _, _, cx| view.toggle_agent_provider_group(provider, cx)),
            )
            .into_any_element()
    }

    /// 모델 한 줄. Paseo처럼 이름 뒤에 설명을 한 줄로 이어 붙이고 넘치면 말줄임한다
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
        let row = card_row(theme, id)
            .child(provider_icon(theme, choice.provider))
            .child(div().flex_none().css_weight(500).child(label.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.text.secondary)
                    .child(description),
            )
            .children(is_checked.then(|| check_icon(theme)))
            .child(qa_target_layer(QaTargetDescription {
                role: "menuitemradio",
                name: label.clone().into(),
                text: label.into(),
            }));
        if is_busy || is_checked {
            return row.into_any_element();
        }
        row.cursor_pointer()
            .hover(|style| style.bg(theme.background.surface))
            .on_click(cx.listener(move |view, _, window, cx| {
                view.choose_agent_model(choice.clone(), window, cx)
            }))
            .into_any_element()
    }

    /// 사고 카드. Paseo처럼 굵은 알약 막대 위에 단계마다 칸이 있고, 칸을 누르면 그 단계로 바꾼다.
    /// 고르지 않았으면 "기본"으로 보이고 손잡이는 CLI 기본 단계(모르면 가운데)에 회색으로 선다
    fn render_thinking(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        levels: &[ChatEffortLevel],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chosen = state.settings.effort.as_deref();
        let position = levels
            .iter()
            .position(|level| Some(level.id.as_str()) == chosen)
            .or_else(|| {
                let fallback =
                    current_model(state).and_then(|model| model.default_effort.as_deref());
                levels
                    .iter()
                    .position(|level| Some(level.id.as_str()) == fallback)
            })
            .unwrap_or(levels.len() / 2);
        let current = match chosen {
            Some(_) => levels[position].label.clone(),
            None => self.t("defaultEffort"),
        };
        let fill = match chosen {
            Some(_) => theme.status.success,
            None => theme.text.muted,
        };
        let mut track = div()
            .id("chat-agent-effort")
            .flex()
            .h(px(EFFORT_TRACK_HEIGHT))
            .rounded(radius::FULL)
            .bg(theme.border.default);
        for (index, level) in levels.iter().enumerate() {
            let cell = effort_cell(theme, index, levels.len(), position, fill, &level.label);
            track = track.child(match is_busy || index == position {
                true => cell.into_any_element(),
                false => {
                    let effort = Some(level.id.clone());
                    cell.cursor_pointer()
                        .on_click(cx.listener(move |view, _, window, cx| {
                            let effort = effort.clone();
                            view.update_agent_settings(
                                |settings| settings.effort = effort,
                                window,
                                cx,
                            )
                        }))
                        .into_any_element()
                }
            });
        }
        let edge_label = |text: &str| {
            div()
                .text_scale(text_scale::XS)
                .text_color(theme.text.secondary)
                .child(text.to_string())
        };
        card(theme)
            .gap(spacing(3.0))
            .p(spacing(3.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(spacing(3.0))
                    .text_scale(text_scale::SM)
                    .child(line_icon(IconName::Brain, theme.text.secondary))
                    .child(div().flex_1().child(self.t("agentThinking")))
                    .child(div().text_color(theme.text.secondary).child(current)),
            )
            .child(track)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(edge_label(&levels[0].label))
                    .child(edge_label(&levels[levels.len() - 1].label)),
            )
            .into_any_element()
    }

    /// Fast·Ultracode 줄. 지금 모델이 받지 않는 스위치는 감추고, 줄 어디를 눌러도 바뀐다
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
                ("chat-agent-fast", IconName::Zap, self.t("agentFast")),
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
                    IconName::Workflow,
                    self.t("agentUltracode"),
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
        (id, icon_name, label): (&'static str, IconName, String),
        is_on: bool,
        is_busy: bool,
        on_toggle: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> AnyElement {
        let switch = fast_switch(theme, id, is_on, label.clone());
        let row = card_row(theme, format!("{id}-row"))
            .child(line_icon(icon_name, theme.text.secondary))
            .child(div().flex_1().child(label));
        match is_busy {
            true => row.child(switch.opacity(0.4)).into_any_element(),
            false => row
                .child(switch)
                .cursor_pointer()
                .hover(|style| style.bg(theme.background.surface))
                .on_click(on_toggle)
                .into_any_element(),
        }
    }

    /// "모드" 제목과 권한 모드 카드. 모드마다 방패 아이콘을 두고, 위험한 모드는 아이콘과 이름을 경고 색으로 그린다
    fn render_modes(
        &self,
        theme: &ThemeTokens,
        is_busy: bool,
        state: &ChatAgentSettingsState,
        modes: &[ChatAgentMode],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut rows = Vec::new();
        for mode in modes {
            let is_checked = state.settings.mode.as_deref() == Some(mode.id.as_str());
            let accent = mode.is_dangerous.then_some(theme.text.warning);
            let row = card_row(theme, format!("chat-agent-mode-{}", mode.id))
                .child(line_icon(
                    mode_icon(mode),
                    accent.unwrap_or(theme.text.secondary),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(accent.unwrap_or(theme.text.primary))
                        .child(mode.label.clone()),
                )
                .children(is_checked.then(|| {
                    super::icons::check_mark(accent.unwrap_or(theme.text.primary), px(16.0))
                }))
                .child(qa_target_layer(QaTargetDescription {
                    role: "menuitemradio",
                    name: mode.label.clone().into(),
                    text: mode.label.clone().into(),
                }));
            if is_busy || is_checked {
                rows.push(row.into_any_element());
                continue;
            }
            let mode_id = mode.id.clone();
            rows.push(
                row.cursor_pointer()
                    .hover(|style| style.bg(theme.background.surface))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        let mode = Some(mode_id.clone());
                        view.update_agent_settings(|settings| settings.mode = mode, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(spacing(2.0))
            .pt(spacing(1.0))
            .child(
                div()
                    .px(spacing(1.0))
                    .text_scale(text_scale::XS)
                    .text_color(theme.text.secondary)
                    .child(self.t("agentMode")),
            )
            .child(card(theme).children(divided(theme, rows)))
            .into_any_element()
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
            .px(spacing(1.0))
            .text_scale(text_scale::XS)
            .text_color(theme.status.error)
            .child(self.t("agentSettingsError"))
            .child(button)
            .into_any_element()
    }
}

const EFFORT_TRACK_HEIGHT: f32 = 28.0;
const EFFORT_KNOB_SIZE: f32 = 22.0;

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

/// 팝오버 틀. 제목 줄과 (모델 페이지의) 검색창은 고정하고 가운데 본문만 스크롤한다
fn sheet_frame(theme: &ThemeTokens, focus_handle: &FocusHandle) -> StatefulDiv {
    div()
        .id("chat-agent-settings")
        .track_focus(focus_handle)
        .relative()
        .flex()
        .flex_col()
        .max_h_full()
        .w_full()
        .overflow_hidden()
        .rounded(radius::XL)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.surface)
        .text_color(theme.text.primary)
        .shadow(crate::components::box_shadows(&theme.shadow.lg))
        .occlude()
}

/// Paseo 시트의 회색 카드(테두리, 둥근 모서리, 페이지 바탕)
fn card(theme: &ThemeTokens) -> gpui_kit::Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .rounded(radius::LG)
        .border_1()
        .border_color(theme.border.subtle)
        .bg(theme.background.page)
        .overflow_hidden()
}

/// 카드 안 한 줄(높이 44 이상)
fn card_row(theme: &ThemeTokens, id: String) -> StatefulDiv {
    div()
        .id(SharedString::from(id))
        .relative()
        .flex()
        .min_h(px(44.0))
        .items_center()
        .gap(spacing(3.0))
        .px(spacing(3.0))
        .text_scale(text_scale::SM)
        .text_color(theme.text.primary)
}

/// 줄 사이에 얇은 구분선을 긋는다
fn divided(theme: &ThemeTokens, rows: Vec<AnyElement>) -> Vec<AnyElement> {
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| match index {
            0 => row,
            _ => div()
                .border_t_1()
                .border_color(theme.border.subtle)
                .child(row)
                .into_any_element(),
        })
        .collect()
}

/// lucide 선 아이콘. GPUI svg는 부모 글자색을 물려받지 않으므로 색을 직접 받는다
fn line_icon(name: IconName, color: Rgba) -> AnyElement {
    svg()
        .path(name.path())
        .size(px(16.0))
        .flex_none()
        .text_color(color)
        .into_any_element()
}

/// CLI 로고를 보조 글자색 한 가지로 그린다(Paseo처럼 회색 아이콘)
fn provider_icon(theme: &ThemeTokens, provider: ChatProvider) -> AnyElement {
    svg()
        .path(provider_icon_path(provider))
        .size(px(14.0))
        .flex_none()
        .text_color(theme.text.secondary)
        .into_any_element()
}

fn icon_button(
    theme: &ThemeTokens,
    id: &'static str,
    name: IconName,
    label: String,
) -> StatefulDiv {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .size(px(32.0))
        .items_center()
        .justify_center()
        .rounded(radius::MD)
        .cursor_pointer()
        .hover(|style| style.bg(theme.background.page))
        .child(line_icon(name, theme.text.secondary))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.into(),
            text: String::new().into(),
        }))
}

/// 모델 페이지 아래 고정 검색창
fn search_bar(theme: &ThemeTokens, search: &Entity<InputState>) -> AnyElement {
    div()
        .flex_none()
        .border_t_1()
        .border_color(theme.border.subtle)
        .p(spacing(3.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(spacing(2.0))
                .rounded(radius::LG)
                .border_1()
                .border_color(theme.border.default)
                .bg(theme.background.page)
                .px(spacing(3.0))
                .py(spacing(1.0))
                .child(line_icon(IconName::Search, theme.text.muted))
                .child(div().flex_1().min_w_0().child(Input::new(search))),
        )
        .into_any_element()
}

/// 사고 막대의 한 칸. 고른 칸까지 채우고(고른 칸은 가운데까지), 고른 칸에는 손잡이, 나머지 칸에는 점을 둔다
fn effort_cell(
    theme: &ThemeTokens,
    index: usize,
    count: usize,
    position: usize,
    fill: Rgba,
    label: &str,
) -> StatefulDiv {
    let mut cell = div()
        .id(SharedString::from(format!("chat-agent-effort-{index}")))
        .relative()
        .flex_1()
        .h_full()
        .flex()
        .items_center()
        .justify_center();
    if index == 0 {
        cell = cell.rounded_l(radius::FULL);
    }
    if index + 1 == count {
        cell = cell.rounded_r(radius::FULL);
    }
    if index < position {
        cell = cell.bg(fill);
    }
    if index == position {
        let half = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(gpui_kit::relative(0.5))
            .bg(fill);
        let half = match index {
            0 => half.rounded_l(radius::FULL),
            _ => half,
        };
        cell = cell.child(half).child(
            div()
                .relative()
                .size(px(EFFORT_KNOB_SIZE))
                .rounded(radius::FULL)
                .border_2()
                .border_color(fill)
                .bg(theme.background.surface),
        );
    } else {
        let dot = match index < position {
            true => theme.background.surface,
            false => theme.text.muted,
        };
        cell = cell.child(div().size(px(7.0)).rounded(radius::FULL).bg(dot));
    }
    cell.child(qa_target_layer(QaTargetDescription {
        role: "button",
        name: label.to_string().into(),
        text: label.to_string().into(),
    }))
}
