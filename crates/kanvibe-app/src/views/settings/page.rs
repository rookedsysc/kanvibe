//! 설정 화면 그리기. TS `ProjectSettings variant="page"`의 Tailwind 클래스를 문서 주석에 적었다.

use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_domain::i18n::Translator;

use crate::components::scroll_area::{PAGE_SCROLLBAR_WIDTH, scroll_area};
use crate::components::{TailwindText, box_shadows, fade};
use crate::text_baseline::{TextFamily, baseline_lift, chromium_text};
use crate::theme::{ThemePreference, ThemeTokens, radius, spacing, text_scale};
use crate::views::settings::controls::{
    SETTING_LABEL_HEIGHT, SWITCH_HEIGHT, baseline_text, centered_message, chromium_center_offset,
    inline_load_error, keyed_id, make_pressable, native_checkbox, navigation_row, pressable,
    scrollbar_color, section_heading, setting_label, toggle_switch,
};
use crate::views::settings::form::{
    NOTIFICATION_STATUS_OPTIONS, SettingChange, SettingKey, toggle_notification_status,
};
use crate::views::settings::session_type_select::SELECT_HEIGHT;
use crate::views::settings::text_field::themed_text_field;
use crate::views::settings::{LoadedSettings, SettingsView};

/// Tailwind `lg` 경계. 이보다 좁으면 nav가 위쪽 가로 줄이 된다
pub(crate) const WIDE_LAYOUT_MIN_WIDTH: f32 = 761.0;
/// Tailwind `sm` 경계. 이보다 좁으면 본문 여백이 줄어든다
const SMALL_LAYOUT_MIN_WIDTH: f32 = 640.0;
/// `lg:grid-cols-[240px_minmax(0,1fr)]`
const ASIDE_WIDTH: f32 = 187.0;
/// 테마 선택 묶음 높이(테두리 2 + `p-0.5` 4 + 항목 `py-1` 8 + `text-xs` 16)
const THEME_CHOICES_HEIGHT: f32 = 30.0;
/// `min-h-11`
const PANE_CHAT_ROW_MIN_HEIGHT: f32 = 44.0;
/// 갱신 실패 배너 최대 폭(`w-[min(32rem,calc(100%-2rem))]`)
const BANNER_MAX_WIDTH: f32 = 512.0;

/// 공통 제목 표시줄 다음에 시작하는 설정 범주의 위 여백.
pub fn aside_top_padding(is_wide: bool) -> gpui_kit::Pixels {
    px(if is_wide { 10. } else { 1. })
}

const SECTION_NAV: [(&str, &str); 9] = [
    ("general", "generalCategory"),
    ("notifications", "notificationSection"),
    ("background-sync", "backgroundSyncSection"),
    ("mobile", "mobilePairingSection"),
    ("accounts", "aiAccountsLink"),
    ("keyboard", "keyboardSection"),
    ("layout", "paneLayoutLink"),
    ("commands", "commandCategory"),
    ("connections", "registryCategory"),
];

pub(crate) fn settings_theme(cx: &gpui_kit::App) -> ThemeTokens {
    let mut theme = *cx.global::<ThemeTokens>();
    if theme.mode == crate::theme::ThemeMode::Dark {
        theme.background.page = gpui_kit::rgb(0x151619);
        theme.background.surface = gpui_kit::rgb(0x1b1c20);
        theme.border.default = gpui_kit::rgb(0x2d2f36);
    }
    theme
}

pub fn render_settings_page(
    view: &mut SettingsView,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let theme = settings_theme(cx);
    if view.loaded.is_none() {
        return div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background.page)
            .children(
                view.screen
                    .navigator
                    .locale_shell(cx)
                    .is_none()
                    .then(|| settings_toolbar(view, &theme)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(render_first_load(view, &theme, cx)),
            )
            .into_any_element();
    }
    let width = f32::from(window.viewport_size().width);
    let is_wide = width >= WIDE_LAYOUT_MIN_WIDTH;
    let content = render_content(view, &theme, width, window, cx);
    let aside = render_category_nav(
        &view.translator("settings"),
        view.category,
        &theme,
        is_wide,
        SettingsView::select_category,
        cx,
    );
    let color = scrollbar_color(&theme);
    let body = if is_wide {
        div()
            .flex()
            .size_full()
            .child(div().h_full().bg(theme.background.page).child(aside))
            .child(div().flex_1().min_w_0().h_full().child(scroll_area(
                "settings-scroll",
                &view.scroll_handle,
                color,
                content.min_h_full().bg(theme.background.page),
            )))
            .into_any_element()
    } else {
        scroll_area(
            "settings-scroll",
            &view.scroll_handle,
            color,
            div()
                .flex()
                .flex_col()
                .min_h_full()
                .bg(theme.background.page)
                .child(aside)
                .child(content),
        )
    };
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.background.page)
        .text_color(theme.text.primary)
        .children(
            view.screen
                .navigator
                .locale_shell(cx)
                .is_none()
                .then(|| settings_toolbar(view, &theme)),
        )
        .child(div().flex_1().min_h_0().child(body))
        .children(render_refresh_banner(view, &theme, width, cx))
        .into_any_element()
}

