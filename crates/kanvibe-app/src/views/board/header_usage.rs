use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use kanvibe_ai::usage::types::{
    AiUsageAccountResult, AiUsageFailureReason, AiUsageProvider, AiUsageSnapshot, AiUsageStatus,
    AiUsageWindow, AiUsageWindowKind,
};
use kanvibe_domain::i18n::Translator;

use super::BoardView;
use crate::qa::targets::qa_button_layer;
use crate::services::AppServices;
use crate::theme::ThemeTokens;
use crate::views::ai_accounts::{
    UsageSnapshotUpdated,
    backend::runtime_backend,
    model::{AiAccountsModel, UsageRefreshSchedule},
    usage_block::render_provider_icon,
};
use crate::views::settings::service_call::call_service;

#[derive(Default)]
pub(super) struct HeaderUsage {
    model: AiAccountsModel,
    schedule: UsageRefreshSchedule,
    cache: Option<Task<()>>,
    load: Option<Task<()>>,
    timer: Option<Task<()>>,
    activation: Option<Subscription>,
}

impl BoardView {
    pub(super) fn receive_header_usage(&mut self, cx: &mut Context<Self>) {
        let snapshot = cx.global::<UsageSnapshotUpdated>().0.clone();
        self.load_header_usage(Some(snapshot), true, cx);
    }

