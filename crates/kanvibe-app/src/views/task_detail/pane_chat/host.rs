//! 작업 상세 화면이 pane 채팅 층을 붙이는 자리(TS `Terminal.tsx`가 `TerminalPaneChatLayer`에 넘기던 값).
//! 층은 터미널 뷰와 같은 작업·탭으로 만들고, 터미널이 연결되어 보일 때만 보인다고 알린다.

use gpui_kit::{
    App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Styled, Window, div,
};

use super::super::TaskDetailView;
use super::super::layout_state::{DockCommand, MainView};
use super::backend::RuntimePaneChatBackend;
use super::client::PaneChatClient;
use super::layer::{PaneChatLayer, PaneChatLayerEvent, PaneChatLayerProps, TerminalChatGrid};
use crate::components::terminal_view::TerminalTarget;
use crate::components::terminal_view::paint::measure_cell_size;
use crate::qa::targets::{QaTargetBehavior, QaTargetDescription, qa_target_layer_with};
use crate::shortcuts::SendTerminalPrefix;

/// prefix 뒤 키를 멀티플렉서가 처리할 틈. 이만큼 기다린 뒤 읽어야 바뀐 배치를 받는다
const LAYOUT_KEY_SETTLE_DELAY: std::time::Duration = std::time::Duration::from_millis(30);

/// 재생 상태 정의가 터미널 화면을 가리키는 TS DOM 선택자(`.xterm-screen`). 터미널 영역 전체를 그 선택자의 대상으로 남긴다
pub fn terminal_screen_target() -> impl IntoElement {
    div().absolute().inset_0().child(qa_target_layer_with(
        QaTargetDescription {
            role: "generic",
            name: String::new().into(),
            text: String::new().into(),
        },
        QaTargetBehavior {
            selector: Some(".xterm-screen".into()),
            ..QaTargetBehavior::default()
        },
    ))
}

impl TaskDetailView {
    pub(in super::super) fn new_pane_chat_layer(
        &self,
        target: &TerminalTarget,
        cx: &mut Context<Self>,
    ) -> Entity<PaneChatLayer> {
        let props = PaneChatLayerProps {
            client: PaneChatClient::new(RuntimePaneChatBackend::from_app(cx)),
            task_id: target.task_id.clone(),
            terminal_tab_id: target.tab_id.clone(),
            task_title: self.snapshot().map(|snapshot| snapshot.task.title.clone()),
            translator: self.translator,
            focus_scope: Some(self.focus_handle.clone()),
        };
        cx.new(|cx| PaneChatLayer::new(props, cx))
    }

    /// 터미널 칸 영역. 터미널이 연결되어 한 번 그려진 뒤에만 있다. 폭은 터미널 뷰가 칸을 그린 폭을 그대로 쓴다
    fn terminal_chat_grid(&self, window: &Window, cx: &App) -> Option<TerminalChatGrid> {
        let terminal = self.terminal.as_ref()?.read(cx);
        let width = terminal.grid_width()?;
        let (columns, rows) = terminal.read_screen(|screen| (screen.columns(), screen.rows()))?;
        let cell = measure_cell_size(window);
        Some(TerminalChatGrid {
            header_height: terminal.pane_header_height()?,
            columns,
            rows,
            width,
            height: cell.height * rows as f32,
        })
    }