fn settings_toolbar(view: &SettingsView, theme: &ThemeTokens) -> Div {
    div()
        .flex_none()
        .h(px(42.))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(16.))
        .border_b_1()
        .border_color(theme.border.default)
        .child(render_board_link(view, theme))
        .child(view.translator("settings").translate("title"))
}

/// 첫 조회 전: `Loading...`(5초가 지나면 지연 안내), 실패면 사유와 재시도
fn render_first_load(
    view: &SettingsView,
    theme: &ThemeTokens,
    cx: &mut Context<SettingsView>,
) -> Div {
    let common = view.translator("common");
    let content = match view.load.failure_reason.clone() {
        Some(reason) => inline_load_error(
            theme,
            "settings-load-retry",
            common.translate_with("loadFailed", &[("reason", &reason)]),
            common.translate("retry"),
            cx.listener(|this, _, _, cx| this.retry_load(cx)),
        )
        .w_full()
        .max_w(px(448.0))
        .into_any_element(),
        None => div()
            .flex()
            .flex_col()
            .items_center()
            .gap(spacing(3.0))
            .child("Loading...")
            .children(view.load.is_load_delayed.then(|| {
                div()
                    .text_scale(text_scale::XS)
                    .child(common.translate("loadDelayed"))
            }))
            .into_any_element(),
    };
    centered_message(theme, content)
}

/// 데이터가 있는데 다시 읽다 실패하면 위쪽 가운데 배너(`fixed left-1/2 top-3 z-[500] shadow-md`)
fn render_refresh_banner(
    view: &SettingsView,
    theme: &ThemeTokens,
    window_width: f32,
    cx: &mut Context<SettingsView>,
) -> Option<impl IntoElement> {
    let reason = view.load.failure_reason.clone()?;
    let common = view.translator("common");
    // `fixed`의 100%는 늘 자리를 차지하는 페이지 스크롤바 홈을 뺀 폭이다
    let layout_width = window_width - f32::from(PAGE_SCROLLBAR_WIDTH);
    let banner_width = BANNER_MAX_WIDTH.min(layout_width - 32.0);
    Some(
        div()
            .absolute()
            .top(spacing(3.0))
            .left(px((layout_width - banner_width) / 2.0))
            .w(px(banner_width))
            .child(
                inline_load_error(
                    theme,
                    "settings-refresh-retry",
                    common.translate_with("refreshFailed", &[("reason", &reason)]),
                    common.translate("retry"),
                    cx.listener(|this, _, _, cx| this.retry_load(cx)),
                )
                .shadow(box_shadows(&theme.shadow.md)),
            ),
    )
}

/// 왼쪽(넓은 창) 또는 위쪽(좁은 창) 섹션 nav.
/// `border-b border-border-default bg-bg-surface/80 px-4 pb-4 pt-4 lg:h-screen lg:border-b-0 lg:border-r lg:pb-6 lg:pt-6`
pub(crate) fn render_category_nav<V: 'static>(
    settings: &Translator,
    selected: &'static str,
    theme: &ThemeTokens,
    is_wide: bool,
    select: fn(&mut V, &'static str, &mut Context<V>),
    cx: &mut Context<V>,
) -> Div {
    let aside = div()
        .flex_none()
        .bg(fade(theme.background.surface, 0.8))
        .border_color(theme.border.default)
        .px(px(if is_wide { 12. } else { 8. }));
    let top_padding = aside_top_padding(is_wide);
    let aside = if is_wide {
        aside
            .w(px(ASIDE_WIDTH))
            .h_full()
            .border_r_1()
            .pt(top_padding)
            .pb(spacing(6.0))
    } else {
        // 좁은 창의 가로 nav 줄은 Chromium에서 1px 더 높다(overflow-x 스크롤 상자)
        aside.w_full().border_b_1().pt(top_padding).pb(px(1.))
    };
    let mut buttons = Vec::new();
    for (section_id, label_key) in SECTION_NAV {
        buttons.push(
            render_nav_button(
                selected,
                theme,
                section_id,
                settings.translate(label_key),
                cx.listener(move |this, _, _, cx| select(this, section_id, cx)),
            )
            .into_any_element(),
        );
    }
    let nav = div()
        .id("settings-categories")
        .flex()
        .gap(px(if is_wide { 2. } else { 3. }))
        .text_scale(text_scale::SM);
    let nav = if is_wide {
        nav.flex_col()
    } else {
        nav.overflow_x_scroll()
    };
    aside.child(nav.children(buttons))
}

