//! 작업 상세 탭과 단축키의 공통 순서. PR이 없는 작업에서는 다음 탭이 그 자리를 쓴다.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskDetailDockItemId {
    Overview,
    Terminal,
    Chat,
    PullRequest,
    Changes,
    LiveSessions,
    Status,
    Usage,
}

pub const TASK_DETAIL_DOCK_ITEM_IDS: [TaskDetailDockItemId; 8] = [
    TaskDetailDockItemId::Overview,
    TaskDetailDockItemId::Status,
    TaskDetailDockItemId::Terminal,
    TaskDetailDockItemId::Chat,
    TaskDetailDockItemId::PullRequest,
    TaskDetailDockItemId::Changes,
    TaskDetailDockItemId::LiveSessions,
    TaskDetailDockItemId::Usage,
];

/// 도크 툴팁과 단축키 설정 화면이 함께 쓰는 항목 이름. `translate`는 `taskDetail` 네임스페이스의 번역기다.
pub fn resolve_task_detail_dock_label(
    translate: impl Fn(&str) -> String,
    item_id: TaskDetailDockItemId,
) -> String {
    match item_id {
        TaskDetailDockItemId::Overview => translate("dockTabs.overview"),
        TaskDetailDockItemId::Terminal => translate("dockTabs.terminal"),
        TaskDetailDockItemId::Chat => translate("dockTabs.chat"),
        TaskDetailDockItemId::PullRequest => translate("dockTabs.pullRequest"),
        TaskDetailDockItemId::Changes => translate("dockTabs.changes"),
        TaskDetailDockItemId::LiveSessions => translate("dockTabs.liveSessions"),
        TaskDetailDockItemId::Status => translate("dockTabs.status"),
        TaskDetailDockItemId::Usage => translate("dockTabs.usage"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Locale, Translator};

    #[test]
    fn dock_labels_come_from_the_task_detail_messages() {
        let translator = Translator::new(Locale::En, "taskDetail");
        let labels: Vec<String> = TASK_DETAIL_DOCK_ITEM_IDS
            .into_iter()
            .map(|item_id| resolve_task_detail_dock_label(|key| translator.translate(key), item_id))
            .collect();

        assert_eq!(labels[4], "PR");
        assert!(
            labels.iter().all(|label| !label.starts_with("taskDetail.")),
            "{labels:?}"
        );
        assert_eq!(
            serde_json::to_string(&TaskDetailDockItemId::PullRequest).unwrap(),
            "\"pull-request\""
        );
    }
}
