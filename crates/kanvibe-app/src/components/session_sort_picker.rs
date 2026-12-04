//! All session graphs share the applied preference. Each picker owns its uncommitted draft.
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Global, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Window, div, px,
};
use kanvibe_domain::board_sort::BoardSortDirection;
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_domain::session_sort::{SessionSortField, SessionSortKey, parse_session_sort};

use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::services::AppServices;
use crate::theme::ThemeTokens;

/// Keep the identity independent of polling order. Window ids are local to
/// a multiplexer session, and provider session ids are local to a provider.
pub(crate) fn live_sort_id(task: &str, session: &kanvibe_ai::types::LiveAiSession) -> String {
    serde_json::to_string(&(
        task,
        session.provider,
        &session.session_id,
        session
            .terminal_window
            .as_ref()
            .map(|w| (&w.session_name, &w.window_id)),
    ))
    .expect("session identity serializes")
}

pub(crate) fn live_sort_values<'a>(
    id: &'a str,
    title: &'a str,
    project: &'a str,
    session: &'a kanvibe_ai::types::LiveAiSession,
) -> kanvibe_domain::session_sort::SessionSortValues<'a> {
    use kanvibe_ai::types::LiveAiSessionState;
    kanvibe_domain::session_sort::SessionSortValues {
        id,
        title,
        project,
        agent: session.provider.label(),
        status: match session.state {
            LiveAiSessionState::Running => "running",
            LiveAiSessionState::Idle => "idle",
        },
        last_activity_at: session
            .last_active_at
            .as_deref()
            .and_then(kanvibe_ai::javascript::parse_date_ms)
            .map(|ms| ms as i64),
    }
}

const SESSION_SORT_SETTING: &str = "agent_session_sort_preference";

struct SessionSortStore(Vec<SessionSortKey>);
struct SharedSortStore(Entity<SessionSortStore>);
impl Global for SharedSortStore {}

pub struct SessionSortPicker {
    locale: Locale,
    store: Entity<SessionSortStore>,
    draft: Option<Vec<SessionSortKey>>,
    focus: FocusHandle,
    save_failed: bool,
    _subscription: Subscription,
}

impl SessionSortPicker {
    pub fn new(locale: Locale, cx: &mut Context<Self>) -> Self {
        let store = if let Some(shared) = cx.try_global::<SharedSortStore>() {
            shared.0.clone()
        } else {
            let raw = cx
                .try_global::<AppServices>()
                .and_then(|app| app.runtime())
                .and_then(|runtime| {
                    runtime
                        .app_settings()
                        .get_app_setting(SESSION_SORT_SETTING)
                        .ok()
                        .flatten()
                });
            let store =
                cx.new(|_| SessionSortStore(parse_session_sort(raw.as_deref().unwrap_or(""))));
            cx.set_global(SharedSortStore(store.clone()));
            store
        };
        let subscription = cx.observe(&store, |_, _, cx| cx.notify());
        Self {
            locale,
            store,
            draft: None,
            focus: cx.focus_handle(),
            save_failed: false,
            _subscription: subscription,
        }
    }