/// `mb-8 inline-flex items-center gap-3 text-xs font-medium text-text-muted hover:text-text-primary`
fn render_board_link(view: &SettingsView, theme: &ThemeTokens) -> impl IntoElement {
    let hover = theme.text.primary;
    let navigator = view.screen.navigator.clone();
    let back = view.translator("settings").translate("returnLabel");
    let link = pressable("settings-board-link", "link", back.clone(), back.clone())
        .flex()
        .items_center()
        .gap(spacing(3.0))
        .text_scale(text_scale::XS)
        .css_weight(500)
        .text_color(theme.text.muted)
        .hover(move |style| style.text_color(hover))
        .child("←")
        .child(back);
    // 링크는 body 줄(21px) 안의 inline-flex라 기준선을 맞추느라 3px 내려앉는다
    div()
        .flex()
        .pt(px(3.0))
        .child(make_pressable(link, theme, false, move |_, _, cx| {
            navigator.leave_settings(cx)
        }))
}

/// 좁은 창의 가로 nav 줄은 버튼 폭이 쌓이므로 Chromium처럼 소수 폭으로 잡는다. 한글 라벨 줄은 Chromium도 CJK 글꼴
/// 지표로 줄 상자를 잡아 GPUI와 같은 행에 찍히므로(기준 이미지로 확인), `chromium_text`가 올리는 만큼 되돌려 폭만 맞춘다
fn fractional_width_label(label: String) -> Div {
    let lift = baseline_lift(&label, text_scale::SM, TextFamily::Sans);
    div().relative().top(px(lift)).child(chromium_text(label))
}

/// `block shrink-0 rounded-md px-3 py-2 text-text-secondary hover:bg-bg-page hover:text-text-primary`
fn render_nav_button(
    selected: &str,
    theme: &ThemeTokens,
    section_id: &'static str,
    label: String,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    use gpui_kit::assets::IconName;
    let icon = match section_id {
        "notifications" => IconName::Bell,
        "background-sync" => IconName::RefreshCw,
        "mobile" => IconName::Smartphone,
        "accounts" => IconName::Users,
        "keyboard" => IconName::Keyboard,
        "layout" => IconName::PanelsTopLeft,
        "commands" => IconName::SquareTerminal,
        "connections" => IconName::Monitor,
        _ => IconName::Settings,
    };
    let (hover_background, hover_text) = (theme.background.page, theme.text.primary);
    let button = pressable(
        keyed_id("settings-nav", section_id),
        "button",
        label.clone(),
        label.clone(),
    )
    .flex_none()
    .rounded(radius::MD)
    .px(spacing(3.0))
    .min_h(px(38.))
    .flex()
    .items_center()
    .gap(px(9.))
    .text_color(theme.text.secondary)
    .hover(move |style| style.bg(hover_background).text_color(hover_text))
    .child(
        gpui_kit::svg()
            .path(icon.path())
            .size(px(16.))
            .flex_none()
            .text_color(if selected == section_id {
                theme.brand.primary
            } else {
                theme.text.secondary
            }),
    )
    .child(fractional_width_label(label));
    let button = if selected == section_id {
        button
            .bg(theme.background.page)
            .text_color(theme.text.primary)
    } else {
        button
    };
    make_pressable(button, theme, false, on_click)
}

