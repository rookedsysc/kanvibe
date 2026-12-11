//! 작업 상세의 채팅 탭 상태. 탭 목록을 DB에서 읽고, 고른 탭의 pane 채팅 화면을 만들어 둔다.
//! 고른 탭이 없으면 작업 상세는 터미널을 보인다. 창이 필요한 일(화면 만들기·포커스)은 그리기 전 `sync`에서 한다.

use gpui_kit::{AppContext, Context, Entity, EventEmitter, Subscription, Task, Window};
use kanvibe_ai::chat_runtime::agent_settings::ChatAgentCatalog;
use kanvibe_domain::chat_tabs::{ChatProvider, ChatTab};
use kanvibe_domain::i18n::{Locale, Translator};

use super::backend::{KanvibeChatBackend, chat_tab_snapshot};
use super::registry::ChatTabRegistry;
use crate::qa::prompts::confirm_action;
use crate::views::task_detail::pane_chat::client::PaneChatClient;
use crate::views::task_detail::pane_chat::preferences::PaneChatPreferences;
use crate::views::task_detail::pane_chat::{PaneChatView, PaneChatViewEvent, PaneChatViewProps};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatTabsEvent {
    /// 채팅 탭을 골랐거나 터미널로 돌아갔다
    SelectionChanged,
    /// 채팅 화면의 기록 버튼
    OpenHistory,
}

pub struct ChatTabsController {
    task_id: String,
    translator: Translator,
    registry: Option<ChatTabRegistry>,
    client: Option<PaneChatClient>,
    preferences: Option<Entity<PaneChatPreferences>>,
    tabs: Vec<ChatTab>,
    selected: Option<String>,
    views: Vec<(String, Entity<PaneChatView>)>,
    /// 다음 그리기에서 고른 탭의 입력란으로 포커스를 옮긴다
    needs_input_focus: bool,
    /// 같은 줄에서 채팅 탭 앞에 오는 터미널 탭 수. 채팅 탭의 번호 단축키는 그 뒤부터 센다
    leading_tab_count: usize,
    _signals: Option<Task<()>>,
    _close: Option<Task<()>>,
    _view_events: Vec<Subscription>,
}

impl EventEmitter<ChatTabsEvent> for ChatTabsController {}

impl ChatTabsController {
    pub fn new(task_id: String, locale: Locale, cx: &mut Context<Self>) -> Self {
        let registry = cx.try_global::<ChatTabRegistry>().cloned();
        let translator = Translator::new(locale, "chatTab");
        let client = registry.clone().map(|registry| {
            PaneChatClient::new(KanvibeChatBackend::from_app(registry, translator, cx))
        });
        let preferences = client
            .clone()
            .map(|client| cx.new(|cx| PaneChatPreferences::new(client, cx)));
        let mut controller = Self {
            task_id,
            translator,
            registry,
            client,
            preferences,
            tabs: Vec::new(),
            selected: None,
            views: Vec::new(),
            needs_input_focus: false,
            leading_tab_count: 0,
            _signals: None,
            _close: None,
            _view_events: Vec::new(),
        };
        controller.reload_tabs(cx);
        controller.watch_changes(cx);
        controller
    }

    pub fn tabs(&self) -> &[ChatTab] {
        &self.tabs
    }

    pub fn selected_tab(&self) -> Option<&ChatTab> {
        let selected = self.selected.as_deref()?;
        self.tabs.iter().find(|tab| tab.id == selected)
    }

    pub fn selected_view(&self) -> Option<Entity<PaneChatView>> {
        let selected = self.selected.as_deref()?;
        self.view_for(selected)
    }

    pub fn leading_tab_count(&self) -> usize {
        self.leading_tab_count
    }

    pub fn set_leading_tab_count(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.leading_tab_count != count {
            self.leading_tab_count = count;
            cx.notify();
        }
    }

    pub fn translator(&self) -> Translator {
        self.translator
    }

    /// 첫 메시지 전인 탭. 이때만 CLI를 바꿀 수 있다
    pub fn is_draft(tab: &ChatTab) -> bool {
        tab.title.is_empty() && tab.conversation_id.is_none()
    }

