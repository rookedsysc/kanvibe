//! `/:locale/ai-accounts` AI 계정 화면(TS `AiAccountsRoute`). provider(Claude·Codex·Gemini)별 카드에 계정 행·로그인 상태·
//! 사용량 막대를 보이고, 카드 안에서 계정을 추가하면 이어서 내장 터미널로 로그인 CLI를 띄운다.
//! 목록을 처음 읽지 못하면 "계정 없음" 대신 사유와 재시도를 보인다.

pub mod backend;
pub mod login_terminal;
pub mod model;
pub mod usage_block;

use std::sync::Arc;

use gpui_kit::base::input::InputState;
use gpui_kit::{
    AnyElement, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Subscription, Task, Window, div, px,
};
use kanvibe_ai::accounts::account_service::AiAccountSummary;
use kanvibe_ai::javascript::parse_date_ms;
use kanvibe_ai::usage::types::AiUsageProvider;
use kanvibe_domain::i18n::Translator;

use crate::components::TailwindText;
use crate::qa::prompts::confirm_action;
use crate::services::{AppServices, ServiceResult};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};
use crate::views::ScreenContext;
use crate::views::settings::controls::set_window_title_once;
use crate::views::settings::controls::{
    centered_message, inline_load_error, make_pressable, overflow_scroll_area, pressable,
    scrollbar_color, text_link,
};
use crate::views::settings::service_call::call_service;
use crate::views::settings::text_field::create_text_field;
use backend::{AiAccountsBackend, runtime_backend};
use login_terminal::{AiAccountLoginTerminal, LoginExited};
use model::{AiAccountsModel, UsageRefreshSchedule, provider_index, provider_title};

const CONTENT_MAX_WIDTH: f32 = 920.0;

pub struct AiAccountsView {
    screen: ScreenContext,
    /// 창 제목을 걸었는지(TS `document.title`)
    is_title_set: bool,
    pub model: AiAccountsModel,
    backend: Arc<dyn AiAccountsBackend>,
    /// provider 순서의 계정 이름 입력란. 창이 있어야 만들 수 있어 첫 render에서 만든다
    name_inputs: Option<[Entity<InputState>; 3]>,
    login_terminal: Option<Entity<AiAccountLoginTerminal>>,
    scroll_handle: ScrollHandle,
    usage_schedule: UsageRefreshSchedule,
    _activation_subscription: Option<Subscription>,
    _input_subscriptions: Vec<Subscription>,
    _login_subscription: Option<Subscription>,
    _usage_timer: Option<Task<()>>,
    _requests: Vec<Task<()>>,
}

impl AiAccountsView {
    pub fn new(screen: ScreenContext, cx: &mut Context<Self>) -> Self {
        let backend = runtime_backend(cx);
        Self::with_backend(screen, backend, cx)
    }

    /// 계정 서비스 통로를 정해 연다. 앱은 런타임 통로를, 테스트는 가짜 통로를 넘긴다
    pub fn with_backend(
        screen: ScreenContext,
        backend: Arc<dyn AiAccountsBackend>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            screen,
            is_title_set: false,
            model: AiAccountsModel::default(),
            backend,
            name_inputs: None,
            login_terminal: None,
            scroll_handle: ScrollHandle::new(),
            usage_schedule: UsageRefreshSchedule::default(),
            _activation_subscription: None,
            _input_subscriptions: Vec::new(),
            _login_subscription: None,
            _usage_timer: None,
            _requests: Vec::new(),
        };
        view.load_accounts(cx);
        view.show_cached_usage(cx);
        view
    }

    /// 열려 있는 로그인 터미널
    pub fn login_terminal(&self) -> Option<Entity<AiAccountLoginTerminal>> {
        self.login_terminal.clone()
    }

    fn translator(&self, namespace: &'static str) -> Translator {
        Translator::new(self.screen.route.locale, namespace)
    }

    fn track(&mut self, task: Task<()>) {
        self._requests.retain(|request| !request.is_ready());
        self._requests.push(task);
    }

    pub fn load_accounts(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let request = call_service(cx, "aiAccounts.listAiAccounts", "[]".into(), move || {
            backend.list_ai_accounts()
        });
        self.track(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                this.model
                    .finish_list(result.map_err(|failure| failure.display_message()));
                cx.notify();
            });
        }));
    }

    fn show_cached_usage(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let request = call_service(
            cx,
            "aiUsage.getCachedAiUsageSnapshot",
            "[]".into(),
            move || backend.get_cached_ai_usage_snapshot(),
        );
        self.track(cx.spawn(async move |this, cx| {
            if let Ok(cached) = request.await {
                let _ = this.update(cx, |this, cx| {
                    this.model.usage.show_cached(cached);
                    cx.notify();
                });
            }
        }));
    }
}

