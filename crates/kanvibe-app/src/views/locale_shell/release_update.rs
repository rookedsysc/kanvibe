//! 릴리스 업데이트 대화상자(TS `ReleaseUpdateDialog`). 창이 열리면 새 릴리스를 확인하고 한 시간마다 다시 본다.
//! 다시 보지 않기로 한 버전, 이번 실행에서 이미 보인 버전, 다른 창이 먼저 차지한 버전은 띄우지 않는다.
//! 닫을 때 "이 버전 다시 보지 않기"가 켜져 있으면 AppSettings에 그 버전을 남긴다.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AppContext, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, point, px,
};
use kanvibe_domain::i18n::Translator;
use kanvibe_services::release_update::ReleaseUpdate;

use super::LocaleShell;
use super::release_notes::release_notes;
use crate::components::{FocusRing, TailwindText};
use crate::qa::faults::FaultOutcome;
use crate::qa::targets::{qa_button_layer, qa_text_layer};
use crate::services::AppServices;
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

/// 릴리스 확인의 QA 고장 주입 이름(TS IPC `releaseUpdates.checkForReleaseUpdate`)
const RELEASE_CHECK_SERVICE: &str = "releaseUpdates.checkForReleaseUpdate";

/// TS `RELEASE_UPDATE_CHECK_INTERVAL_MS`
const RELEASE_CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// `z-[540]`
const RELEASE_DIALOG_LAYER_PRIORITY: usize = 540;
/// `max-w-4xl`
const RELEASE_DIALOG_WIDTH: f32 = 896.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ReleaseDialogState {
    pub release: Option<ReleaseUpdate>,
    pub should_dismiss_version: bool,
    /// 이번 실행에서 이미 보였거나 다시 보지 않기로 한 버전
    pub shown_versions: Vec<String>,
    pub is_checking: bool,
    /// 창이 앞에 있어 대화상자를 보일 수 있는지(TS `document.visibilityState === "visible" && document.hasFocus()`)
    pub can_present: bool,
    /// Tab으로 고른 바닥 조작. 대화상자 밖으로는 나가지 않는다(TS focus trap)
    pub focused_control: Option<ReleaseControl>,
}

/// 바닥 줄의 조작(Tab 순서대로)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReleaseControl {
    DismissVersion,
    Close,
    ViewRelease,
}

impl ReleaseControl {
    const TAB_ORDER: [Self; 3] = [Self::DismissVersion, Self::Close, Self::ViewRelease];

    /// 다음(또는 이전) 조작. 끝에서는 처음으로 돌아 대화상자 안에 머문다
    fn step(current: Option<Self>, is_forward: bool) -> Self {
        let count = Self::TAB_ORDER.len();
        let index = match (current, is_forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(control), _) => {
                let position = Self::TAB_ORDER
                    .iter()
                    .position(|candidate| *candidate == control)
                    .unwrap_or(0);
                if is_forward {
                    (position + 1) % count
                } else {
                    (position + count - 1) % count
                }
            }
        };
        Self::TAB_ORDER[index]
    }
}

impl LocaleShell {
    pub fn release_update_version(&self) -> Option<String> {
        self.release_dialog
            .release
            .as_ref()
            .map(|release| release.version.clone())
    }