    /// 새 탭을 만들어 고른다. 팔레트의 New chat이 부른다
    pub fn create_tab(&mut self, cx: &mut Context<Self>) {
        let Some(registry) = self.registry.clone() else {
            return;
        };
        match registry.create_tab(&self.task_id) {
            Ok(tab) => {
                self.reload_tabs(cx);
                self.select(&tab.id, cx);
            }
            Err(error) => eprintln!("[채팅] 새 채팅 탭을 만들지 못했습니다: {error}"),
        }
    }

    pub fn select(&mut self, tab_id: &str, cx: &mut Context<Self>) {
        if !self.tabs.iter().any(|tab| tab.id == tab_id) {
            return;
        }
        self.selected = Some(tab_id.to_string());
        self.needs_input_focus = true;
        cx.emit(ChatTabsEvent::SelectionChanged);
        cx.notify();
    }

    /// 터미널로 돌아간다. 채팅 화면은 숨긴 채 남겨 대화를 이어 받는다
    pub fn show_terminal(&mut self, cx: &mut Context<Self>) {
        if self.selected.take().is_none() {
            return;
        }
        cx.emit(ChatTabsEvent::SelectionChanged);
        cx.notify();
    }

    pub fn set_provider(&mut self, tab_id: &str, provider: ChatProvider, cx: &mut Context<Self>) {
        let Some(registry) = &self.registry else {
            return;
        };
        if let Err(error) = registry.set_provider(tab_id, provider) {
            eprintln!("[채팅] CLI를 바꾸지 못했습니다: {error}");
        }
        // 화면은 탭의 제공자 아이콘을 다시 그려야 하므로 지금 화면을 버리고 새로 만든다
        self.views.retain(|(id, _)| id != tab_id);
        self.needs_input_focus = true;
        self.reload_tabs(cx);
    }

    /// 응답을 만드는 중이면 확인을 받고 닫는다. 고른 탭을 닫으면 옆 채팅 탭, 없으면 터미널로 간다
    pub fn close_tab(&mut self, tab_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(registry) = self.registry.clone() else {
            return;
        };
        if !registry.is_working(tab_id) {
            self.finish_close(tab_id, &registry, cx);
            return;
        }
        let message = self.translator.translate("closeWhileWorkingTitle");
        let detail = self.translator.translate("closeWhileWorkingBody");
        let answer = confirm_action(&message, Some(&detail), window, cx);
        let tab_id = tab_id.to_string();
        self._close = Some(cx.spawn(async move |this, cx| {
            if !answer.await {
                return;
            }
            let _ = this.update(cx, |controller, cx| {
                controller.finish_close(&tab_id, &registry, cx)
            });
        }));
    }

    fn finish_close(&mut self, tab_id: &str, registry: &ChatTabRegistry, cx: &mut Context<Self>) {
        if let Err(error) = registry.close_tab(tab_id) {
            eprintln!("[채팅] 채팅 탭을 닫지 못했습니다: {error}");
            return;
        }
        let closed_index = self.tabs.iter().position(|tab| tab.id == tab_id);
        self.views.retain(|(id, _)| id != tab_id);
        self.reload_tabs(cx);
        if self.selected.as_deref() != Some(tab_id) {
            return;
        }
        let neighbor = closed_index
            .map(|index| index.min(self.tabs.len().saturating_sub(1)))
            .and_then(|index| self.tabs.get(index))
            .map(|tab| tab.id.clone());
        match neighbor {
            Some(next) => self.select(&next, cx),
            None => self.show_terminal(cx),
        }
    }

