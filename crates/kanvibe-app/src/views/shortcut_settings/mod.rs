//! `/:locale/settings/shortcuts` 단축키 설정 화면(TS `ShortcutSettingsRoute`). 27개 명령을 그룹별로 보여 주고,
//! "녹화"를 누른 뒤 누른 조합을 정규 표기(`Mod+…`)로 저장한다. 녹화 중에는 이 창의 사용자 단축키 처리를 멈춰,
//! 새 조합을 누르는 순간 그 조합의 원래 명령이 함께 실행되지 않게 한다. 저장한 뒤에는 열린 창 모두의 단축키 표를 다시 읽는다.

pub mod model;

use gpui_kit::assets::IconName;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeystrokeEvent, ParentElement, Render, ScrollHandle, Styled, Subscription, Task, Window,
    WindowId, div, px,
};
use kanvibe_db::app_settings_service::AppSettingsService;
use kanvibe_domain::i18n::Translator;
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::{
    ShortcutBindings, ShortcutCommandDefinition, ShortcutCommandId, shortcut_command_definitions,
};
use kanvibe_domain::shortcuts::notation::format_shortcut_for_display;
use kanvibe_domain::task_detail_dock::resolve_task_detail_dock_label;

use crate::components::scroll_area::scroll_area;
use crate::components::{TailwindText, fade};
use crate::services::{AppServices, ServiceResult};
use crate::shortcuts::{
    ShortcutState, begin_shortcut_capture, end_shortcut_capture, reload_shortcut_bindings,
    shortcut_event_from_keystroke,
};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};
use crate::views::ScreenContext;
use crate::views::settings::controls::set_window_title_once;
use crate::views::settings::controls::{keyed_id, pressable, scrollbar_color, visible_text};
use crate::views::settings::service_call::{call_database_read, call_database_service, failure};
use model::{RecordingKeyOutcome, SHORTCUT_GROUP_ORDER, ShortcutNotice, ShortcutSettingsModel};

/// 설정 본문 안에서 읽을 수 있는 단축키 목록의 최대 폭.
const CONTENT_MAX_WIDTH: f32 = 820.0;
/// TS 비활성 버튼(`disabled:opacity-40`)
const DISABLED_OPACITY: f32 = 0.4;

pub struct ShortcutSettingsView {
    screen: ScreenContext,
    /// 창 제목을 걸었는지(TS `document.title`)
    is_title_set: bool,
    pub model: ShortcutSettingsModel,
    scroll_handle: ScrollHandle,
    search: Option<Entity<InputState>>,
    search_events: Option<Subscription>,
    chord_input: Option<Entity<InputState>>,
    chord_events: Option<Subscription>,
    confirm_reset: bool,
    return_focus: Option<FocusHandle>,
    modal_focus: FocusHandle,
    /// 녹화 중인 창. 녹화가 끝나거나 화면이 사라지면 표시를 지운다
    capturing_window: Option<WindowId>,
    _recording_keys: Option<Subscription>,
    /// 다른 창이 저장한 표를 받는다(TS `useShortcutBindings`). 받지 않으면 옛 표 전체로 덮어써 그 변경을 지운다
    _saved_bindings: Subscription,
    _requests: Vec<Task<()>>,
}

impl ShortcutSettingsView {
    pub fn new(screen: ScreenContext, cx: &mut Context<Self>) -> Self {
        let platform = cx.global::<AppServices>().shortcut_platform;
        let mut view = Self {
            screen,
            is_title_set: false,
            model: ShortcutSettingsModel::new(platform),
            scroll_handle: ScrollHandle::new(),
            search: None,
            search_events: None,
            confirm_reset: false,
            chord_input: None,
            chord_events: None,
            return_focus: None,
            modal_focus: cx.focus_handle(),
            capturing_window: None,
            _recording_keys: None,
            _saved_bindings: cx.observe_global::<ShortcutState>(|this, cx| {
                let saved = &cx.global::<ShortcutState>().bindings;
                if this.model.sync_saved_bindings(saved) {
                    cx.notify();
                }
            }),
            _requests: Vec::new(),
        };
        view.load_bindings(cx);
        cx.on_release(|this, cx| this.stop_capture(cx)).detach();
        view
    }

