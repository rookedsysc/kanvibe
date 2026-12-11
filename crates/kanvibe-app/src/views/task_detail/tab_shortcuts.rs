//! 작업 상세의 탭 단축키(TS `runTerminalTabCommand`). 터미널 탭 뒤에 채팅 탭이 이어지는 한 줄을 하나의 탭 목록으로 다룬다.
//! 탭 상태·명령·닫기는 공용 `TerminalTabsController`와 `ChatTabsController`가 맡는다.

use gpui_kit::{Context, Window};
use kanvibe_domain::terminal_tabs::TerminalTabShortcutCommand;

use super::TaskDetailView;
use super::layout_state::MainView;
use crate::components::terminal_tabs::TabCommand;

/// 탭 줄의 한 칸. 터미널 탭이 먼저, 채팅 탭이 그 뒤에 온다
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StripTab {
    Terminal(String),
    Chat(String),
}

/// 앞뒤·번호 이동이 고를 칸. 끝에서 돌아가고, 칸이 하나면 옮길 곳이 없다
pub(crate) fn strip_tab_target(
    strip: &[StripTab],
    current: usize,
    command: TerminalTabShortcutCommand,
) -> Option<StripTab> {
    let count = strip.len() as isize;
    let relative = |offset: isize| {
        (count >= 2).then(|| strip[(current as isize + offset).rem_euclid(count) as usize].clone())
    };
    match command {
        TerminalTabShortcutCommand::PreviousTab => relative(-1),
        TerminalTabShortcutCommand::NextTab => relative(1),
        TerminalTabShortcutCommand::GoToTab { position } => {
            strip.get(usize::from(position).saturating_sub(1)).cloned()
        }
        _ => None,
    }
}

impl TaskDetailView {
    /// 터미널이 보이지 않으면 탭 닫기는 창 닫기다(일반 앱처럼). 그 밖의 탭 명령은 탭 줄이 보일 때만 한다
    pub(crate) fn run_terminal_tab_shortcut(
        &mut self,
        command: TerminalTabShortcutCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The window owns this command even when a terminal pane has focus.
        if command == TerminalTabShortcutCommand::CloseWindow {
            cx.propagate();
            return;
        }
        let has_chat_tabs = !self.chat_tabs.read(cx).tabs().is_empty();
        let is_strip_visible = self
            .snapshot()
            .is_some_and(|snapshot| snapshot.has_terminal() || has_chat_tabs)
            && self.layout.main_view == MainView::Terminal;
        if command == TerminalTabShortcutCommand::CloseTab && !is_strip_visible {
            window.remove_window();
            return;
        }
        if !is_strip_visible {
            return;
        }
        match command {
            TerminalTabShortcutCommand::NewTab => self
                .terminal_tabs
                .update(cx, |tabs, cx| tabs.run_command(TabCommand::Create, cx)),
            TerminalTabShortcutCommand::CloseTab => self.close_shown_tab(window, cx),
            _ => {
                let (strip, current) = self.tab_strip(cx);
                if let Some(target) = strip_tab_target(&strip, current, command) {
                    self.show_strip_tab(target, cx);
                }
            }
        }
    }

    /// 지금 보이는 탭을 닫는다. 채팅 탭이 보이면 그 채팅 탭이다
    fn close_shown_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected_chat = self
            .chat_tabs
            .read(cx)
            .selected_tab()
            .map(|tab| tab.id.clone());
        if let Some(chat_id) = selected_chat {
            self.chat_tabs.update(cx, |chat_tabs, cx| {
                chat_tabs.close_tab(&chat_id, window, cx)
            });
            return;
        }
        let active = self
            .terminal_tabs
            .read(cx)
            .state()
            .active_tab()
            .map(|tab| tab.id.clone());
        if let Some(tab_id) = active {
            self.terminal_tabs
                .update(cx, |tabs, cx| tabs.close_tab(&tab_id, window, cx));
        }
    }

    /// 한 줄의 탭 목록과 지금 보이는 칸의 위치
    fn tab_strip(&self, cx: &Context<Self>) -> (Vec<StripTab>, usize) {
        let terminal_tabs = &self.terminal_tabs.read(cx).state().tabs;
        let chat_tabs = self.chat_tabs.read(cx);
        let selected_chat = chat_tabs.selected_tab().map(|tab| tab.id.as_str());
        let mut strip: Vec<StripTab> = terminal_tabs
            .iter()
            .map(|tab| StripTab::Terminal(tab.id.clone()))
            .collect();
        strip.extend(
            chat_tabs
                .tabs()
                .iter()
                .map(|tab| StripTab::Chat(tab.id.clone())),
        );
        let current = match selected_chat {
            Some(chat_id) => strip
                .iter()
                .position(|tab| tab == &StripTab::Chat(chat_id.to_string())),
            None => terminal_tabs.iter().position(|tab| tab.is_active),
        };
        (strip, current.unwrap_or(0))
    }

    fn show_strip_tab(&mut self, target: StripTab, cx: &mut Context<Self>) {
        match target {
            StripTab::Chat(chat_id) => self
                .chat_tabs
                .update(cx, |chat_tabs, cx| chat_tabs.select(&chat_id, cx)),
            StripTab::Terminal(tab_id) => {
                self.chat_tabs
                    .update(cx, |chat_tabs, cx| chat_tabs.show_terminal(cx));
                let is_active = self
                    .terminal_tabs
                    .read(cx)
                    .state()
                    .active_tab()
                    .is_some_and(|tab| tab.id == tab_id);
                if !is_active {
                    self.terminal_tabs.update(cx, |tabs, cx| {
                        tabs.run_command(TabCommand::Select(tab_id), cx)
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip() -> Vec<StripTab> {
        vec![
            StripTab::Terminal("t1".into()),
            StripTab::Terminal("t2".into()),
            StripTab::Chat("c1".into()),
        ]
    }

    #[test]
    fn next_from_the_last_terminal_tab_goes_to_the_first_chat_tab_and_wraps_back() {
        let next = TerminalTabShortcutCommand::NextTab;
        assert_eq!(
            strip_tab_target(&strip(), 1, next),
            Some(StripTab::Chat("c1".into()))
        );
        assert_eq!(
            strip_tab_target(&strip(), 2, next),
            Some(StripTab::Terminal("t1".into()))
        );
        let previous = TerminalTabShortcutCommand::PreviousTab;
        assert_eq!(
            strip_tab_target(&strip(), 0, previous),
            Some(StripTab::Chat("c1".into()))
        );
    }

    #[test]
    fn numbered_shortcuts_count_chat_tabs_after_terminal_tabs() {
        let third = TerminalTabShortcutCommand::GoToTab { position: 3 };
        assert_eq!(
            strip_tab_target(&strip(), 0, third),
            Some(StripTab::Chat("c1".into()))
        );
        let fourth = TerminalTabShortcutCommand::GoToTab { position: 4 };
        assert_eq!(strip_tab_target(&strip(), 0, fourth), None);
    }

    #[test]
    fn a_single_tab_has_nowhere_to_move() {
        let single = vec![StripTab::Chat("c1".into())];
        assert_eq!(
            strip_tab_target(&single, 0, TerminalTabShortcutCommand::NextTab),
            None
        );
    }
}
