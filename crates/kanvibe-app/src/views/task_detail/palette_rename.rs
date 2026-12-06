//! 커맨드 팔레트의 이름 바꾸기 명령(pane·터미널 탭·작업 제목·작업 설명). 팔레트는 지금 값을 받아 입력란을 채우고,
//! 입력을 마치면 이 화면이 저장한다. 설명은 여러 줄이라 팔레트 입력 대신 개요 패널의 설명 편집을 연다.

use gpui_kit::{Context, Window};
use kanvibe_domain::task::SessionType;
use kanvibe_services::kanban::TaskUpdate;

use super::TaskDetailView;
use super::dock_commands::show_alert;
use super::layout_state::DetailPanel;
use super::status_move::{KANBAN_SERVICE_UNAVAILABLE, kanban_service};
use crate::components::terminal_tabs::{TabCommand, renamed_tab_name};
use crate::views::settings::service_call::{call_service, failure};

/// 이름을 바꿀 대상
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameTarget {
    Pane,
    Tab,
    Title,
    Description,
}

impl TaskDetailView {
    /// 입력란에 채울 지금 값. 바꿀 대상이 없으면(작업을 읽기 전, 터미널 없음, 이름을 붙일 수 없는 pane) `None`이다
    pub fn palette_rename_value(&self, target: RenameTarget, cx: &gpui_kit::App) -> Option<String> {
        let snapshot = self.snapshot()?;
        match target {
            RenameTarget::Title => Some(snapshot.task.title.clone()),
            RenameTarget::Description => {
                Some(snapshot.task.description.clone().unwrap_or_default())
            }
            RenameTarget::Tab => {
                let tabs = self.terminal_tabs.read(cx).state();
                snapshot
                    .has_terminal()
                    .then(|| tabs.active_tab().map(|tab| tab.name.clone()))
                    .flatten()
            }
            RenameTarget::Pane => {
                let is_multiplexer = matches!(
                    snapshot.task.session_type,
                    Some(SessionType::Tmux | SessionType::Zellij | SessionType::Herdr)
                );
                let layer = self.pane_chat.as_ref().filter(|_| is_multiplexer)?;
                let (_, name) = layer.read(cx).active_pane_name()?;
                Some(name.unwrap_or_default())
            }
        }
    }

    /// 팔레트에서 고른 이름 바꾸기를 실행한다. 설명은 `name` 없이 편집 칸을 연다
    pub fn run_palette_rename(
        &mut self,
        target: RenameTarget,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            RenameTarget::Title => self.save_title_from_palette(name, window, cx),
            RenameTarget::Tab => self.rename_active_tab(name, cx),
            RenameTarget::Pane => {
                let name = name.trim();
                if name.is_empty() {
                    return;
                }
                if let Some(layer) = self.pane_chat.clone() {
                    let name = name.to_string();
                    layer.update(cx, |layer, cx| layer.rename_active_pane(name, window, cx));
                }
            }
            RenameTarget::Description => self.open_description_edit_from_palette(window, cx),
        }
    }

    fn rename_active_tab(&mut self, name: &str, cx: &mut Context<Self>) {
        let tabs = self.terminal_tabs.read(cx).state();
        let Some(tab_id) = tabs.active_tab().map(|tab| tab.id.clone()) else {
            return;
        };
        let Some(name) = renamed_tab_name(&tabs.tabs, &tab_id, name) else {
            return;
        };
        self.terminal_tabs.update(cx, |tabs, cx| {
            tabs.run_command(TabCommand::Rename(tab_id, name), cx)
        });
    }

    /// 앞뒤 공백을 뺀 제목이 비었거나 그대로면 저장하지 않는다
    fn save_title_from_palette(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let title = name.trim().to_string();
        let current = self.snapshot().map(|snapshot| snapshot.task.title.as_str());
        if title.is_empty() || current == Some(title.as_str()) {
            return;
        }
        let service = kanban_service(cx);
        let task_id = self.task_id.clone();
        let arguments = serde_json::json!([task_id, { "title": title }]).to_string();
        let save = call_service(cx, "kanban.updateTask", arguments, move || {
            let service = service.ok_or_else(|| failure(KANBAN_SERVICE_UNAVAILABLE))?;
            let update = TaskUpdate {
                title: Some(title),
                description: None,
                priority: None,
            };
            service.update_task(&task_id, &update).map_err(failure)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = save.await;
            let _ = this.update_in(cx, |view, window, cx| match result {
                Ok(saved) => view.apply_saved_task(saved, cx),
                Err(failure) => {
                    let message = view
                        .common
                        .translate_with("saveFailed", &[("reason", &failure.display_message())]);
                    show_alert(&message, window, cx);
                }
            });
        })
        .detach();
    }

    /// 개요 패널을 열고 설명 편집 칸에 포커스한다. 이미 열린 패널은 닫지 않는다
    fn open_description_edit_from_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layout.visible_panel(self.has_task()) != Some(DetailPanel::Overview) {
            self.run_dock_command(
                super::layout_state::DockCommand::TogglePanel(DetailPanel::Overview),
                window,
                cx,
            );
        }
        self.begin_description_edit(false, window, cx);
    }
}