    /// 창이 앞에 있는지 지켜보면서 첫 확인과 한 시간마다의 재확인을 건다
    pub(super) fn start_release_update_checks(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.observe_release_window(window, cx);
        self.check_for_release_update(cx);
        self._release_check_loop = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(RELEASE_CHECK_INTERVAL).await;
                if this
                    .update(cx, |this, cx| this.check_for_release_update(cx))
                    .is_err()
                {
                    return;
                }
            }
        });
    }

    /// 창이 앞으로 오면 다시 확인한다(TS `focus`·`visibilitychange`)
    fn observe_release_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.release_dialog.can_present = window.is_window_active();
        let subscription = cx.observe_window_activation(window, |this, window, cx| {
            this.release_dialog.can_present = window.is_window_active();
            this.check_for_release_update(cx);
        });
        self._subscriptions.push(subscription);
    }

    fn check_for_release_update(&mut self, cx: &mut Context<Self>) {
        let dialog = &self.release_dialog;
        if dialog.is_checking || dialog.release.is_some() || !dialog.can_present {
            return;
        }
        let Some(runtime) = cx.global::<AppServices>().runtime().cloned() else {
            return;
        };
        self.release_dialog.is_checking = true;
        let fault = cx
            .global::<AppServices>()
            .check_fault(RELEASE_CHECK_SERVICE, "[]");
        let check = cx.background_spawn(async move {
            let release = read_release_update(&runtime, &fault);
            let dismissed = runtime
                .app_settings()
                .get_release_update_dismissed_versions()
                .unwrap_or_default();
            (release, dismissed, runtime)
        });
        cx.spawn(async move |this, cx| {
            let (release, dismissed, runtime) = check.await;
            let _ = this.update(cx, |this, cx| {
                this.release_dialog.is_checking = false;
                let Some(release) = release else {
                    return;
                };
                let version = release.version.clone();
                if this.release_dialog.shown_versions.contains(&version) {
                    return;
                }
                // 다시 보지 않기로 한 버전은 이번 실행에서 다시 묻지 않는다
                if dismissed.contains(&version) {
                    this.release_dialog.shown_versions.push(version);
                    return;
                }
                // 다른 창이 먼저 띄운 버전은 넘긴다(다음 확인에서 다시 시도한다)
                if !runtime
                    .release_update()
                    .claim_release_update_version(&version)
                {
                    return;
                }
                this.release_dialog.shown_versions.push(version);
                this.release_dialog.should_dismiss_version = false;
                this.release_dialog.focused_control = None;
                this.release_dialog.release = Some(release);
                cx.notify();
            });
        })
        .detach();
    }

    fn close_release_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(release) = self.release_dialog.release.take() else {
            return;
        };
        if self.release_dialog.should_dismiss_version
            && let Some(runtime) = cx.global::<AppServices>().runtime()
            && let Err(error) = runtime
                .app_settings()
                .dismiss_release_update_version(&release.version)
        {
            eprintln!("[kanvibe] Failed to dismiss release version: {error}");
        }
        self.release_dialog.should_dismiss_version = false;
        self.restore_focus(window, cx);
        cx.notify();
    }

    /// 대화상자 키는 창의 다른 단축키로 새지 않는다. Tab은 바닥 조작 사이만 돌고, Enter·Space는 고른 조작을 누른다
    fn handle_release_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let focused = self.release_dialog.focused_control;
        match event.keystroke.key.as_str() {
            "escape" => self.close_release_dialog(window, cx),
            "tab" => {
                let is_forward = !event.keystroke.modifiers.shift;
                self.release_dialog.focused_control =
                    Some(ReleaseControl::step(focused, is_forward));
                cx.notify();
            }
            "enter" | "space" => match focused {
                Some(ReleaseControl::DismissVersion) => {
                    self.release_dialog.should_dismiss_version =
                        !self.release_dialog.should_dismiss_version;
                    cx.notify();
                }
                Some(ReleaseControl::Close) => self.close_release_dialog(window, cx),
                Some(ReleaseControl::ViewRelease) => self.open_release_page(window, cx),
                None => {}
            },
            _ => {}
        }
    }

    /// Tab으로 고른 바닥 조작(시험이 읽는다)
    pub fn release_focused_control_label(&self) -> Option<&'static str> {
        self.release_dialog
            .focused_control
            .map(|control| match control {
                ReleaseControl::DismissVersion => "dontShowVersionAgain",
                ReleaseControl::Close => "close",
                ReleaseControl::ViewRelease => "viewRelease",
            })
    }

    fn open_release_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(release) = &self.release_dialog.release {
            cx.open_url(&release.html_url);
        }
        self.close_release_dialog(window, cx);
    }

    pub(super) fn render_release_dialog(
        &mut self,
        theme: &ThemeTokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let release = self.release_dialog.release.clone()?;
        if !self.release_focus.contains_focused(window, cx)
            && !self.release_focus.is_focused(window)
        {
            self.remember_focus(window, cx);
            self.release_focus.focus(window, cx);
        }
        let labels = Translator::new(self.locale, "common.releaseUpdate");
        let viewport = self.overlay_viewport(window, cx);
        let body = if release.body.is_empty() {
            div()
                .text_scale(text_scale::SM)
                .text_color(theme.text.muted)
                .child(labels.translate("emptyBody"))
        } else {
            release_notes(theme, &release.body)
        };
        let dialog = div()
            .id("release-update-dialog")
            .key_context(crate::shortcuts::RELEASE_DIALOG_KEY_CONTEXT)
            .track_focus(&self.release_focus)
            .on_key_down(cx.listener(Self::handle_release_key))
            .occlude()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(RELEASE_DIALOG_WIDTH))
            .max_h(viewport.height - px(64.0))
            .overflow_hidden()
            .rounded(radius::LG)
            .bg(theme.background.surface)
            .when_focus_ring(true, theme)
            .child(qa_text_layer(
                "dialog",
                &labels.translate_with("title", &[("version", &release.version)]),
            ))
            .child(release_header(theme, &labels, &release))
            .child(
                div()
                    .id("release-notes")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .px(spacing(5.0))
                    .py(spacing(4.0))
                    .child(body),
            )
            .child(self.render_release_footer(theme, &labels, cx));
        let close = cx.listener(|this, _, window, cx| this.close_release_dialog(window, cx));
        let layer = div()
            .occlude()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background.overlay)
            .px(spacing(4.0))
            .py(spacing(8.0))
            .child(
                div()
                    .id("release-update-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_click(close),
            )
            .child(dialog);
        Some(
            deferred(anchored().position(point(px(0.0), px(0.0))).child(layer))
                .with_priority(RELEASE_DIALOG_LAYER_PRIORITY)
                .into_any_element(),
        )
    }

    fn render_release_footer(
        &self,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let close_label = Translator::new(self.locale, "common").translate("close");
        let view_label = labels.translate("viewRelease");
        let dismiss_label = labels.translate("dontShowVersionAgain");
        let is_checked = self.release_dialog.should_dismiss_version;
        let checkbox = native_checkbox(theme, is_checked);
        let hover_border = theme.brand.primary;
        let hover_brand = theme.brand.hover;
        let focused = self.release_dialog.focused_control;
        let is_focused = |control: ReleaseControl| focused == Some(control);
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap(spacing(2.0))
            .border_t_1()
            .border_color(theme.border.subtle)
            .bg(theme.background.page)
            .px(spacing(5.0))
            .py(spacing(3.0))
            .child(
                div()
                    .id("release-dismiss-version")
                    .relative()
                    .mr_auto()
                    .flex()
                    .items_center()
                    .gap(spacing(2.0))
                    .cursor_pointer()
                    .text_scale(text_scale::XS)
                    .text_color(theme.text.muted)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.release_dialog.should_dismiss_version =
                            !this.release_dialog.should_dismiss_version;
                        cx.notify();
                    }))
                    .when_keyboard_focused(is_focused(ReleaseControl::DismissVersion), theme)
                    .child(checkbox)
                    .child(dismiss_label.clone())
                    .child(qa_button_layer(&dismiss_label, &dismiss_label)),
            )
            .child(
                div()
                    .id("release-close")
                    .relative()
                    .rounded(radius::MD)
                    .border_1()
                    .border_color(theme.border.default)
                    .bg(theme.background.surface)
                    .px(spacing(3.0))
                    .py(px(6.0))
                    .text_scale(text_scale::SM)
                    .text_color(theme.text.secondary)
                    .cursor_pointer()
                    .hover(move |style| style.border_color(hover_border))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.close_release_dialog(window, cx)),
                    )
                    .when_keyboard_focused(is_focused(ReleaseControl::Close), theme)
                    .child(close_label.clone())
                    .child(qa_button_layer(&close_label, &close_label)),
            )
            .child(
                div()
                    .id("release-open")
                    .relative()
                    .rounded(radius::MD)
                    .bg(theme.brand.primary)
                    .px(spacing(3.0))
                    .py(px(6.0))
                    .text_scale(text_scale::SM)
                    .css_weight(500)
                    .text_color(theme.text.inverse)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover_brand))
                    .on_click(cx.listener(|this, _, window, cx| this.open_release_page(window, cx)))
                    .when_keyboard_focused(is_focused(ReleaseControl::ViewRelease), theme)
                    .child(view_label.clone())
                    .child(qa_button_layer(&view_label, &view_label)),
            )
    }
}