/// 사용량 조회(TS `useAiUsage`)
impl AiAccountsView {
    /// 새로고침 버튼과 계정 변경 뒤. 조회 중이면 끝난 뒤 한 번 더 읽는다(사람이 방금 바꾼 상태를 보려는 것이라
    /// 나눠 쓰는 결과로 답하지 않는다)
    pub fn refresh_usage(&mut self, cx: &mut Context<Self>) {
        if self.model.usage.is_refreshing {
            self.usage_schedule.is_refresh_queued = true;
            return;
        }
        self.load_usage_snapshot(false, cx);
    }

    fn load_usage_snapshot(&mut self, can_reuse_recent_snapshot: bool, cx: &mut Context<Self>) {
        if self.model.usage.is_refreshing {
            return;
        }
        self.model.usage.is_refreshing = true;
        self.usage_schedule.is_refresh_queued = false;
        let backend = self.backend.clone();
        let request = call_service(
            cx,
            "aiUsage.getAiUsageSnapshot",
            format!("[{{\"canReuseRecentSnapshot\":{can_reuse_recent_snapshot}}}]"),
            move || backend.get_ai_usage_snapshot(can_reuse_recent_snapshot),
        );
        self.track(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| this.finish_usage_load(result, cx));
        }));
        cx.notify();
    }

    fn finish_usage_load(
        &mut self,
        result: ServiceResult<kanvibe_ai::usage::types::AiUsageSnapshot>,
        cx: &mut Context<Self>,
    ) {
        let now_ms = cx.global::<AppServices>().clock.now_ms();
        self.model
            .usage
            .finish_refresh(result.map_err(|failure| failure.reason));
        let fetched_at_ms = self
            .model
            .usage
            .snapshot
            .as_ref()
            .filter(|_| !self.model.usage.has_failed)
            .and_then(|snapshot| parse_date_ms(&snapshot.fetched_at))
            .map(|fetched_at| fetched_at as i64);
        self.usage_schedule.set_next_due(fetched_at_ms, now_ms);
        if self.usage_schedule.is_refresh_queued {
            self.load_usage_snapshot(false, cx);
        }
        self.schedule_auto_load(cx);
        cx.notify();
    }

    /// 창이 앞에 있는 동안만 다음 자동 조회를 예약한다. 볼 사람이 없는 동안 밀린 조회는 예약 시각이 이미 지나 있어
    /// 창이 돌아오는 순간 바로 나간다
    fn schedule_auto_load(&mut self, cx: &mut Context<Self>) {
        if !self.usage_schedule.is_window_active {
            self._usage_timer = None;
            return;
        }
        let now_ms = cx.global::<AppServices>().clock.now_ms();
        let wait = self.usage_schedule.wait_from(now_ms);
        let timer = cx.background_executor().timer(wait);
        self._usage_timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| this.load_usage_snapshot(true, cx));
        }));
    }

    /// 첫 render에서 창 활성 상태를 따라가기 시작한다(TS `useIsWindowActive`)
    fn watch_window_activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self._activation_subscription.is_some() {
            return;
        }
        self.usage_schedule.is_window_active = window.is_window_active();
        self._activation_subscription =
            Some(cx.observe_window_activation(window, |this, window, cx| {
                this.usage_schedule.is_window_active = window.is_window_active();
                this.schedule_auto_load(cx);
            }));
        self.schedule_auto_load(cx);
    }
}

/// 계정 추가·삭제·로그인
impl AiAccountsView {
    pub fn add_account(
        &mut self,
        provider: AiUsageProvider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = self
            .name_inputs
            .as_ref()
            .map(|inputs| inputs[provider_index(provider)].clone())
        else {
            return;
        };
        let name = input.read(cx).value().trim().to_string();
        self.submit_account_name(provider, name, Some(input), window, cx);
    }