    fn translator(&self, namespace: &'static str) -> Translator {
        Translator::new(self.screen.route.locale, namespace)
    }

    /// 저장된 표를 읽는다(TS `loadShortcutBindings`)
    fn load_bindings(&mut self, cx: &mut Context<Self>) {
        let platform = self.model.platform;
        let request = call_database_read(cx, "appSettings.getShortcutBindings", move |database| {
            AppSettingsService::new(database, platform)
                .get_shortcut_bindings()
                .map_err(failure)
        });
        self.track(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                this.model
                    .finish_load(result.map_err(|failure| failure.reason));
                cx.notify();
            });
        }));
    }

    fn track(&mut self, task: Task<()>) {
        self._requests.retain(|request| !request.is_ready());
        self._requests.push(task);
    }

    /// 표를 통째로 저장하고, 성공하면 열린 창 모두의 단축키를 다시 읽힌다
    fn persist(&mut self, bindings: ShortcutBindings, cx: &mut Context<Self>) {
        let platform = self.model.platform;
        let overrides =
            serde_json::to_string(&bindings.collect_overrides(platform)).unwrap_or_default();
        let saved = bindings.clone();
        let request: Task<ServiceResult<()>> = call_database_service(
            cx,
            "appSettings.setShortcutBindings",
            format!("[{overrides}]"),
            move |database| {
                AppSettingsService::new(database, platform)
                    .set_shortcut_bindings(&bindings)
                    .map_err(failure)
            },
        );
        self.track(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                let is_saved = result.is_ok();
                this.model
                    .finish_save(saved, result.map_err(|failure| failure.reason));
                if is_saved {
                    reload_shortcut_bindings(cx);
                }
                cx.notify();
            });
        }));
    }

    pub fn toggle_recording(
        &mut self,
        command_id: ShortcutCommandId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.model.toggle_recording(command_id);
        if self.model.recording.is_some() {
            self.return_focus = window.focused(cx);
            let chord = self.model.bindings.shortcut(command_id);
            let display = format_shortcut_for_display(chord, self.model.platform);
            let input = cx.new(|cx| InputState::new(window, cx).default_value(display));
            self.chord_events =
                Some(
                    cx.subscribe_in(&input, window, |view, input, event, window, cx| {
                        use gpui_kit::base::input::InputEvent;
                        match event {
                            InputEvent::Change => {
                                view.model.update_typed_chord(&input.read(cx).value());
                                cx.notify();
                            }
                            InputEvent::PressEnter { .. } => view.apply_recording(window, cx),
                            _ => {}
                        }
                    }),
                );
            self.model.draft = Some(chord.to_owned());
            input.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
            self.chord_input = Some(input);
            let id = window.window_handle().window_id();
            begin_shortcut_capture(id, cx);
            self.capturing_window = Some(id);
        } else {
            self.dismiss_dialog(window, cx);
        }
        cx.notify();
    }

    /// 녹화 창에서 입력을 먼저 받아 고정 메뉴 키의 충돌도 표시한다.
    pub fn start_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let window_id = window.window_handle().window_id();
        self.model.draft = None;
        self.model.notice = None;
        self.modal_focus.focus(window, cx);
        cx.notify();
        let view = cx.entity().downgrade();
        self._recording_keys = Some(cx.intercept_keystrokes(
            move |event: &KeystrokeEvent, window, cx| {
                if window.window_handle().window_id() != window_id {
                    return;
                }
                cx.stop_propagation();
                let reserved =
                    crate::app_menu::fixed_shortcut_action(&event.keystroke, cx).is_some();
                let _ = view.update(cx, |this, cx| {
                    if reserved {
                        this.model.notice = Some(ShortcutNotice::Reserved);
                        this.model.draft = None;
                        cx.notify();
                    } else if event.keystroke.key == "enter"
                        && event.keystroke.modifiers == gpui_kit::Modifiers::default()
                        && this.model.draft.is_some()
                    {
                        this.apply_recording(window, cx);
                    } else {
                        this.handle_recording_keystroke(event, cx);
                        if let Some(draft) = &this.model.draft
                            && let Some(input) = &this.chord_input
                        {
                            let display = format_shortcut_for_display(draft, this.model.platform);
                            input.update(cx, |state, cx| {
                                state.set_value(display, window, cx);
                                state.focus(window, cx);
                                state.select_all(window, cx);
                            });
                            this._recording_keys = None;
                        }
                        if this.model.recording.is_none() {
                            this.restore_focus(window, cx);
                        }
                    }
                });
            },
        ));
    }

    fn stop_capture(&mut self, cx: &mut App) {
        self._recording_keys = None;
        self.chord_events = None;
        self.chord_input = None;
        if let Some(window_id) = self.capturing_window.take() {
            end_shortcut_capture(window_id, cx);
        }
    }

    fn handle_recording_keystroke(&mut self, event: &KeystrokeEvent, cx: &mut Context<Self>) {
        let key_event = shortcut_event_from_keystroke(&event.keystroke);
        match self.model.handle_recording_key(&key_event) {
            RecordingKeyOutcome::Captured => {}
            RecordingKeyOutcome::Cancelled => self.stop_capture(cx),
            RecordingKeyOutcome::Continue => {}
        }
        cx.notify();
    }

    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.return_focus.take() {
            focus.focus(window, cx);
        }
    }

    fn apply_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bindings) = self.model.apply_recording() {
            self.stop_capture(cx);
            self.persist(bindings, cx);
            self.restore_focus(window, cx);
        }
        cx.notify();
    }

    pub fn reset_command(&mut self, command_id: ShortcutCommandId, cx: &mut Context<Self>) {
        if let Some(bindings) = self.model.reset_command(command_id) {
            self.persist(bindings, cx);
        }
        cx.notify();
    }

    pub fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.stop_capture(cx);
        if let Some(bindings) = self.model.reset_all() {
            self.persist(bindings, cx);
        }
        cx.notify();
    }
}

