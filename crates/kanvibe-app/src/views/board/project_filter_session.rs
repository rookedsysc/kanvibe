//! 프로젝트 필터의 URL 쿼리와 창 세션 기억(TS `useProjectFilterParams`의 `?projects=`·sessionStorage).
//! 쿼리가 없으면 그 창에서 마지막으로 고른 프로젝트를 되살리고, 선택을 바꾸면 쿼리와 기억을 함께 바꾼다.
//! sessionStorage가 창(탭)마다 따로였으므로 기억도 창마다 둔다. 앱을 끄면 사라진다.

use std::collections::HashMap;

use gpui_kit::{App, Context, Global, Window, WindowId};

use super::BoardView;

const PROJECTS_QUERY_KEY: &str = "projects";

/// 창마다 마지막으로 선택한 프로젝트와 데스크톱을 보존한다.
#[derive(Default)]
struct ProjectFilterSessions(HashMap<WindowId, WindowFilters>);

#[derive(Clone)]
struct WindowFilters {
    projects: Option<Vec<String>>,
    desktops: Vec<String>,
}

impl Global for ProjectFilterSessions {}

#[derive(Default)]
struct StatusFilterSessions(HashMap<WindowId, Vec<kanvibe_domain::task::TaskStatus>>);
impl Global for StatusFilterSessions {}

/// 부모 창에서 연 새 창이 부모의 상태·프로젝트·데스크톱 필터를 이어받게 한다.
/// 새 창 보드는 첫 렌더에서 창 기억을 읽으므로, 창을 그리기 전에 부모의 기억을 새 창 몫으로 복사해 둔다.
/// 복사한 뒤에는 두 창의 필터가 따로 움직인다
pub fn inherit_board_filters(parent_window: WindowId, child_window: WindowId, cx: &mut App) {
    let parent_statuses = cx
        .try_global::<StatusFilterSessions>()
        .and_then(|sessions| sessions.0.get(&parent_window))
        .cloned();
    if let Some(statuses) = parent_statuses {
        cx.default_global::<StatusFilterSessions>()
            .0
            .insert(child_window, statuses);
    }
    let parent_filters = cx
        .try_global::<ProjectFilterSessions>()
        .and_then(|sessions| sessions.0.get(&parent_window))
        .cloned();
    if let Some(filters) = parent_filters {
        cx.default_global::<ProjectFilterSessions>()
            .0
            .insert(child_window, filters);
    }
}

/// 쿼리의 `projects=a,b`를 ID 목록으로 읽는다
pub(super) fn parse_selected_project_ids(search: &str) -> Option<Vec<String>> {
    super::query_value(search, PROJECTS_QUERY_KEY).map(|value| {
        value
            .split(',')
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    })
}

/// `key=value&...` 검색 문자열에서 `projects`만 바꾸거나 뺀다
fn search_with_selected_projects(search: &str, project_ids: Option<&[String]>) -> String {
    let mut pairs: Vec<String> = search
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| pair.split('=').next() != Some(PROJECTS_QUERY_KEY))
        .map(str::to_string)
        .collect();
    if let Some(project_ids) = project_ids {
        pairs.push(format!("{PROJECTS_QUERY_KEY}={}", project_ids.join(",")));
    }
    pairs.join("&")
}

impl BoardView {
    pub(super) fn replace_board_search(&mut self, search: String, cx: &mut Context<Self>) {
        if !matches!(self.screen.route.route, crate::routes::AppRoute::Board) {
            return;
        }
        let href = if search.is_empty() {
            "/".to_string()
        } else {
            format!("/?{search}")
        };
        self.screen.route.search = search;
        let navigator = self.screen.navigator.clone();
        // 렌더 중에 창 루트를 고치지 않도록 이번 갱신이 끝난 뒤에 바꾼다
        cx.defer(move |cx| navigator.replace_search(&href, cx));
    }

    /// 첫 렌더에서 창을 알게 되면 쿼리와 창 기억을 맞춘다. 쿼리가 있으면 그 선택을 기억하고, 없으면 기억을 되살려 쿼리에 쓴다
    pub(super) fn restore_project_filter_session(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.filter_window.is_some() {
            return;
        }
        let window_id = window.window_handle().window_id();
        self.filter_window = Some(window_id);
        self.filters.get_mut().statuses = cx
            .try_global::<StatusFilterSessions>()
            .and_then(|session| session.0.get(&window_id))
            .cloned()
            .unwrap_or_default();
        if let Some(saved) = cx
            .try_global::<ProjectFilterSessions>()
            .and_then(|sessions| sessions.0.get(&window_id))
        {
            self.filters.get_mut().selected_desktops = saved.desktops.clone();
            if super::query_value(&self.screen.route.search, PROJECTS_QUERY_KEY).is_none() {
                self.filters.get_mut().selected_project_ids = saved.projects.clone();
            }
        }
        self.sync_project_filter_query(cx);
    }