/// `min-h-screen min-w-0 px-4 py-5 sm:px-8 sm:py-6`
fn render_content(
    view: &mut SettingsView,
    theme: &ThemeTokens,
    window_width: f32,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Div {
    let is_small = window_width < SMALL_LAYOUT_MIN_WIDTH;
    let content = div().flex().flex_col().min_w_0().max_w(px(980.));
    let content = if is_small {
        content.px(px(14.)).pt(px(10.)).pb(px(50.))
    } else {
        content.px(px(30.)).pt(px(14.)).pb(px(50.))
    };
    let settings = view.translator("settings");
    let body = match view.category {
        "notifications" => section(theme).child(render_notifications(view, theme, &settings, cx)),
        "background-sync" => render_background_sync(view, theme, &settings, window, cx),
        "mobile" => {
            section(theme).children(loaded(view).map(|loaded| loaded.mobile_pairing.clone()))
        }
        "accounts" => section(theme).child(link_section(
            view,
            theme,
            "settings-ai-accounts",
            settings.translate("aiAccountsLink"),
            "/ai-accounts",
        )),
        "layout" => section(theme).child(link_section(
            view,
            theme,
            "settings-pane-layout",
            settings.translate("paneLayoutLink"),
            "/pane-layout",
        )),
        "keyboard" => section(theme).child(link_section(
            view,
            theme,
            "settings-shortcuts",
            settings.translate("shortcutsLink"),
            "/settings/shortcuts",
        )),
        "connections" => section(theme).child(link_section(
            view,
            theme,
            "settings-registry",
            settings.translate("registryCategory"),
            "/?manageProjects=1",
        )),
        "commands" => {
            let navigator = view.screen.navigator.clone();
            section(theme).child(navigation_row(
                theme,
                "settings-commands",
                view.translator("commandPalette").translate("title"),
                move |_, window, cx| {
                    if let Some(shell) = navigator.locale_shell(cx) {
                        shell.update(cx, |shell, cx| shell.open_command_palette(window, cx));
                    }
                },
            ))
        }
        _ => div()
            .child(settings_group(
                theme,
                settings.translate("appearanceSection"),
                settings_card(theme).child(
                    settings_card_row(theme, false)
                        .child(render_appearance(view, theme, &settings, cx)),
                ),
            ))
            .child(settings_group(
                theme,
                settings.translate("taskCreationSection"),
                settings_card(theme)
                    .child(render_creation(view, theme, &settings, cx))
                    .child(
                        settings_card_row(theme, true)
                            .child(render_vim_setting(view, theme, &settings, cx)),
                    )
                    .child(
                        settings_card_row(theme, true)
                            .child(render_pane_chat_setting(view, theme, &settings, cx)),
                    )
                    .child(
                        settings_card_row(theme, true)
                            .child(render_codex_shim_setting(view, theme, &settings, cx)),
                    ),
            ))
            .child(settings_group(
                theme,
                settings.translate("appInformation"),
                settings_card(theme).child(
                    settings_card_row(theme, false).child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(format!("KanVibe {}", env!("CARGO_PKG_VERSION")))
                            .child(make_pressable(
                                pressable(
                                    "settings-releases",
                                    "link",
                                    settings.translate("releaseNotesLink"),
                                    settings.translate("releaseNotesLink"),
                                )
                                .px(px(8.))
                                .py(px(5.))
                                .border_1()
                                .border_color(theme.border.default)
                                .rounded(px(4.))
                                .child(settings.translate("releaseNotesLink")),
                                theme,
                                false,
                                |_, _, cx| {
                                    cx.open_url("https://github.com/rookedsysc/kanvibe/releases")
                                },
                            )),
                    ),
                ),
            )),
    };
    let title = SECTION_NAV
        .into_iter()
        .find(|(id, _)| *id == view.category)
        .map(|(_, key)| settings.translate(key))
        .unwrap_or_default();
    content.child(render_header(theme, title)).child(body)
}

fn loaded(view: &SettingsView) -> Option<&LoadedSettings> {
    view.loaded.as_ref()
}

/// `p-4 border-b border-border-default` 섹션 상자. 위치를 nav 이동용으로 남긴다
fn section(theme: &ThemeTokens) -> Div {
    div()
        .relative()
        .p(spacing(4.0))
        .border_b_1()
        .border_color(theme.border.default)
}

/// `flex items-center justify-between border-b px-4 py-4`, 제목 `text-sm font-semibold`, 설명 `mt-1 text-xs text-text-muted`
fn render_header(theme: &ThemeTokens, title: String) -> impl IntoElement {
    div().py(px(10.)).child(
        baseline_text(title, text_scale::SM)
            .css_weight(600)
            .text_color(theme.text.primary),
    )
}

fn link_section(
    view: &SettingsView,
    theme: &ThemeTokens,
    id: &'static str,
    label: String,
    href: &'static str,
) -> impl IntoElement {
    let navigator = view.screen.navigator.clone();
    div()
        .p(spacing(4.0))
        .border_b_1()
        .border_color(theme.border.default)
        .child(navigation_row(theme, id, label, move |_, _, cx| {
            navigator.navigate(href, cx)
        }))
}