fn scope_name(id: ShortcutCommandId) -> &'static str {
    match id.scope() {
        kanvibe_domain::shortcuts::bindings::ShortcutScope::Global => "global",
        kanvibe_domain::shortcuts::bindings::ShortcutScope::Board => "board",
        kanvibe_domain::shortcuts::bindings::ShortcutScope::TaskDetail => "taskDetail",
    }
}

/// 행에 보일 조합. 기본 키가 없는 명령은 빈 칸 대신 "지정 안 됨"을 보인다
fn shortcut_display_text(
    shortcut: &str,
    platform: ShortcutPlatform,
    locale: kanvibe_domain::i18n::Locale,
) -> String {
    match shortcut.is_empty() {
        true => Translator::new(locale, "settings").translate("shortcuts.unassigned"),
        false => format_shortcut_for_display(shortcut, platform),
    }
}

/// 명령 라벨(`settings.shortcuts.commands.<labelKey>`). 도크 명령은 도크가 쓰는 항목 이름을 그대로 끼운다
pub fn describe_command(
    definition: &ShortcutCommandDefinition,
    locale: kanvibe_domain::i18n::Locale,
) -> String {
    let shortcuts = Translator::new(locale, "settings");
    let task_detail = Translator::new(locale, "taskDetail");
    let item = definition
        .dock_item_id
        .map(|item_id| resolve_task_detail_dock_label(|key| task_detail.translate(key), item_id))
        .unwrap_or_default();
    let index = definition.label_index.unwrap_or(0).to_string();
    shortcuts.translate_with(
        &format!("shortcuts.commands.{}", definition.label_key),
        &[("index", &index), ("item", &item)],
    )
}

