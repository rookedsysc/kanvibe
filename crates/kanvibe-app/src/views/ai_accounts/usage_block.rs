//! 계정 행 안의 사용량 막대와 조회 상태 줄(TS `AiUsagePanel`의 `AccountUsageBlock showIdentity={false}`·`UsageStatusLine`),
//! provider 아이콘(`AiProviderIcon`). 시각은 en-US 표기를 현지 시간대로 읽는다.

use gpui_kit::{Div, Img, ParentElement, Styled, div, img, px};
use kanvibe_ai::javascript::parse_date_ms;
use kanvibe_ai::usage::types::{AiUsageAccountResult, AiUsageFailureReason, AiUsageProvider};
use kanvibe_domain::i18n::Translator;

use crate::assets::provider_icon_paths;
use crate::components::TailwindText;
use crate::locale_format::{format_month_day_time_hm, format_time_hm};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};
use crate::views::ai_accounts::model::UsageState;
use crate::views::settings::local_time::LocalDateTime;
use crate::views::task_detail::usage_cards::render_quota_windows;

/// 오늘이면 `5:00 AM`, 아니면 `1/20, 12:00 AM`(TS `formatResetTime`, en-US). 시스템 locale·현지 시간대로 적는다
pub fn format_reset_time(resets_at: &str, now_ms: i64) -> Option<String> {
    let target = LocalDateTime::from_epoch_ms(parse_date_ms(resets_at)?)?;
    let today = LocalDateTime::from_epoch_ms(now_ms as f64)?;
    let is_today = (target.year, target.month, target.day) == (today.year, today.month, today.day);
    if is_today {
        format_time_hm(target)
    } else {
        format_month_day_time_hm(target)
    }
}

fn reason_key(reason: AiUsageFailureReason) -> String {
    let value = serde_json::to_value(reason).ok();
    value
        .as_ref()
        .and_then(|value| value.as_str())
        .unwrap_or("fetch-failed")
        .to_string()
}

pub fn reset_pass_text(usage: &Translator, count: Option<u64>) -> String {
    match count {
        Some(count) => usage.translate_with("resetPassCount", &[("count", &count.to_string())]),
        None => usage.translate("resetPassUnknown"),
    }
}

pub(crate) fn render_reset_badge(
    theme: &ThemeTokens,
    usage: &Translator,
    count: Option<u64>,
) -> Div {
    div()
        .flex_none()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.page)
        .px(px(8.))
        .py(px(3.))
        .text_scale(text_scale::XS)
        .child(reset_pass_text(usage, count))
}

pub fn render_account_usage(
    theme: &ThemeTokens,
    usage: &Translator,
    result: &AiUsageAccountResult,
    now_ms: i64,
) -> Div {
    let has_windows = !result.windows.is_empty();
    div()
        .children(
            has_windows
                .then(|| render_quota_windows(theme, usage, now_ms, &result.windows).mt(px(12.))),
        )
        .children(result.reason.map(|reason| {
            let carried = (has_windows)
                .then(|| format_reset_time(&result.fetched_at, now_ms))
                .flatten()
                .map(|time| usage.translate_with("carriedValues", &[("time", &time)]) + " ");
            let line = div()
                .text_scale(text_scale::XS)
                .text_color(theme.text.muted)
                .child(format!(
                    "{}{}",
                    carried.unwrap_or_default(),
                    usage.translate(&format!("reasons.{}", reason_key(reason)))
                ));
            // 막대 아래에 붙는 사유는 `mt-2`
            if has_windows {
                line.mt(spacing(2.0))
            } else {
                line
            }
        }))
}

/// 조회 상태 한 줄(`text-[11px] text-text-muted`): 불러오는 중 / 갱신하는 중 / `{시각} 기준`
pub fn usage_status_text(usage: &Translator, state: &UsageState, now_ms: i64) -> Option<String> {
    if state.is_loading() {
        return Some(usage.translate("loading"));
    }
    if state.is_refreshing {
        return Some(usage.translate("refreshing"));
    }
    let snapshot = state.snapshot.as_ref()?;
    let time = format_reset_time(&snapshot.fetched_at, now_ms)?;
    Some(usage.translate_with("updatedAt", &[("time", &time)]))
}

/// provider 색 아이콘(16px, TS `AiProviderIcon size={16}`의 `block object-contain` 그림)
pub fn render_provider_icon(provider: AiUsageProvider) -> Img {
    let path = match provider {
        AiUsageProvider::Claude => provider_icon_paths::CLAUDE,
        AiUsageProvider::Codex => provider_icon_paths::CODEX,
        AiUsageProvider::Gemini => provider_icon_paths::GEMINI,
    };
    img(path).flex_none().size(px(16.0))
}