/// 저장 실패 줄(`renderSettingSaveFailure`, `mt-2`)
fn render_save_failure(
    view: &SettingsView,
    theme: &ThemeTokens,
    key: SettingKey,
    cx: &mut Context<SettingsView>,
) -> Option<impl IntoElement> {
    let failure = loaded(view)?.form.failure_for(key)?;
    let settings = view.translator("settings");
    let common = view.translator("common");
    Some(
        inline_load_error(
            theme,
            ("settings-save-retry", key as usize),
            settings.translate_with("settingSaveFailed", &[("reason", &failure.reason)]),
            common.translate("retry"),
            cx.listener(|this, _, _, cx| this.retry_failed_save(cx)),
        )
        .mt(spacing(2.0)),
    )
}

/// 설정 제목·설명 줄(39px) 옆에 컨트롤을 세로 가운데로 둔다(`flex items-center justify-between`)
fn toggle_row(label: Div, control: impl IntoElement, control_height: f32) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .child(label)
        .child(
            div()
                .mt(chromium_center_offset(SETTING_LABEL_HEIGHT, control_height))
                .child(control),
        )
}

fn render_appearance(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> Div {
    div()
        .child(toggle_row(
            setting_label(
                theme,
                settings.translate("themePreference"),
                settings.translate("themePreferenceDescription"),
            ),
            render_theme_choices(view, theme, settings, cx),
            THEME_CHOICES_HEIGHT,
        ))
        .children(render_save_failure(view, theme, SettingKey::Theme, cx))
}

/// `inline-flex rounded-md border bg-bg-page p-0.5`, 항목 `rounded-[5px] px-2.5 py-1 text-xs font-medium`,
/// 선택 `bg-bg-surface text-text-primary shadow-xs`, 나머지 `text-text-muted hover:text-text-primary`
fn render_theme_choices(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let current = loaded.form.values.theme_preference;
    let is_saving = loaded.form.is_saving(SettingKey::Theme);
    let mut choices = Vec::new();
    for (preference, key) in [
        (ThemePreference::System, "system"),
        (ThemePreference::Dark, "dark"),
        (ThemePreference::Light, "light"),
    ] {
        let label = settings.translate(&format!("theme.{key}"));
        let choice = render_theme_choice(theme, key, label, preference == current);
        choices.push(make_pressable(
            choice,
            theme,
            is_saving,
            cx.listener(move |this, _, _, cx| {
                this.save_setting(SettingChange::Theme(preference), cx)
            }),
        ));
    }
    div()
        .flex()
        .flex_none()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.page)
        .p(spacing(0.5))
        .children(choices)
}

fn render_theme_choice(
    theme: &ThemeTokens,
    key: &'static str,
    label: String,
    is_selected: bool,
) -> gpui_kit::Stateful<Div> {
    let hover = theme.text.primary;
    let choice = pressable(
        keyed_id("theme-choice", key),
        "button",
        label.clone(),
        label.clone(),
    )
    .rounded(px(5.0))
    .px(spacing(2.5))
    .py(spacing(1.0))
    .text_scale(text_scale::XS)
    .css_weight(500)
    .child(label);
    if is_selected {
        choice
            .bg(theme.background.surface)
            .text_color(theme.text.primary)
            .shadow(box_shadows(&theme.shadow.xs))
    } else {
        choice
            .text_color(theme.text.muted)
            .hover(move |style| style.text_color(hover))
    }
}