impl Render for ShortcutSettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.translator("settings").translate("shortcuts.title");
        set_window_title_once(&mut self.is_title_set, &title, window);
        let theme = *cx.global::<ThemeTokens>();
        if self.search.is_none() {
            let label = self.translator("settings").translate("shortcuts.search");
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(label));
            self.search_events = Some(
                cx.subscribe(&input, |_, _, _: &gpui_kit::base::input::InputEvent, cx| {
                    cx.notify()
                }),
            );
            self.search = Some(input);
        }
        let mut sections = Vec::new();
        for group in SHORTCUT_GROUP_ORDER {
            sections.push(self.render_group(&theme, group, cx));
        }
        let settings = self.translator("settings");
        let wide = f32::from(window.viewport_size().width)
            >= crate::views::settings::page::WIDE_LAYOUT_MIN_WIDTH;
        let catalog = div()
            .relative()
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(190.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .border_1()
                            .border_color(theme.border.default)
                            .rounded(radius::MD)
                            .bg(theme.background.surface)
                            .px(px(10.))
                            .py(px(4.))
                            .child(
                                gpui_kit::svg()
                                    .path(IconName::Search.path())
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(theme.text.muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .children(self.search.as_ref().map(Input::new)),
                            ),
                    )
                    .child(self.render_reset_all_button(&theme, &settings, cx)),
            )
            .child(
                div()
                    .py(px(10.))
                    .text_scale(text_scale::XS)
                    .text_color(theme.text.muted)
                    .child(settings.translate("shortcuts.catalogHint")),
            )
            .children(self.screen.navigator.locale_shell(cx).map(|shell| {
                let label = self.translator("commandPalette").translate("title");
                div().flex().mb(px(22.)).child(shortcut_button(
                    pressable(
                        "shortcut-open-palette",
                        "button",
                        label.clone(),
                        label.clone(),
                    )
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(radius::MD)
                    .border_1()
                    .border_color(theme.border.default)
                    .bg(theme.button_neutral.base)
                    .px(px(8.))
                    .py(px(4.))
                    .text_scale(text_scale::XS)
                    .child(
                        gpui_kit::svg()
                            .path(IconName::Keyboard.path())
                            .size(px(14.)),
                    )
                    .child(label),
                    &theme,
                    false,
                    move |_, window, cx| {
                        shell.update(cx, |shell, cx| shell.open_command_palette(window, cx));
                    },
                ))
            }))
            .children(
                self.model
                    .recording
                    .is_none()
                    .then(|| self.render_notice(&theme))
                    .flatten(),
            )
            .children(sections)
            .children(self.fixed_navigation(&theme, cx))
            .child(crate::qa::targets::qa_text_layer("group", &title));
        let page = div()
            .w_full()
            .min_h_full()
            .bg(theme.background.page)
            .px(px(if wide { 30. } else { 14. }))
            .pt(px(if wide { 14. } else { 10. }))
            .pb(px(50.))
            .children(
                self.screen
                    .navigator
                    .locale_shell(cx)
                    .is_none()
                    .then(|| self.render_back_link(&theme)),
            )
            .child(
                div()
                    .h(px(39.))
                    .flex()
                    .items_center()
                    .text_scale(text_scale::LG)
                    .css_weight(600)
                    .child(title),
            )
            .child(catalog);
        div()
            .size_full()
            .child(scroll_area(
                "shortcut-settings-scroll",
                &self.scroll_handle,
                scrollbar_color(&theme),
                page,
            ))
            .children(self.render_dialog(&theme, window, cx))
    }
}