    /// 그릴 때마다 층에 터미널이 보이는지와 칸 영역을 알린다. 기록 화면으로 바꾸면 층은 숨는다
    pub(in super::super) fn sync_pane_chat_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(layer) = self.pane_chat.clone() else {
            return;
        };
        let active_tab_label = self.terminal_tabs.read(cx).active_tab_label();
        layer.update(cx, |layer, cx| {
            layer.set_active_tab_label(active_tab_label, cx)
        });
        if self._pane_chat_events.is_none() {
            self._pane_chat_events = Some(cx.subscribe_in(
                &layer,
                window,
                |view, layer, event, window, cx| match event {
                    PaneChatLayerEvent::LayoutRead => {
                        if let Some(layout) = layer.read(cx).layout().cloned() {
                            view.terminal_tabs
                                .update(cx, |tabs, cx| tabs.follow_active_tab_layout(&layout, cx));
                        }
                        if let Some(term) = &view.terminal {
                            let prefixes = layer.read(cx).terminal_prefixes().to_vec();
                            term.update(cx, |term, cx| {
                                term.set_multiplexer_prefixes(prefixes);
                                term.release_frame_hold(cx);
                            });
                        }
                    }
                    PaneChatLayerEvent::PaneHeadersChanged => {
                        if let Some(term) = &view.terminal {
                            let headers = layer.read(cx).pane_headers.clone();
                            term.update(cx, |term, cx| term.set_pane_headers(headers, cx));
                        }
                    }
                    PaneChatLayerEvent::ReturnToTerminal => view.focus_terminal(window, cx),
                    PaneChatLayerEvent::OpenHistory => {
                        view.run_dock_command(DockCommand::ToggleHistory, window, cx)
                    }
                    PaneChatLayerEvent::ActivePaneChanged => {
                        let is_terminal_focused = view
                            .terminal
                            .as_ref()
                            .is_some_and(|terminal| terminal.focus_handle(cx).is_focused(window));
                        layer.update(cx, |layer, cx| {
                            layer.follow_active_pane(is_terminal_focused, window, cx)
                        });
                    }
                },
            ));
        }
        // 숨긴 탭의 층은 읽기·주기 조회를 멈춘다. 다시 고르면 그 탭의 채팅 상태로 다시 읽는다
        for (_, hidden) in self.hidden_pane_chats.clone() {
            hidden.update(cx, |layer, cx| {
                layer.set_visibility(false, None, window, cx)
            });
        }
        let grid = self.terminal_chat_grid(window, cx);
        let is_visible = self.layout.main_view == MainView::Terminal && grid.is_some();
        layer.update(cx, |layer, cx| {
            layer.set_visibility(is_visible, grid, window, cx)
        });
    }

    pub(in super::super) fn is_pane_chat_focused(&self, cx: &App) -> bool {
        self.pane_chat
            .as_ref()
            .is_some_and(|layer| layer.read(cx).is_chat_focused())
    }

    pub(in super::super) fn focus_pane_chat(&self, window: &mut Window, cx: &mut App) {
        if let Some(layer) = self.pane_chat.as_ref() {
            layer.update(cx, |layer, cx| layer.focus_chat(window, cx));
        }
    }

    pub(in super::super) fn toggle_terminal_keyboard_focus(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.layout.main_view != MainView::Terminal
            || self
                .layout
                .visible_panel(self.snapshot().is_some())
                .is_some()
            || self.pane_route.blocks_input()
        {
            return;
        }
        if let Some(terminal) = &self.terminal {
            let focus = terminal.focus_handle(cx);
            if focus.is_focused(window) {
                self.focus_pane_chat(window, cx);
            } else if self.is_pane_chat_focused(cx) {
                terminal.update(cx, |terminal, cx| terminal.focus_from_chat(window, cx));
            }
        }
    }

    /// 채팅 입력란에서 누른 멀티플렉서 prefix를 터미널로 보내고 키보드를 터미널로 옮긴다
    pub(in super::super) fn send_terminal_prefix_from_chat(
        &self,
        prefix: &SendTerminalPrefix,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(terminal) = &self.terminal {
            terminal.update(cx, |terminal, cx| {
                terminal.send_prefix_from_chat(&prefix.keystroke, window, cx)
            });
        }
    }

    /// prefix 뒤의 키 하나가 터미널로 갔다. 활성 pane을 다시 읽어 채팅 pane이면 입력란으로 돌아온다
    pub(in super::super) fn follow_active_pane_after_prefix(&self, cx: &mut App) {
        if let Some(layer) = &self.pane_chat {
            layer.update(cx, |layer, cx| layer.follow_active_pane_after_prefix(cx));
        }
    }

    /// 터미널에서 prefix 뒤 키를 보냈다. 멀티플렉서가 그 키를 처리할 틈을 두고 배치를 다시 읽는다
    pub(in super::super) fn refresh_pane_layout_after_key(&self, cx: &mut App) {
        if let Some(layer) = &self.pane_chat {
            layer.update(cx, |layer, cx| {
                layer.refresh_layout_soon(LAYOUT_KEY_SETTLE_DELAY, cx)
            });
        }
    }

    /// 탭을 고르거나 터미널 크기가 바뀌어 pane 배치가 다시 짜인다. 새 배치가 오기 전에 옛 머리줄과 새 화면이
    /// 섞여 보이지 않게 터미널 화면을 멈춘다. 배치를 읽는 층이 없으면 놓아 줄 쪽도 없어 멈추지 않는다
    pub(in super::super) fn hold_terminal_until_layout_read(&self, cx: &mut App) {
        if let (Some(_), Some(terminal)) = (&self.pane_chat, &self.terminal) {
            terminal.update(cx, |terminal, cx| terminal.hold_frame(cx));
        }
    }

    /// 멀티플렉서가 탭 고르기를 마쳐 새 배치가 이미 정해졌다. 기다리지 않고 바로 읽는다
    pub(in super::super) fn refresh_pane_layout_after_tab_select(&self, cx: &mut App) {
        if let Some(layer) = &self.pane_chat {
            layer.update(cx, |layer, cx| {
                layer.refresh_layout_soon(std::time::Duration::ZERO, cx)
            });
        }
    }

    /// `Mod+Shift+J`(공용 단축키 `terminalToggleChat`)
    pub(in super::super) fn toggle_pane_chat(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(layer) = self.pane_chat.clone() {
            layer.update(cx, |layer, cx| layer.toggle(None, window, cx));
        }
    }
}