/// TS `PaneChatSettings`: `mt-4 border-t border-border-subtle pt-4`, 줄 `flex min-h-11 items-center justify-between gap-4`,
/// 체크박스 `h-5 w-5 accent-brand-primary`
fn render_pane_chat_setting(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement {
    let preference = view.pane_chat;
    let label = settings.translate("defaultChatMode");
    let checkbox = native_checkbox(
        theme,
        "pane-chat-default",
        label.clone(),
        20.0,
        preference.is_default_enabled,
        !preference.is_loaded || preference.is_saving,
        cx.listener(move |this, _, _, cx| {
            this.set_pane_chat_default_enabled(!preference.is_default_enabled, cx)
        }),
    );
    let label_offset = chromium_center_offset(PANE_CHAT_ROW_MIN_HEIGHT, SETTING_LABEL_HEIGHT);
    let description = settings.translate("defaultChatModeDescription");
    let row = div()
        .flex()
        .min_h(px(PANE_CHAT_ROW_MIN_HEIGHT))
        .items_start()
        .justify_between()
        .gap(spacing(4.0))
        .child(setting_label(theme, label, description).mt(label_offset))
        .child(checkbox.mt(chromium_center_offset(PANE_CHAT_ROW_MIN_HEIGHT, 20.0)));
    div()
        .mt(spacing(4.0))
        .border_t_1()
        .border_color(theme.border.subtle)
        .pt(spacing(4.0))
        .child(row)
        .children(preference.has_error.then(|| {
            div()
                .mt(spacing(2.0))
                .text_scale(text_scale::XS)
                .text_color(theme.status.error)
                .child(settings.translate("chatSettingsError"))
        }))
}

fn render_creation(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> Div {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let is_saving = loaded.form.is_saving(SettingKey::SessionType);
    loaded
        .default_session_type
        .update(cx, |select, cx| select.set_disabled(is_saving, cx));
    div()
        .child(settings_card_row(theme, false).child(toggle_row(
            setting_label(
                theme,
                settings.translate("defaultSessionType"),
                settings.translate("defaultSessionTypeDescription"),
            ),
            loaded.default_session_type.clone(),
            SELECT_HEIGHT,
        )))
        .children(render_save_failure(
            view,
            theme,
            SettingKey::SessionType,
            cx,
        ))
        .child(settings_card_row(theme, true).child(loaded.bulk_change.clone()))
}

fn render_notifications(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> Div {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let notifications = loaded.form.values.notifications.clone();
    let is_saving = loaded.form.is_saving(SettingKey::Notifications);
    let is_enabled = notifications.is_enabled;
    let toggle = switch_row(
        theme,
        settings,
        (
            "notification-enabled",
            "notificationEnabled",
            "notificationEnabledDescription",
        ),
        (is_enabled, is_saving),
        cx.listener(move |this, _, _, cx| {
            this.save_setting(SettingChange::NotificationEnabled(!is_enabled), cx)
        }),
    );
    let filter = render_notification_filter(
        view,
        theme,
        settings,
        &notifications.enabled_statuses,
        is_saving || !is_enabled,
        cx,
    );
    div()
        .child(section_heading(
            theme,
            settings.translate("notificationSection"),
        ))
        .child(toggle)
        .child(dimmed_unless(filter, is_enabled))
        .children(render_save_failure(
            view,
            theme,
            SettingKey::Notifications,
            cx,
        ))
}

/// 꺼진 기능의 하위 설정은 흐리게(`opacity-40 pointer-events-none`)
fn dimmed_unless(element: Div, is_enabled: bool) -> Div {
    if is_enabled {
        element
    } else {
        element.opacity(0.4)
    }
}

/// 알림 받을 상태 제목과 상태 칩
fn render_notification_filter(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    statuses: &[String],
    is_disabled: bool,
    cx: &mut Context<SettingsView>,
) -> Div {
    div()
        .mt(spacing(4.0))
        .child(div().mb(spacing(2.0)).child(setting_label(
            theme,
            settings.translate("notificationStatusFilter"),
            settings.translate("notificationStatusFilterDescription"),
        )))
        .child(render_status_chips(view, theme, statuses, is_disabled, cx))
}

/// Sync 주기 제목과 입력란(`mt-4 flex items-center justify-between`)
fn render_interval_row(
    loaded: &LoadedSettings,
    theme: &ThemeTokens,
    settings: &Translator,
    is_enabled: bool,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(setting_label(
            theme,
            settings.translate("backgroundSyncInterval"),
            settings.translate("backgroundSyncIntervalDescription"),
        ))
        .child(render_interval_input(
            loaded, theme, settings, is_enabled, window, cx,
        ))
}

/// 제목·설명 왼쪽, 스위치 오른쪽인 설정 줄. `keys`는 (스위치 id, 제목 키, 설명 키), `state`는 (켜짐, 저장 중)
fn switch_row(
    theme: &ThemeTokens,
    settings: &Translator,
    keys: (&'static str, &str, &str),
    state: (bool, bool),
    on_toggle: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> Div {
    let (id, title_key, description_key) = keys;
    let (is_on, is_saving) = state;
    let title = settings.translate(title_key);
    let toggle = toggle_switch(theme, id, title.clone(), is_on, is_saving, on_toggle);
    toggle_row(
        setting_label(theme, title, settings.translate(description_key)),
        toggle,
        SWITCH_HEIGHT,
    )
}

/// 칩 `px-2.5 py-1 text-xs rounded-full border`, 선택 `bg-brand-primary/15 border-brand-primary text-brand-primary`,
/// 나머지 `bg-bg-page border-border-default text-text-muted hover:border-border-strong`
fn render_status_chips(
    view: &SettingsView,
    theme: &ThemeTokens,
    selected: &[String],
    is_disabled: bool,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement {
    let columns = view.translator("board");
    let chips = NOTIFICATION_STATUS_OPTIONS.map(|status| {
        let label = columns.translate(&format!("columns.{status}"));
        let is_selected = selected.iter().any(|value| value == status);
        let next = toggle_notification_status(selected, status);
        let hover_border = theme.border.strong;
        let chip = pressable(
            keyed_id("notification-status", status),
            "button",
            label.clone(),
            label.clone(),
        )
        .px(spacing(2.5))
        .py(spacing(1.0))
        .text_scale(text_scale::XS)
        .rounded(radius::FULL)
        .border_1();
        let chip = if is_selected {
            chip.bg(fade(theme.brand.primary, 0.15))
                .border_color(theme.brand.primary)
                .text_color(theme.brand.primary)
        } else {
            chip.bg(theme.background.page)
                .border_color(theme.border.default)
                .text_color(theme.text.muted)
                .hover(move |style| style.border_color(hover_border))
        };
        let chip = chip.child(label);
        if is_disabled {
            return chip;
        }
        make_pressable(
            chip,
            theme,
            false,
            cx.listener(move |this, _, _, cx| {
                this.save_setting(SettingChange::NotificationStatuses(next.clone()), cx)
            }),
        )
    });
    div().flex().flex_wrap().gap(spacing(1.5)).children(chips)
}

fn settings_card(theme: &ThemeTokens) -> Div {
    div()
        .w_full()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.surface)
}
fn settings_card_row(theme: &ThemeTokens, divided: bool) -> Div {
    let row = div().w_full().px(px(16.)).py(px(15.));
    if divided {
        row.border_t_1().border_color(theme.border.default)
    } else {
        row
    }
}
fn settings_group(theme: &ThemeTokens, title: String, rows: Div) -> Div {
    div()
        .mb(px(23.))
        .child(
            div()
                .mb(px(9.))
                .text_scale(text_scale::SM)
                .css_weight(600)
                .text_color(theme.text.primary)
                .child(title),
        )
        .child(rows)
}

fn render_background_sync(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Div {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let is_enabled = loaded.form.values.background_sync.is_enabled;
    let toggle = switch_row(
        theme,
        settings,
        (
            "background-sync-enabled",
            "backgroundSyncEnabled",
            "backgroundSyncEnabledDescription",
        ),
        (
            is_enabled,
            loaded.form.is_saving(SettingKey::BackgroundSync),
        ),
        cx.listener(move |this, _, _, cx| {
            this.save_setting(SettingChange::BackgroundSyncEnabled(!is_enabled), cx)
        }),
    );
    let store = crate::views::locale_shell::background_sync::background_sync_store(cx);
    let state = store.read(cx).state().clone();
    let label = state.button_label(view.screen.route.locale);
    let last = state
        .status
        .as_ref()
        .and_then(|state| state.last_completed_at.as_deref())
        .map(crate::locale_format::format_date_time)
        .unwrap_or_else(|| settings.translate("syncNever"));
    let status = state.message(view.screen.route.locale);
    let disabled = state.is_button_disabled();
    let review = cx
        .try_global::<crate::notifications::NotificationCenter>()
        .and_then(|center| {
            center
                .notifications()
                .iter()
                .find(|note| note.action.as_ref().and_then(Option::as_ref).is_some())
        })
        .cloned();
    let run = make_pressable(
        pressable("settings-run-sync", "button", label.clone(), label.clone())
            .rounded(radius::MD)
            .bg(theme.background.surface)
            .p(spacing(2.0))
            .child(label),
        theme,
        disabled,
        move |_, _, cx| store.update(cx, |store, cx| store.press_button(cx)),
    );
    let interval = render_interval_row(loaded, theme, settings, is_enabled, window, cx);
    let mut interval = div().child(interval);
    if is_enabled && super::form::parse_sync_interval_minutes(&loaded.form.interval_input).is_none()
    {
        let message = settings.translate("backgroundSyncIntervalError");
        interval = interval.child(
            div()
                .text_scale(text_scale::SM)
                .text_color(theme.status.error)
                .child(message.clone())
                .child(crate::qa::targets::qa_text_layer("status", &message)),
        );
    }
    let last_row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(15.))
        .child(setting_label(theme, settings.translate("syncLast"), last))
        .child(run);
    let info = review
        .as_ref()
        .map(|n| crate::locale_format::format_date_time(&n.created_at));
    let review_title = settings.translate("syncReviewLink");
    let review_label = setting_label(
        theme,
        review_title.clone(),
        info.unwrap_or_else(|| settings.translate("syncReviewEmpty")),
    );
    let review_missing = review.is_none();
    let review_control = pressable(
        "settings-sync-review",
        "link",
        review_title.clone(),
        review_title,
    )
    .w_full()
    .flex()
    .items_center()
    .justify_between()
    .child(review_label)
    .child(div().text_color(theme.text.muted).child("›"));
    let review_control = make_pressable(
        review_control,
        theme,
        review_missing,
        move |_, window, cx| {
            if let Some(review) = review.clone() {
                let store = crate::views::locale_shell::sync_review::sync_review_store(cx);
                store.update(cx, |s, cx| {
                    s.open(review, window.window_handle().window_id(), cx)
                });
            }
        },
    );
    let rows = settings_card(theme)
        .child(settings_card_row(theme, false).child(toggle))
        .child(settings_card_row(theme, true).child(interval))
        .child(settings_card_row(theme, true).child(last_row));
    div()
        .child(settings_group(
            theme,
            settings.translate("syncWorktrees"),
            rows,
        ))
        .child(settings_group(
            theme,
            settings.translate("syncResults"),
            settings_card(theme).child(settings_card_row(theme, false).child(review_control)),
        ))
        .children(
            (state.is_running() || state.is_failed())
                .then(|| div().text_scale(text_scale::SM).child(status)),
        )
        .children(render_save_failure(
            view,
            theme,
            SettingKey::BackgroundSync,
            cx,
        ))
}

/// `w-20 px-2 py-1 text-sm bg-bg-page border rounded-md text-right focus:border-brand-primary disabled:opacity-50` + "분"
fn render_interval_input(
    loaded: &LoadedSettings,
    theme: &ThemeTokens,
    settings: &Translator,
    is_enabled: bool,
    _: &mut Window,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement {
    let field = if is_enabled {
        themed_text_field(&loaded.interval_input, theme, theme.text.primary, cx).into_any_element()
    } else {
        div()
            .child(super::format_sync_interval_minutes(
                loaded.form.values.background_sync.interval_ms,
            ))
            .into_any_element()
    };
    let input = div()
        .w(px(80.0))
        .px(spacing(2.0))
        .py(spacing(1.0))
        .text_scale(text_scale::SM)
        .bg(theme.background.page)
        .border_1()
        .border_color(theme.border.default)
        .rounded(radius::MD)
        .flex()
        .justify_end()
        .child(field);
    div()
        .flex()
        .items_center()
        .gap(spacing(1.5))
        .child(if is_enabled {
            input
        } else {
            input.opacity(0.5)
        })
        .child(
            div()
                .text_scale(text_scale::SM)
                .text_color(theme.text.muted)
                .child(settings.translate("backgroundSyncIntervalUnit")),
        )
}

fn render_codex_shim_setting(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> Div {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let is_enabled = loaded.form.values.is_codex_shim_enabled;
    let toggle = toggle_switch(
        theme,
        "codex-shim-enabled",
        settings.translate("codexShimEnabled"),
        is_enabled,
        loaded.form.is_saving(SettingKey::CodexShim),
        cx.listener(move |this, _, _, cx| {
            this.save_setting(SettingChange::CodexShimEnabled(!is_enabled), cx)
        }),
    );
    div()
        .child(toggle_row(
            setting_label(
                theme,
                settings.translate("codexShimEnabled"),
                settings.translate("codexShimEnabledDescription"),
            ),
            toggle,
            SWITCH_HEIGHT,
        ))
        .children(render_save_failure(view, theme, SettingKey::CodexShim, cx))
}

fn render_vim_setting(
    view: &SettingsView,
    theme: &ThemeTokens,
    settings: &Translator,
    cx: &mut Context<SettingsView>,
) -> Div {
    let Some(loaded) = loaded(view) else {
        return div();
    };
    let is_enabled = loaded.form.values.is_vim_mode_enabled;
    let toggle = toggle_switch(
        theme,
        "vim-mode-enabled",
        settings.translate("vimModeEnabled"),
        is_enabled,
        loaded.form.is_saving(SettingKey::VimMode),
        cx.listener(move |this, _, _, cx| {
            this.save_setting(SettingChange::VimModeEnabled(!is_enabled), cx)
        }),
    );
    div()
        .child(toggle_row(
            setting_label(
                theme,
                settings.translate("vimModeEnabled"),
                settings.translate("vimModeEnabledDescription"),
            ),
            toggle,
            SWITCH_HEIGHT,
        ))
        .children(render_save_failure(view, theme, SettingKey::VimMode, cx))
}