    /// 이름을 받아 계정을 만들고 이어서 로그인 화면을 연다(`input`이 있으면 성공 뒤 비운다)
    pub fn submit_account_name(
        &mut self,
        provider: AiUsageProvider,
        name: String,
        input: Option<Entity<InputState>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if name.is_empty() || !self.model.begin_add(provider) {
            return;
        }
        let backend = self.backend.clone();
        let arguments = serde_json::json!([provider.id(), name]).to_string();
        let account_name = name.clone();
        let request = call_service(cx, "aiAccounts.addAiAccount", arguments, move || {
            backend.add_ai_account(provider, &account_name)
        });
        let window_handle = window.window_handle();
        self.track(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let created = this.model.finish_add(
                        provider,
                        &name,
                        result.map_err(|failure| failure.display_message()),
                    );
                    if let Some(account_root) = created {
                        if let Some(input) = &input {
                            input.update(cx, |input, cx| input.set_value("", window, cx));
                        }
                        this.load_accounts(cx);
                        this.refresh_usage(cx);
                        this.open_login(provider, account_root, window, cx);
                    }
                    cx.notify();
                });
            });
        }));
        cx.notify();
    }

    fn retry_add(
        &mut self,
        provider: AiUsageProvider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let failed_name = self.model.add_states[provider_index(provider)]
            .failure
            .as_ref()
            .map(|(name, _)| name.clone());
        if let Some(name) = failed_name {
            self.submit_account_name(provider, name, None, window, cx);
        }
    }

    pub fn open_login(
        &mut self,
        provider: AiUsageProvider,
        account_root: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.model.open_login(provider, account_root.clone());
        let backend = self.backend.clone();
        let terminal =
            cx.new(|cx| AiAccountLoginTerminal::new(backend, provider, account_root, window, cx));
        self._login_subscription =
            Some(cx.subscribe(&terminal, |this, _, event: &LoginExited, cx| {
                if this.model.finish_login(event.0) {
                    this.after_login_closed(cx);
                }
                cx.notify();
            }));
        self.login_terminal = Some(terminal);
        cx.notify();
    }

    /// 로그인 창을 닫으면 목록과 사용량을 다시 읽는다
    pub fn close_login(&mut self, cx: &mut Context<Self>) {
        self.model.close_login();
        self.after_login_closed(cx);
        cx.notify();
    }

    fn after_login_closed(&mut self, cx: &mut Context<Self>) {
        self.login_terminal = None;
        self._login_subscription = None;
        self.load_accounts(cx);
        self.refresh_usage(cx);
    }

    fn confirm_remove(
        &mut self,
        account: AiAccountSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = self
            .translator("aiAccounts")
            .translate_with("removeConfirm", &[("label", &account.label)]);
        let confirm = confirm_action(&message, None, window, cx);
        self.track(cx.spawn(async move |this, cx| {
            if confirm.await {
                let _ = this.update(cx, |this, cx| this.remove_account(account, cx));
            }
        }));
    }

    /// 한 번에 한 계정만 지운다. 실패하면 그 계정 행에 사유와 재시도를 남긴다
    pub fn remove_account(&mut self, account: AiAccountSummary, cx: &mut Context<Self>) {
        if !self.model.begin_remove(&account) {
            return;
        }
        let backend = self.backend.clone();
        let arguments =
            serde_json::json!([account.provider.id(), account.account_root]).to_string();
        let target = account.clone();
        let request = call_service(cx, "aiAccounts.removeAiAccount", arguments, move || {
            backend.remove_ai_account(target.provider, &target.account_root)
        });
        self.track(cx.spawn(async move |this, cx| {
            let result = request
                .await
                .map(|_| ())
                .map_err(|failure| failure.display_message());
            let _ = this.update(cx, |this, cx| {
                let is_removed = result.is_ok();
                this.model.finish_remove(account, result);
                if is_removed {
                    this.load_accounts(cx);
                    this.refresh_usage(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for AiAccountsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        set_window_title_once(&mut self.is_title_set, "AI Accounts", window);
        self.watch_window_activation(window, cx);
        let theme = *cx.global::<ThemeTokens>();
        if self.model.accounts.is_none() {
            return self.render_first_load(&theme, cx).into_any_element();
        }
        self.ensure_name_inputs(window, cx);
        let is_wide = f32::from(window.viewport_size().width)
            >= crate::views::settings::page::WIDE_LAYOUT_MIN_WIDTH;
        let selected_provider = self.screen.route.search.split('&').find_map(|part| {
            part.strip_prefix("provider=")
                .and_then(AiUsageProvider::parse)
        });
        let page = overflow_scroll_area(
            "ai-accounts-scroll",
            &self.scroll_handle,
            scrollbar_color(&theme),
            self.render_page(&theme, selected_provider, is_wide, cx),
        );
        let mut body = div().size_full().flex().bg(theme.background.page);
        if !is_wide {
            body = body.flex_col();
        }
        if selected_provider.is_none() {
            body = body.child(crate::views::settings::page::render_category_nav(
                &self.translator("settings"),
                "accounts",
                &theme,
                is_wide,
                |view: &mut Self, category, cx| {
                    if category != "accounts" {
                        view.screen.navigator.open_settings_category(category, cx);
                    }
                },
                cx,
            ));
        }
        body.child(div().flex_1().min_w_0().min_h_0().child(page))
            .into_any_element()
    }
}

impl AiAccountsView {
    /// provider 순서의 이름 입력란을 한 번 만든다
    fn ensure_name_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_inputs.is_some() {
            return;
        }
        let placeholder = self
            .translator("aiAccounts")
            .translate("accountNamePlaceholder");
        let inputs: [Entity<InputState>; 3] =
            std::array::from_fn(|_| create_text_field(placeholder.clone(), "", window, cx));
        // "계정 추가"는 이름이 있을 때만 눌리므로 입력이 바뀌면 다시 그린다
        self._input_subscriptions = inputs
            .iter()
            .map(|input| {
                cx.subscribe(input, |_, _, _: &gpui_kit::base::input::InputEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        self.name_inputs = Some(inputs);
    }

    fn render_page(
        &self,
        theme: &ThemeTokens,
        selected_provider: Option<AiUsageProvider>,
        is_wide: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut provider_cards = Vec::new();
        for provider in [
            AiUsageProvider::Codex,
            AiUsageProvider::Claude,
            AiUsageProvider::Gemini,
        ]
        .into_iter()
        .filter(|provider| selected_provider.is_none_or(|selected| selected == *provider))
        {
            provider_cards.push(self.render_provider_card(theme, provider, cx));
        }
        let usage_section = div()
            .flex()
            .flex_col()
            .gap(spacing(3.0))
            .child(self.render_usage_header(theme, selected_provider, cx))
            .children(self.render_usage_failure(theme))
            .children(provider_cards);
        div()
            .w_full()
            .min_h_full()
            .bg(theme.background.page)
            .px(px(if is_wide { 30. } else { 14. }))
            .py(px(14.))
            .child(
                div()
                    .w_full()
                    .max_w(px(CONTENT_MAX_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(spacing(3.0))
                    .children(self.render_refresh_failure(theme, cx))
                    .children(self.render_login_section(theme, cx))
                    .child(usage_section),
            )
    }

    fn render_first_load(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> Div {
        let common = self.translator("common");
        let content: AnyElement = match self.model.load_failure.clone() {
            Some(reason) => inline_load_error(
                theme,
                "ai-accounts-load-retry",
                common.translate_with("loadFailed", &[("reason", &reason)]),
                common.translate("retry"),
                cx.listener(|this, _, _, cx| this.load_accounts(cx)),
            )
            .w_full()
            .max_w(px(448.0))
            .into_any_element(),
            None => div().child("Loading...").into_any_element(),
        };
        centered_message(theme, content).p(spacing(6.0))
    }

    /// 이미 보이던 목록을 다시 읽다 실패하면 목록 위에 사유와 재시도
    fn render_refresh_failure(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> Option<Div> {
        let reason = self.model.load_failure.clone()?;
        let common = self.translator("common");
        Some(inline_load_error(
            theme,
            "ai-accounts-refresh-retry",
            common.translate_with("refreshFailed", &[("reason", &reason)]),
            common.translate("retry"),
            cx.listener(|this, _, _, cx| this.load_accounts(cx)),
        ))
    }

    /// `rounded-xl border bg-bg-surface p-5` 로그인 진행 중 카드
    fn render_login_section(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let terminal = self.login_terminal.clone()?;
        let accounts = self.translator("aiAccounts");
        let failure = self.model.login_exit_code.map(|code| {
            div()
                .mb(spacing(3.0))
                .text_scale(text_scale::XS)
                .text_color(theme.status.error)
                .child(accounts.translate_with("loginFailed", &[("code", &code.to_string())]))
        });
        Some(
            div()
                .rounded(radius::XL)
                .border_1()
                .border_color(theme.border.default)
                .bg(theme.background.surface)
                .p(spacing(5.0))
                .child(self.render_login_heading(theme, cx))
                .child(
                    div()
                        .mb(spacing(3.0))
                        .text_scale(text_scale::XS)
                        .text_color(theme.text.muted)
                        .child(accounts.translate("loginHint")),
                )
                .children(failure)
                .child(terminal),
        )
    }

    /// "로그인 진행 중" 제목과 닫기 버튼
    fn render_login_heading(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> Div {
        let accounts = self.translator("aiAccounts");
        let close = make_pressable(
            outline_text_button(
                theme,
                "ai-account-login-close".into(),
                accounts.translate("closeLogin"),
                text_scale::PX_11,
            ),
            theme,
            false,
            cx.listener(|this, _, _, cx| this.close_login(cx)),
        );
        div()
            .mb(spacing(2.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_scale(text_scale::SM)
                    .css_weight(600)
                    .text_color(theme.text.primary)
                    .child(accounts.translate("loginInProgress")),
            )
            .child(close)
    }

    fn render_usage_header(
        &self,
        theme: &ThemeTokens,
        selected_provider: Option<AiUsageProvider>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let accounts = self.translator("aiAccounts");
        let usage = Translator::new(self.screen.route.locale, "taskDetail.aiUsage");
        let now_ms = cx.global::<AppServices>().clock.now_ms();
        let status = usage_block::usage_status_text(&usage, &self.model.usage, now_ms);
        let refresh = make_pressable(
            outline_text_button(
                theme,
                "ai-usage-refresh".into(),
                usage.translate("refresh"),
                text_scale::XS,
            ),
            theme,
            self.model.usage.is_refreshing,
            cx.listener(|this, _, _, cx| this.refresh_usage(cx)),
        );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(spacing(2.0))
            .child(
                div()
                    .text_scale(text_scale::SM)
                    .css_weight(600)
                    .text_color(theme.text.primary)
                    .child(accounts.translate(if selected_provider.is_some() {
                        "usageSection"
                    } else {
                        "title"
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(spacing(3.0))
                    .children(status.map(|text| {
                        div()
                            .text_scale(text_scale::PX_11)
                            .text_color(theme.text.muted)
                            .child(text)
                    }))
                    .child(refresh)
                    .child(text_link(
                        theme,
                        "ai-accounts-back",
                        accounts.translate("backToSettings"),
                        {
                            let navigator = self.screen.navigator.clone();
                            move |_, _, cx| navigator.open_settings_category("general", cx)
                        },
                    )),
            )
    }

    fn render_usage_failure(&self, theme: &ThemeTokens) -> Option<impl IntoElement> {
        self.model.usage.has_failed.then(|| {
            div()
                .text_scale(text_scale::XS)
                .text_color(theme.status.error)
                .child(
                    Translator::new(self.screen.route.locale, "taskDetail.aiUsage")
                        .translate("snapshotFailed"),
                )
        })
    }

    /// `rounded-xl border bg-bg-surface p-5` provider 카드
    /// 계정 행 목록. 없으면 "등록된 계정이 없습니다."
    fn render_provider_accounts(
        &self,
        theme: &ThemeTokens,
        provider: AiUsageProvider,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let provider_accounts = self.model.accounts_of(provider);
        if provider_accounts.is_empty() {
            return div()
                .text_scale(text_scale::XS)
                .text_color(theme.text.muted)
                .child(self.translator("aiAccounts").translate("noAccounts"))
                .into_any_element();
        }
        let mut rows = Vec::new();
        for account in provider_accounts {
            rows.push(self.render_account_row(theme, account, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(spacing(2.0))
            .children(rows)
            .into_any_element()
    }

    fn render_provider_card(
        &self,
        theme: &ThemeTokens,
        provider: AiUsageProvider,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = self.render_provider_accounts(theme, provider, cx);
        div()
            .relative()
            .child(crate::qa::targets::qa_target_layer(
                crate::qa::targets::QaTargetDescription {
                    role: "region",
                    name: provider_title(provider).into(),
                    text: String::new().into(),
                },
            ))
            .rounded(radius::XL)
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .p(spacing(5.0))
            .child(
                div()
                    .mb(spacing(3.0))
                    .flex()
                    .items_center()
                    .gap(spacing(2.0))
                    .child(usage_block::render_provider_icon(provider))
                    .child(
                        div()
                            .text_scale(text_scale::SM)
                            .css_weight(600)
                            .text_color(theme.text.primary)
                            .child(provider_title(provider)),
                    ),
            )
            .child(body)
            .child(self.render_add_form(theme, provider, cx))
            .into_any_element()
    }
}

mod rows;

/// 테두리만 있는 작은 글자 버튼(`rounded-md border px-2 py-1 text-text-secondary hover:text-text-primary`)
pub(crate) fn outline_text_button(
    theme: &ThemeTokens,
    id: gpui_kit::ElementId,
    label: String,
    scale: crate::theme::TextScale,
) -> gpui_kit::Stateful<Div> {
    let hover = theme.text.primary;
    pressable(id, "button", label.clone(), label.clone())
        .flex_none()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .px(spacing(2.0))
        .py(spacing(1.0))
        .text_scale(scale)
        .text_color(theme.text.secondary)
        .hover(move |style| style.text_color(hover))
        .child(label)
}