    pub fn keys<'a>(&self, cx: &'a App) -> &'a [SessionSortKey] {
        &self.store.read(cx).0
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &self.draft else { return };
        if let Some(runtime) = cx.try_global::<AppServices>().and_then(|app| app.runtime()) {
            let raw = serde_json::to_string(draft).expect("session sort keys serialize");
            if runtime
                .app_settings()
                .set_app_setting(SESSION_SORT_SETTING, &raw)
                .is_err()
            {
                self.save_failed = true;
                cx.notify();
                return;
            }
        }
        let keys = self.draft.take().unwrap_or_default();
        self.store.update(cx, |store, cx| {
            store.0 = keys;
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for SessionSortPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let tr = Translator::new(self.locale, "sessionSort");
        let trigger = tr.translate("label");
        let mut picker = div().flex().flex_col().items_start().child(button(
            "open-session-sort",
            trigger,
            theme,
            cx.listener(|this, _, window, cx| {
                this.save_failed = false;
                this.draft = if this.draft.is_none() {
                    Some(this.keys(cx).to_vec())
                } else {
                    None
                };
                this.focus.focus(window, cx);
                cx.notify();
            }),
        ));
        if let Some(draft) = self.draft.clone() {
            let mut rows: Vec<AnyElement> = Vec::new();
            for (index, key) in draft.iter().enumerate() {
                let field = key.field;
                let label = tr.translate(field.name());
                let direction = tr.translate(match (field, key.direction) {
                    (SessionSortField::LastActivityAt, BoardSortDirection::Desc) => "newestFirst",
                    (SessionSortField::LastActivityAt, BoardSortDirection::Asc) => "oldestFirst",
                    (SessionSortField::Status, BoardSortDirection::Asc) => "runningFirst",
                    (SessionSortField::Status, BoardSortDirection::Desc) => "idleFirst",
                    (_, BoardSortDirection::Asc) => "alphabetical",
                    (_, BoardSortDirection::Desc) => "reverseAlphabetical",
                });
                let mut row = div()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .child(format!("{}. {label}", index + 1))
                    .child(button(
                        format!("direction-{index}"),
                        direction,
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(key) = this
                                .draft
                                .as_mut()
                                .and_then(|d| d.iter_mut().find(|key| key.field == field))
                            {
                                key.direction = if key.direction == BoardSortDirection::Asc {
                                    BoardSortDirection::Desc
                                } else {
                                    BoardSortDirection::Asc
                                };
                            }
                            cx.notify();
                        }),
                    ));
                if index > 0 {
                    row = row.child(button(
                        format!("move-{index}"),
                        tr.translate("moveUp"),
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(draft) = this.draft.as_mut() {
                                draft.swap(index, index - 1);
                            }
                            cx.notify();
                        }),
                    ));
                }
                rows.push(
                    row.child(button(
                        format!("remove-{index}"),
                        tr.translate("remove"),
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(draft) = this.draft.as_mut() {
                                draft.retain(|key| key.field != field);
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                );
            }
            for field in SessionSortField::ALL
                .into_iter()
                .filter(|f| !draft.iter().any(|k| k.field == *f))
            {
                rows.push(
                    button(
                        field.name(),
                        tr.translate(field.name()),
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(draft) = this.draft.as_mut() {
                                draft.push(SessionSortKey {
                                    field,
                                    direction: field.default_direction(),
                                });
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                );
            }
            let common = Translator::new(self.locale, "common");
            let actions = div()
                .flex()
                .gap(px(6.))
                .child(button(
                    "session-sort-reset",
                    tr.translate("reset"),
                    theme,
                    cx.listener(|this, _, _, cx| {
                        this.draft = Some(Vec::new());
                        cx.notify();
                    }),
                ))
                .child(button(
                    "session-sort-cancel",
                    common.translate("cancel"),
                    theme,
                    cx.listener(|this, _, _, cx| {
                        this.draft = None;
                        cx.notify();
                    }),
                ))
                .child(button(
                    "session-sort-apply",
                    common.translate("apply"),
                    theme,
                    cx.listener(|this, _, _, cx| this.apply(cx)),
                ));
            picker = picker.child(
                div()
                    .id("session-sort-options")
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            this.draft = None;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .bg(theme.background.surface)
                    .border_1()
                    .border_color(theme.border.default)
                    .p(px(8.))
                    .children(rows)
                    .child(actions)
                    .children(self.save_failed.then(|| tr.translate("saveFailure"))),
            );
        }
        picker
    }
}

fn button(
    id: impl Into<SharedString>,
    label: String,
    theme: ThemeTokens,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .relative()
        .rounded(px(4.))
        .text_color(theme.text.primary)
        .bg(theme.background.page)
        .px(px(6.))
        .py(px(3.))
        .tab_index(0)
        .cursor_pointer()
        .on_click(on_click)
        .child(label.clone())
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.clone().into(),
            text: label.into(),
        }))
}