    pub(super) fn remember_status_filter(&self, cx: &mut Context<Self>) {
        if let Some(window_id) = self.filter_window {
            let sessions = &mut cx.default_global::<StatusFilterSessions>().0;
            if self.filters.statuses.is_empty() {
                sessions.remove(&window_id);
            } else {
                sessions.insert(window_id, self.filters.statuses.clone());
            }
        }
    }

    /// 프로젝트 선택이 바뀌면 쿼리와 창 기억도 바꾼다(TS `setSelectedProjectIds`)
    pub(super) fn sync_project_filter_query(&mut self, cx: &mut Context<Self>) {
        let Some(window_id) = self.filter_window else {
            return;
        };
        let selected = self.filters.selected_project_ids.clone();
        let sessions = &mut cx.default_global::<ProjectFilterSessions>().0;
        if selected.is_some() || !self.filters.selected_desktops.is_empty() {
            sessions.insert(
                window_id,
                WindowFilters {
                    projects: selected.clone(),
                    desktops: self.filters.selected_desktops.clone(),
                },
            );
        } else {
            sessions.remove(&window_id);
        }
        let search = search_with_selected_projects(&self.screen.route.search, selected.as_deref());
        if search != self.screen.route.search {
            self.replace_board_search(search, cx);
        }
    }

    /// 불러온 보드에 없는 프로젝트(지워졌거나 다른 데이터의 ID)는 선택에서 뺀다(TS `validProjectIds` 거르기)
    pub(super) fn drop_unknown_selected_projects(&mut self, cx: &mut Context<Self>) {
        let Some(board) = self.board.as_ref() else {
            return;
        };
        let known_projects = &board.catalog.by_id;
        if let Some(ids) = self.filters.selected_project_ids.as_deref()
            && ids.iter().any(|id| !known_projects.contains_key(id))
        {
            let mut retained = ids.to_vec();
            retained.retain(|id| known_projects.contains_key(id));
            self.filters.get_mut().selected_project_ids =
                (!retained.is_empty()).then_some(retained);
            self.sync_project_filter_query(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_projects_are_read_from_the_query() {
        assert_eq!(
            parse_selected_project_ids("taskKind=task&projects=p1,p2"),
            Some(vec!["p1".into(), "p2".into()])
        );
        assert!(parse_selected_project_ids("taskKind=task").is_none());
    }

    #[test]
    fn changing_the_selection_keeps_other_query_values() {
        let selected = ["p1".to_string(), "p2".to_string()];
        assert_eq!(
            search_with_selected_projects("taskKind=task&projects=old", Some(&selected)),
            "taskKind=task&projects=p1,p2"
        );
        assert_eq!(
            search_with_selected_projects("taskKind=task&projects=p1", None),
            "taskKind=task"
        );
    }

    #[gpui_kit::gpui::test]
    fn child_window_starts_with_the_parent_window_filters(cx: &mut gpui_kit::TestAppContext) {
        use kanvibe_domain::task::TaskStatus;
        let parent = WindowId::from(1);
        let child = WindowId::from(2);
        cx.update(|cx| {
            cx.default_global::<StatusFilterSessions>()
                .0
                .insert(parent, vec![TaskStatus::Progress, TaskStatus::Review]);
            cx.default_global::<ProjectFilterSessions>().0.insert(
                parent,
                WindowFilters {
                    projects: Some(vec!["p1".into()]),
                    desktops: vec!["dev-vm".into()],
                },
            );

            inherit_board_filters(parent, child, cx);

            assert_eq!(
                cx.global::<StatusFilterSessions>().0.get(&child),
                Some(&vec![TaskStatus::Progress, TaskStatus::Review])
            );
            let child_filters = &cx.global::<ProjectFilterSessions>().0[&child];
            assert_eq!(child_filters.projects, Some(vec!["p1".to_string()]));
            assert_eq!(child_filters.desktops, vec!["dev-vm".to_string()]);
        });
    }

    #[gpui_kit::gpui::test]
    fn child_of_an_unfiltered_window_starts_unfiltered(cx: &mut gpui_kit::TestAppContext) {
        let parent = WindowId::from(1);
        let child = WindowId::from(2);
        cx.update(|cx| {
            inherit_board_filters(parent, child, cx);

            let has_status_filter = cx
                .try_global::<StatusFilterSessions>()
                .is_some_and(|sessions| sessions.0.contains_key(&child));
            let has_project_filter = cx
                .try_global::<ProjectFilterSessions>()
                .is_some_and(|sessions| sessions.0.contains_key(&child));
            assert!(!has_status_filter && !has_project_filter);
        });
    }
}