impl ShortcutSettingsView {
    fn fixed_navigation(&self, theme: &ThemeTokens, cx: &App) -> Vec<AnyElement> {
        let settings = self.translator("settings");
        let query = self
            .search
            .as_ref()
            .map(|input| input.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        type FixedGroup = (&'static str, &'static [(&'static str, &'static str)]);
        let groups: &[FixedGroup] = &[
            (
                "kanbanKeys",
                &[
                    ("cardVertical", "↑ / ↓"),
                    ("cardHorizontal", "← / →"),
                    ("cardOpen", "Enter"),
                    ("cardWindow", "Shift+Enter"),
                    ("cardMenu", "Shift+F10"),
                    ("vimMove", "H / J / K / L"),
                    ("vimCreate", "N"),
                    ("vimPalette", ":"),
                    ("vimFind", "/"),
                    ("vimDelete", "D D"),
                ],
            ),
            (
                "listKeys",
                &[
                    ("listVertical", "↑ / ↓"),
                    ("listOpen", "Enter"),
                    ("listSelect", "Space"),
                ],
            ),
            (
                "graphKeys",
                &[
                    ("graphVertical", "↑ / ↓"),
                    ("graphHorizontal", "← / →"),
                    ("graphBounds", "Home / End"),
                    ("graphToggle", "Space"),
                    ("graphOpen", "Enter"),
                    ("graphZoom", "+ / −"),
                    ("graphFit", "0"),
                ],
            ),
        ];
        groups
            .iter()
            .filter_map(|(group, commands)| {
                let context = settings.translate(&format!("shortcuts.{group}"));
                let matches_context = context.to_lowercase().contains(&query);
                let rows = commands
                    .iter()
                    .filter_map(|(action, chord)| {
                        let label = settings.translate(&format!("shortcuts.fixed.{action}"));
                        (matches_context
                            || label.to_lowercase().contains(&query)
                            || chord.to_lowercase().contains(&query))
                        .then(|| {
                            div()
                                .min_h(px(45.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .px(px(2.))
                                .border_b_1()
                                .border_color(theme.border.subtle)
                                .child(visible_text(label).text_scale(text_scale::SM))
                                .child(render_shortcut_code(theme, chord.to_string()))
                        })
                    })
                    .collect::<Vec<_>>();
                (!rows.is_empty()).then(|| {
                    div()
                        .mb(px(22.))
                        .child(
                            visible_text(context)
                                .py(px(8.))
                                .border_b_1()
                                .border_color(theme.border.strong)
                                .text_scale(text_scale::SM),
                        )
                        .children(rows)
                        .into_any_element()
                })
            })
            .collect()
    }

    fn render_dialog(
        &self,
        theme: &ThemeTokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        use crate::components::dialog::{
            DialogWidth, dialog_actions, dialog_panel, dialog_title, modal_layer,
        };
        let settings = self.translator("settings");
        let common = self.translator("common");
        let reset = self.confirm_reset;
        let title = if reset {
            settings.translate("shortcuts.resetAll")
        } else {
            let id = self.model.recording?;
            let def = shortcut_command_definitions()
                .iter()
                .find(|def| def.id == id)?;
            let command = describe_command(def, self.screen.route.locale);
            settings.translate_with("shortcuts.recordTitle", &[("command", &command)])
        };
        let cancel = common.translate("cancel");
        let apply = if reset {
            settings.translate("shortcuts.resetAll")
        } else {
            settings.translate("shortcuts.apply")
        };
        let buttons = dialog_actions()
            .mt(px(8.))
            .child(shortcut_button(
                pressable(
                    "shortcut-record-cancel",
                    "button",
                    cancel.clone(),
                    cancel.clone(),
                )
                .rounded(radius::MD)
                .border_1()
                .border_color(theme.border.default)
                .px(px(10.))
                .py(px(6.))
                .child(cancel),
                theme,
                false,
                cx.listener(|this, _, window, cx| this.dismiss_dialog(window, cx)),
            ))
            .child(shortcut_button(
                pressable(
                    "shortcut-record-apply",
                    "button",
                    apply.clone(),
                    apply.clone(),
                )
                .rounded(radius::MD)
                .bg(theme.brand.primary)
                .text_color(theme.text.inverse)
                .px(px(10.))
                .py(px(6.))
                .child(apply),
                theme,
                !reset && self.model.draft.is_none(),
                cx.listener(move |this, _, window, cx| {
                    if reset {
                        this.confirm_reset = false;
                        this.reset_all(cx);
                        this.restore_focus(window, cx);
                    } else {
                        this.apply_recording(window, cx);
                    }
                }),
            ));
        let panel = dialog_panel(theme, DialogWidth::Medium)
            .max_w(px(if reset { 448. } else { 468. }))
            .id("shortcut-record-modal")
            .track_focus(&self.modal_focus)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.dismiss_dialog(window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(8.))
                    .child(dialog_title(theme, title))
                    .child({
                        let close = common.translate("close");
                        shortcut_button(
                            pressable("shortcut-record-close", "button", close.clone(), close)
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.))
                                .rounded(radius::MD)
                                .child(
                                    gpui_kit::svg()
                                        .path(IconName::X.path())
                                        .size(px(16.))
                                        .text_color(theme.text.muted),
                                ),
                            theme,
                            false,
                            cx.listener(|this, _, window, cx| this.dismiss_dialog(window, cx)),
                        )
                    }),
            )
            .children(self.chord_input.as_ref().filter(|_| !reset).map(|input| {
                let listen = settings.translate(if self._recording_keys.is_some() {
                    "shortcuts.recording"
                } else {
                    "shortcuts.listen"
                });
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(visible_text(settings.translate("shortcuts.typeChord")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .border_1()
                                    .border_color(theme.border.strong)
                                    .rounded(radius::MD)
                                    .px(px(8.))
                                    .py(px(5.))
                                    .child(Input::new(input)),
                            )
                            .child(shortcut_button(
                                pressable(
                                    "shortcut-listen",
                                    "button",
                                    listen.clone(),
                                    listen.clone(),
                                )
                                .child(listen),
                                theme,
                                false,
                                cx.listener(|this, _, window, cx| this.start_capture(window, cx)),
                            )),
                    )
                    .child(
                        div()
                            .text_scale(text_scale::XS)
                            .text_color(theme.text.muted)
                            .child(settings.translate("shortcuts.recordHint")),
                    )
            }))
            .children(self.render_notice(theme))
            .child(buttons);
        Some(modal_layer(theme, window.viewport_size(), panel))
    }

    fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_reset = false;
        self.model.recording = None;
        self.model.draft = None;
        self.model.notice = None;
        self.stop_capture(cx);
        self.restore_focus(window, cx);
        cx.notify();
    }

    /// `mb-8 inline-flex items-center gap-3 text-xs font-medium text-text-muted`(body 줄 안이라 3px 내려앉는다)
    fn render_back_link(&self, theme: &ThemeTokens) -> impl IntoElement {
        let title = self.translator("settings").translate("shortcuts.title");
        let navigator = self.screen.navigator.clone();
        let hover = theme.text.primary;
        let link = pressable(
            "shortcut-settings-back",
            "link",
            title.clone(),
            title.clone(),
        )
        .flex()
        .items_center()
        .gap(spacing(3.0))
        .text_scale(text_scale::XS)
        .css_weight(500)
        .text_color(theme.text.muted)
        .hover(move |style| style.text_color(hover))
        .child("←")
        .child(title);
        div().flex().pt(px(3.0)).mb(px(33.0)).child(
            crate::views::settings::controls::make_pressable(
                link,
                theme,
                false,
                move |_, _, cx| navigator.navigate("/settings", cx),
            ),
        )
    }

    /// `shrink-0 rounded-md border bg-button-neutral px-3 py-2 text-xs text-text-primary hover:border-brand-primary`
    fn render_reset_all_button(
        &self,
        theme: &ThemeTokens,
        settings: &Translator,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = settings.translate("shortcuts.resetAll");
        let hover = theme.brand.primary;
        let reset_all = pressable("shortcut-reset-all", "button", label.clone(), label.clone())
            .flex_none()
            .rounded(radius::MD)
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.button_neutral.base)
            .px(spacing(3.0))
            .py(spacing(2.0))
            .text_scale(text_scale::XS)
            .text_color(theme.text.primary)
            .hover(move |style| style.border_color(hover))
            .child(label);
        shortcut_button(
            reset_all,
            theme,
            !self.model.is_loaded,
            cx.listener(|this, _, window, cx| {
                this.return_focus = window.focused(cx);
                this.confirm_reset = true;
                this.modal_focus.focus(window, cx);
                cx.notify();
            }),
        )
    }

    /// `mb-4 rounded-md border border-status-warning/20 bg-status-warning/15 px-3 py-2 text-xs text-status-warning`
    fn render_notice(&self, theme: &ThemeTokens) -> Option<impl IntoElement> {
        let notice = self.model.notice?;
        let settings = self.translator("settings");
        let message = match notice {
            ShortcutNotice::Conflict(command_id) => {
                let definition = shortcut_command_definitions()
                    .iter()
                    .find(|definition| definition.id == command_id)?;
                settings.translate_with(
                    "shortcuts.conflict",
                    &[(
                        "command",
                        &format!(
                            "{} · {}",
                            describe_command(definition, self.screen.route.locale),
                            settings.translate(&format!(
                                "shortcuts.contexts.{}",
                                scope_name(definition.id)
                            ))
                        ),
                    )],
                )
            }
            ShortcutNotice::Reserved => settings.translate("shortcuts.reserved"),
            ShortcutNotice::Unsupported => settings.translate("shortcuts.unsupported"),
            ShortcutNotice::SaveFailed => settings.translate("shortcuts.saveFailed"),
            ShortcutNotice::LoadFailed => settings.translate("shortcuts.loadFailed"),
        };
        Some(
            div()
                .mb(spacing(4.0))
                .rounded(radius::MD)
                .border_1()
                .border_color(fade(theme.status.warning, 0.2))
                .bg(fade(theme.status.warning, 0.15))
                .px(spacing(3.0))
                .py(spacing(2.0))
                .text_scale(text_scale::XS)
                .text_color(theme.status.warning)
                .child(visible_text(message)),
        )
    }

    /// `mb-6 rounded-lg border bg-bg-surface`, 제목 `border-b px-4 py-3 text-xs uppercase tracking-wide text-text-muted`
    fn render_group(
        &self,
        theme: &ThemeTokens,
        group: kanvibe_domain::shortcuts::bindings::ShortcutCommandGroup,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let settings = self.translator("settings");
        let group_key = match group {
            kanvibe_domain::shortcuts::bindings::ShortcutCommandGroup::TaskDetailDock => {
                "taskDetailDock"
            }
            kanvibe_domain::shortcuts::bindings::ShortcutCommandGroup::TaskDetail => "taskDetail",
            kanvibe_domain::shortcuts::bindings::ShortcutCommandGroup::Board => "board",
            kanvibe_domain::shortcuts::bindings::ShortcutCommandGroup::Terminal => "terminal",
        };
        let query = self
            .search
            .as_ref()
            .map(|i| i.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        let definitions: Vec<_> = shortcut_command_definitions()
            .iter()
            .filter(|definition| {
                definition.group == group
                    && (query.is_empty()
                        || describe_command(definition, self.screen.route.locale)
                            .to_lowercase()
                            .contains(&query)
                        || [
                            self.model.bindings.shortcut(definition.id),
                            definition.default_shortcut.as_str(),
                        ]
                        .into_iter()
                        .any(|shortcut| shortcut_matches(shortcut, &query, self.model.platform))
                        || settings
                            .translate(&format!("shortcuts.groups.{group_key}"))
                            .to_lowercase()
                            .contains(&query))
            })
            .collect();
        if definitions.is_empty() {
            return div().into_any_element();
        }
        let last_index = definitions.len().saturating_sub(1);
        let mut rows = Vec::new();
        for (index, definition) in definitions.into_iter().enumerate() {
            rows.push(self.render_row(theme, definition, index == last_index, cx));
        }
        div()
            .mb(px(22.))
            .child(
                div()
                    .border_b_1()
                    .border_color(theme.border.strong)
                    .py(px(8.))
                    .text_scale(text_scale::SM)
                    .css_weight(600)
                    .text_color(theme.text.secondary)
                    .child(settings.translate(&format!("shortcuts.groups.{group_key}"))),
            )
            .children(rows)
            .into_any_element()
    }

    /// `flex items-center justify-between gap-3 border-b px-4 py-3 last:border-b-0`
    fn render_row(
        &self,
        theme: &ThemeTokens,
        definition: &ShortcutCommandDefinition,
        is_last: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = describe_command(definition, self.screen.route.locale);
        let locale = self.screen.route.locale;
        let display = shortcut_display_text(
            self.model.bindings.shortcut(definition.id),
            self.model.platform,
            locale,
        );
        let defaults =
            shortcut_display_text(&definition.default_shortcut, self.model.platform, locale);
        let scope = scope_name(definition.id);
        let detail = format!(
            "{} · {} {}",
            self.translator("settings")
                .translate(&format!("shortcuts.contexts.{scope}")),
            self.translator("settings")
                .translate("shortcuts.defaultLabel"),
            defaults
        );
        let row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(spacing(3.0))
            .min_h(px(45.))
            .px(px(2.))
            .py(px(6.))
            .child(
                div()
                    .child(
                        visible_text(label)
                            .text_scale(text_scale::SM)
                            .text_color(theme.text.primary),
                    )
                    .child(
                        div()
                            .text_scale(text_scale::XS)
                            .text_color(theme.text.muted)
                            .child(detail),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(spacing(2.0))
                    .child(render_shortcut_code(theme, display))
                    .child(self.render_record_button(theme, definition.id, cx))
                    .child(self.render_reset_button(theme, definition.id, cx)),
            );
        let row = if is_last {
            row
        } else {
            row.border_b_1().border_color(theme.border.default)
        };
        row.into_any_element()
    }

    /// 녹화 중 `border-brand-primary bg-brand-subtle text-brand-primary`, 아니면 `border-border-default bg-button-neutral text-text-primary`
    fn render_record_button(
        &self,
        theme: &ThemeTokens,
        command_id: ShortcutCommandId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let settings = self.translator("settings");
        let is_recording = self.model.recording == Some(command_id);
        let label = settings.translate(if is_recording {
            "shortcuts.recording"
        } else {
            "shortcuts.record"
        });
        let button = pressable(
            keyed_id("shortcut-record", &format!("{command_id:?}")),
            "button",
            label.clone(),
            label.clone(),
        )
        .rounded(radius::MD)
        .border_1()
        .px(spacing(3.0))
        .py(spacing(1.0))
        .text_scale(text_scale::XS);
        let hover = theme.brand.primary;
        let button = if is_recording {
            button
                .border_color(theme.brand.primary)
                .bg(theme.brand.subtle)
                .text_color(theme.brand.primary)
        } else {
            button
                .border_color(theme.border.default)
                .bg(theme.button_neutral.base)
                .text_color(theme.text.primary)
                .hover(move |style| style.border_color(hover))
        };
        shortcut_button(
            button.child(label),
            theme,
            !self.model.is_loaded,
            cx.listener(move |this, _, window, cx| this.toggle_recording(command_id, window, cx)),
        )
    }

    /// `rounded-md border px-3 py-1 text-xs text-text-muted hover:border-brand-primary hover:text-text-primary`
    fn render_reset_button(
        &self,
        theme: &ThemeTokens,
        command_id: ShortcutCommandId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = self.translator("settings").translate("shortcuts.reset");
        let (hover_border, hover_text) = (theme.brand.primary, theme.text.primary);
        let button = pressable(
            keyed_id("shortcut-reset", &format!("{command_id:?}")),
            "button",
            label.clone(),
            label.clone(),
        )
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .px(spacing(3.0))
        .py(spacing(1.0))
        .text_scale(text_scale::XS)
        .text_color(theme.text.muted)
        .hover(move |style| style.border_color(hover_border).text_color(hover_text))
        .child(label);
        let is_disabled = !self.model.is_customized(command_id) || !self.model.is_loaded;
        shortcut_button(
            button,
            theme,
            is_disabled,
            cx.listener(move |this, _, _, cx| this.reset_command(command_id, cx)),
        )
    }
}

/// `<code class="rounded-md border bg-bg-page px-2 py-1 text-xs text-text-secondary">`(code 요소라 고정폭 글꼴)
fn render_shortcut_code(theme: &ThemeTokens, display: String) -> impl IntoElement {
    div()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.page)
        .px(spacing(2.0))
        .py(spacing(1.0))
        .text_scale(text_scale::XS)
        .mono(400)
        .text_color(theme.text.secondary)
        .child(display)
}