/// Chromium 기본 체크 상자(16px, 회색 테두리). 다크 화면은 어두운 회색, 라이트 화면은 흰 바탕이다
fn native_checkbox(theme: &ThemeTokens, is_checked: bool) -> impl IntoElement {
    let (background, border) = match theme.mode {
        crate::theme::ThemeMode::Dark => (gpui_kit::rgb(0x3b3b3b), gpui_kit::rgb(0x858585)),
        crate::theme::ThemeMode::Light => (gpui_kit::rgb(0xffffff), gpui_kit::rgb(0x767676)),
    };
    let checkbox = div()
        .size(spacing(4.0))
        .flex_none()
        .rounded(radius::SM)
        .border_1()
        .border_color(border)
        .bg(background);
    if is_checked {
        checkbox
            .bg(theme.brand.primary)
            .border_color(theme.brand.primary)
    } else {
        checkbox
    }
}

/// 머리: 작은 안내·제목·버전 알약·릴리스 이름
fn release_header(
    theme: &ThemeTokens,
    labels: &Translator,
    release: &ReleaseUpdate,
) -> impl IntoElement {
    let title = labels.translate_with("title", &[("version", &release.version)]);
    let eyebrow = div()
        .text_scale(text_scale::PX_11)
        .css_weight(500)
        .text_color(theme.text.muted)
        .child(labels.translate("eyebrow").to_uppercase());
    let heading = div()
        .relative()
        .mt(spacing(1.0))
        .text_scale(text_scale::BASE)
        .css_weight(600)
        .text_color(theme.text.primary)
        .child(title.clone())
        .child(qa_text_layer("heading", &title));
    let pill = div()
        .flex_none()
        .rounded(radius::FULL)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.page)
        .px(px(10.0))
        .py(spacing(1.0))
        .text_scale(text_scale::XS)
        .css_weight(500)
        .text_color(theme.text.secondary)
        .child(format!("v{}", release.version));
    div()
        .border_b_1()
        .border_color(theme.border.subtle)
        .px(spacing(5.0))
        .py(spacing(4.0))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(spacing(4.0))
                .child(div().min_w_0().child(eyebrow).child(heading))
                .child(pill),
        )
        .child(
            div()
                .mt(spacing(2.0))
                .truncate()
                .text_scale(text_scale::SM)
                .text_color(theme.text.secondary)
                .child(release.name.clone()),
        )
}