    pub(super) fn load_header_usage(
        &mut self,
        updated: Option<AiUsageSnapshot>,
        can_reuse_recent_snapshot: bool,
        cx: &mut Context<Self>,
    ) {
        self.header_usage.timer = None;
        self.header_usage.model.usage.is_refreshing = true;
        let backend = runtime_backend(cx);
        let list = call_service(cx, "aiAccounts.listAiAccounts", "[]".into(), move || {
            backend.list_ai_accounts()
        });
        if updated.is_none()
            && self.header_usage.model.usage.snapshot.is_none()
            && self.header_usage.cache.is_none()
        {
            let backend = runtime_backend(cx);
            let request = call_service(
                cx,
                "aiUsage.getCachedAiUsageSnapshot",
                "[]".into(),
                move || backend.get_cached_ai_usage_snapshot(),
            );
            self.header_usage.cache = Some(cx.spawn(async move |this, cx| {
                if let Ok(cached) = request.await {
                    let _ = this.update(cx, |view, cx| {
                        view.header_usage.model.usage.show_cached(cached);
                        cx.notify();
                    });
                }
            }));
        }
        let fresh = match updated {
            Some(snapshot) => Task::ready(Ok(snapshot)),
            None => {
                let backend = runtime_backend(cx);
                call_service(
                    cx,
                    "aiUsage.getAiUsageSnapshot",
                    format!("[{{\"canReuseRecentSnapshot\":{can_reuse_recent_snapshot}}}]"),
                    move || backend.get_ai_usage_snapshot(can_reuse_recent_snapshot),
                )
            }
        };
        self.header_usage.load = Some(cx.spawn(async move |this, cx| {
            let identities = list.await.map_err(|e| e.display_message());
            let _ = this.update(cx, |view, cx| {
                view.header_usage.model.finish_list(identities);
                cx.notify();
            });
            let result = fresh.await.map_err(|e| e.display_message());
            let _ = this.update(cx, |view, cx| {
                let fetched = result
                    .as_ref()
                    .ok()
                    .and_then(|s| kanvibe_ai::javascript::parse_date_ms(&s.fetched_at))
                    .map(|ms| ms as i64);
                view.header_usage.model.usage.finish_refresh(result);
                view.header_usage
                    .schedule
                    .set_next_due(fetched, cx.global::<AppServices>().clock.now_ms());
                view.schedule_header_usage(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn watch_header_usage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.header_usage.activation.is_none() {
            self.header_usage.schedule.is_window_active = window.is_window_active();
            self.header_usage.activation =
                Some(cx.observe_window_activation(window, |view, window, cx| {
                    view.header_usage.schedule.is_window_active = window.is_window_active();
                    view.schedule_header_usage(cx);
                }));
            self.schedule_header_usage(cx);
        }
    }

    fn schedule_header_usage(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.header_usage;
        state.timer = None;
        if state.schedule.is_window_active && !state.model.usage.is_refreshing {
            let delay = state
                .schedule
                .wait_from(cx.global::<AppServices>().clock.now_ms());
            let timer = cx.background_executor().timer(delay);
            state.timer = Some(cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |view, cx| view.load_header_usage(None, true, cx));
            }));
        }
    }

    pub(super) fn render_usage_indicators(
        &self,
        theme: &ThemeTokens,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let labels = Translator::new(self.locale(), "board.headerUsage");
        let window_labels = Translator::new(self.locale(), "taskDetail.aiUsage");
        let period = labels.translate("period");
        let items = [AiUsageProvider::Claude, AiUsageProvider::Codex].map(|provider| {
            let value =
                session_usage_label(&self.header_usage.model, provider, &labels, &window_labels);
            let name = crate::views::ai_accounts::model::provider_title(provider);
            let label = format!("{name} · {value}");
            let ring = crate::components::focus_ring(theme);
            div()
                .id(("header-usage", provider as usize))
                .role(gpui_kit::Role::Button)
                .aria_label(format!("{period} · {label}"))
                .relative()
                .tab_index(0)
                .focus_visible(move |s| s.shadow(ring))
                .flex()
                .items_center()
                .h(px(29.))
                .gap(px(5.))
                .px(px(5.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.screen
                        .navigator
                        .navigate(&format!("/ai-accounts?provider={}", provider.id()), cx)
                }))
                .child(render_provider_icon(provider))
                .children((width >= 640.).then_some(value))
                .child(qa_button_layer(&label, &label))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .pl(px(7.))
            .border_l_1()
            .border_color(theme.border.default)
            .text_size(px(11.))
            .text_color(theme.text.secondary)
            .children((width > 1080.).then_some(period))
            .children(items)
    }
}

// 시안의 5시간 요약은 연결된 계정 중 가장 높은 값이다. 연결된 계정 어디에도 5시간 창이 없으면(5시간 한도가 없는 요금제나
// 최근 5시간 사용이 없는 계정) 설정 화면이 보여 주는 7일 값을 창 이름과 함께 대신 보인다. 계정마다 다른 창을 섞어 비교하지는 않는다.
fn session_usage_label(
    model: &AiAccountsModel,
    provider: AiUsageProvider,
    labels: &Translator,
    window_labels: &Translator,
) -> String {
    if model.load_failure.is_some() {
        return labels.translate("failed");
    }
    let Some(accounts) = &model.accounts else {
        return labels.translate("loading");
    };
    let mut connected = accounts
        .iter()
        .filter(|a| a.provider == provider && !model.requires_login(a))
        .peekable();
    if connected.peek().is_none() {
        return labels.translate("disconnected");
    }
    let mut samples = Vec::new();
    let mut incomplete = model.usage.has_failed;
    for account in connected {
        let Some(sample) = model.usage.usage_for(account) else {
            incomplete = true;
            continue;
        };
        if sample.status != AiUsageStatus::Ok {
            incomplete |= sample.reason != Some(AiUsageFailureReason::EmptyResponse);
        }
        samples.push(sample);
    }
    let session_peak = find_usage_peak(model, &samples, |w| w.kind == AiUsageWindowKind::Session);
    let (peak, window_name) = if session_peak.is_empty() {
        let weekly_peak = find_usage_peak(model, &samples, |w| {
            w.kind == AiUsageWindowKind::Weekly && w.model_name.is_none()
        });
        (weekly_peak, Some(window_labels.translate("weekly")))
    } else {
        (session_peak, None)
    };
    if let Some(value) = peak.current {
        return format_usage_percent(window_name.as_deref(), value);
    }
    if let Some(value) = peak.previous {
        let value = format_usage_percent(window_name.as_deref(), value);
        return labels.translate_with("previous", &[("value", &value)]);
    }
    labels.translate(if model.usage.is_refreshing {
        "loading"
    } else if incomplete {
        "failed"
    } else {
        "noLimit"
    })
}

/// 한 종류 창의 가장 높은 사용률. 이번 조회로 확인한 값과 이전 조회에서 이어 온 값을 나눠 담는다
#[derive(Default)]
struct UsagePeak {
    current: Option<f64>,
    previous: Option<f64>,
}

impl UsagePeak {
    fn is_empty(&self) -> bool {
        self.current.is_none() && self.previous.is_none()
    }
}

fn find_usage_peak(
    model: &AiAccountsModel,
    samples: &[&AiUsageAccountResult],
    is_target_window: impl Fn(&AiUsageWindow) -> bool,
) -> UsagePeak {
    let mut peak = UsagePeak::default();
    for sample in samples {
        let Some(window) = sample
            .windows
            .iter()
            .find(|w| is_target_window(w) && w.used_percent.is_finite())
        else {
            continue;
        };
        let maximum = if sample.status == AiUsageStatus::Ok && !model.usage.has_failed {
            &mut peak.current
        } else {
            &mut peak.previous
        };
        *maximum = Some(maximum.map_or(window.used_percent, |n| n.max(window.used_percent)));
    }
    peak
}

fn format_usage_percent(window_name: Option<&str>, value: f64) -> String {
    let percent = format!("{:.0}%", value.clamp(0., 100.));
    match window_name {
        Some(name) => format!("{name} {percent}"),
        None => percent,
    }
}