/// TS 단축키 화면 버튼은 비활성일 때 `opacity-40`이다
fn shortcut_button(
    element: gpui_kit::Stateful<gpui_kit::Div>,
    theme: &ThemeTokens,
    is_disabled: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    if is_disabled {
        return element.opacity(DISABLED_OPACITY);
    }
    crate::views::settings::controls::make_pressable(element, theme, false, on_click)
}

fn shortcut_matches(shortcut: &str, query: &str, platform: ShortcutPlatform) -> bool {
    shortcut.to_lowercase().contains(query)
        || format_shortcut_for_display(shortcut, platform)
            .to_lowercase()
            .contains(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_search_accepts_platform_display_and_stored_notation() {
        for (platform, displayed) in [
            (ShortcutPlatform::Linux, "ctrl+shift+o"),
            (ShortcutPlatform::Mac, "cmd+shift+o"),
        ] {
            assert!(shortcut_matches("Mod+Shift+O", displayed, platform));
            assert!(shortcut_matches("Mod+Shift+O", "mod+shift+o", platform));
            assert!(!shortcut_matches("Mod+Shift+P", displayed, platform));
        }
    }

    #[test]
    fn unassigned_commands_read_as_not_assigned() {
        let locale = kanvibe_domain::i18n::Locale::Ko;

        assert_eq!(
            shortcut_display_text("", ShortcutPlatform::Linux, locale),
            "지정 안 됨"
        );
        assert_eq!(
            shortcut_display_text("Mod+Alt+I", ShortcutPlatform::Linux, locale),
            "Ctrl+Alt+I"
        );
    }
}