/// 새 릴리스. QA 고장 `result`가 `isUpdateAvailable: false`면 새 버전이 없는 응답이고, 확인 실패도 앱 사용을 막지 않는다
fn read_release_update(
    runtime: &kanvibe_runtime::DesktopRuntime,
    fault: &FaultOutcome,
) -> Option<ReleaseUpdate> {
    let is_skipped = match fault {
        FaultOutcome::Result(value) => {
            value.get("isUpdateAvailable") == Some(&serde_json::Value::Bool(false))
        }
        FaultOutcome::Fail { .. } | FaultOutcome::Hang => true,
        _ => false,
    };
    if is_skipped {
        return None;
    }
    let result = runtime.release_update().check_for_release_update();
    result.release.filter(|_| result.is_update_available)
}

trait KeyboardFocusOutline: Styled + Sized {
    /// Tab으로 고른 조작만 바깥선을 그린다(Chromium `:focus-visible` 기본 outline). 고르지 않았으면 그대로 둔다
    fn when_keyboard_focused(self, is_focused: bool, theme: &ThemeTokens) -> Self {
        if is_focused {
            self.outline_ring(theme)
        } else {
            self
        }
    }

    fn outline_ring(self, theme: &ThemeTokens) -> Self {
        self.shadow(vec![gpui_kit::BoxShadow {
            color: theme.brand.primary.into(),
            offset: gpui_kit::point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: false,
        }])
    }
}

impl<E: Styled> KeyboardFocusOutline for E {}