    /// 그리기 전에 부른다. 보드에서 요청한 탭을 고르고, 고른 탭의 화면을 만들어 보이고, 포커스를 옮긴다
    pub fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(requested) = self
            .registry
            .as_ref()
            .and_then(|registry| registry.take_selection(&self.task_id))
        {
            self.reload_tabs(cx);
            self.select(&requested, cx);
        }
        if let Some(selected) = self.selected.clone()
            && self.view_for(&selected).is_none()
        {
            self.open_view(&selected, window, cx);
        }
        for (tab_id, view) in self.views.clone() {
            let is_visible = self.selected.as_deref() == Some(tab_id.as_str());
            view.update(cx, |view, cx| view.set_visible(is_visible, window, cx));
        }
        if self.needs_input_focus
            && let Some(view) = self.selected_view()
        {
            self.needs_input_focus = false;
            view.update(cx, |view, cx| view.focus_input(window, cx));
        }
    }

    fn view_for(&self, tab_id: &str) -> Option<Entity<PaneChatView>> {
        self.views
            .iter()
            .find(|(id, _)| id == tab_id)
            .map(|(_, view)| view.clone())
    }

    fn open_view(&mut self, tab_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(registry), Some(client), Some(preferences)) = (
            self.registry.as_ref(),
            self.client.clone(),
            self.preferences.clone(),
        ) else {
            return;
        };
        let Ok((tab, state)) = registry.tab_state(tab_id) else {
            return;
        };
        // Codex 모델 목록은 파일을 읽어 화면 스레드에서는 비워 둔다. 버튼 글은 첫 갱신에서 모델 이름으로 바뀐다
        let empty_catalog = ChatAgentCatalog {
            provider: tab.provider,
            models: Vec::new(),
            modes: Vec::new(),
        };
        let initial_snapshot = chat_tab_snapshot(&tab, &state, &empty_catalog, self.translator);
        let props = PaneChatViewProps {
            client,
            task_id: self.task_id.clone(),
            pane_id: Some(tab.id.clone()),
            task_title: None,
            translator: Translator::new(self.translator.locale(), "taskDetail"),
            preferences,
            initial_provider: initial_snapshot.provider,
            initial_snapshot: Some(initial_snapshot),
            first_read: None,
        };
        let view = cx.new(|cx| PaneChatView::new(props, window, cx));
        self._view_events
            .push(cx.subscribe(&view, |controller, _, event, cx| match event {
                PaneChatViewEvent::OpenTerminal => controller.show_terminal(cx),
                PaneChatViewEvent::OpenHistory => cx.emit(ChatTabsEvent::OpenHistory),
            }));
        self.views.push((tab.id, view));
    }

    /// 보드에서 이 작업에 탭을 만들었으면 다음 그리기의 `sync`가 그 탭을 고르도록 다시 그린다
    fn handle_change(&mut self, cx: &mut Context<Self>) {
        self.reload_tabs(cx);
        self.forget_tabs_closed_elsewhere(cx);
        let has_request = self
            .registry
            .as_ref()
            .is_some_and(|registry| registry.has_selection_request(&self.task_id));
        if has_request {
            cx.notify();
        }
    }

    /// 모바일이나 다른 창에서 닫은 탭의 화면을 버린다. 보던 탭이 닫혔으면 터미널로 돌아간다
    fn forget_tabs_closed_elsewhere(&mut self, cx: &mut Context<Self>) {
        let tabs = &self.tabs;
        self.views
            .retain(|(tab_id, _)| tabs.iter().any(|tab| &tab.id == tab_id));
        if self.selected.is_some() && self.selected_tab().is_none() {
            self.show_terminal(cx);
        }
    }

    fn reload_tabs(&mut self, cx: &mut Context<Self>) {
        let Some(registry) = &self.registry else {
            return;
        };
        // 응답 글자마다 신호가 오므로, 탭 줄이 실제로 바뀐 때만 다시 그린다
        match registry.list_tabs(&self.task_id) {
            Ok(tabs) if tabs != self.tabs => {
                self.tabs = tabs;
                cx.notify();
            }
            Ok(_) => {}
            Err(error) => eprintln!("[채팅] 채팅 탭을 읽지 못했습니다: {error}"),
        }
    }

    /// 제목·대화 ID가 정해지거나 다른 창에서 탭을 만들면 탭 줄을 다시 읽는다
    fn watch_changes(&mut self, cx: &mut Context<Self>) {
        let Some(mut signals) = self
            .client
            .as_ref()
            .and_then(|client| client.watch_connection(&self.task_id))
        else {
            return;
        };
        self._signals = Some(cx.spawn(async move |this, cx| {
            while signals.next_signal().await.is_some() {
                if this
                    .update(cx, |controller, cx| controller.handle_change(cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}
