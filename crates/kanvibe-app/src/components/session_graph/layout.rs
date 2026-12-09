//! Graph layout is independent of the camera. Preview text fits within a fixed
//! card so a new line never moves an unrelated branch.
use super::{SessionFilter, SessionScope, preview::BranchUpdate};
use crate::qa::options::parse_iso_utc_ms;
use crate::views::task_detail::saved_project_color;
use kanvibe_ai::pane_chat::snapshot::PaneChatAgentActivity;
use kanvibe_ai::providers::AiSessionProvider;
use kanvibe_ai::sub_agents::SubAgentLocator;
use kanvibe_ai::types::{AgentCallNode, AggregatedAiMessage};
use kanvibe_domain::session_sort::{SessionSortKey, SessionSortValues, compare_sessions};
use kanvibe_services::project::ports::SubAgentMessagesRequest;
use kanvibe_services::project::session_graph::{SessionGraphBinding, SessionGraphSnapshot};
use std::collections::{HashMap, HashSet};

/// 하위 에이전트 노드의 대화를 읽을 task와 조회 조건
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SubAgentMessagesTarget {
    pub task_id: String,
    pub request: SubAgentMessagesRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum NodeId {
    Project(String),
    Task(String),
    Pane(String, String),
    Child(String, String, String, String),
}

#[derive(Clone, Default, Copy, Debug)]
pub(super) struct Box2 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Box2 {
    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

#[derive(Clone)]
pub(super) struct Node {
    pub id: NodeId,
    pub parent: Option<usize>,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
    /// 프로젝트 노드 제목을 칠할 프로젝트 색. 프로젝트가 아닌 노드는 없다
    pub project_color: Option<String>,
    pub pane: Option<SessionGraphBinding>,
    pub children: Vec<usize>,
    pub preview: Vec<AggregatedAiMessage>,
    /// 하위 에이전트 노드가 가리키는 대화. "전체 보기"가 이것으로 하위 대화를 읽는다
    pub sub_agent: Option<SubAgentMessagesTarget>,
    project: String,
    agent: String,
    status: &'static str,
    last_activity: Option<i64>,
    /// 사용자가 아래 모서리를 끌어 정한 카드 높이. 없으면 기본 높이다
    dragged_height: Option<f32>,
    pub bounds: Box2,
}

/// A prefix maximum lets viewport queries skip earlier vertical intervals, including long edges.
#[derive(Default)]
struct VerticalIndex(Vec<(f32, f32, usize)>);
impl VerticalIndex {
    fn from_intervals(intervals: impl Iterator<Item = (f32, f32, usize)>) -> Self {
        let mut rows = intervals.collect::<Vec<_>>();
        rows.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = f32::NEG_INFINITY;
        for row in &mut rows {
            end = end.max(row.1);
            row.1 = end;
        }
        Self(rows)
    }
    fn candidates(&self, view: Box2) -> impl Iterator<Item = usize> + '_ {
        let lo = self.0.partition_point(|r| r.1 < view.y);
        let hi = self.0.partition_point(|r| r.0 <= view.y + view.h);
        self.0[lo..hi].iter().map(|r| r.2)
    }
}

impl Node {
    fn sort_values(&self) -> SessionSortValues<'_> {
        let id = match &self.id {
            NodeId::Project(id)
            | NodeId::Task(id)
            | NodeId::Pane(_, id)
            | NodeId::Child(_, _, _, id) => id,
        };
        SessionSortValues {
            id,
            title: &self.title,
            project: &self.project,
            agent: &self.agent,
            status: self.status,
            last_activity_at: self.last_activity,
        }
    }
}

pub(super) struct Layout {
    pub column_origins: [f32; 4],
    pub child_count: usize,
    pub session_count: usize,
    pub nodes: Vec<Node>,
    pub visible: Vec<usize>,
    pub order: HashMap<NodeId, usize>,
    pub roots: Vec<usize>,
    cards: VerticalIndex,
    wires: VerticalIndex,
    pub width: f32,
    pub height: f32,
}
impl Layout {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        source: &SessionGraphSnapshot,
        scope: &SessionScope,
        trees: &HashMap<NodeId, BranchUpdate>,
        collapsed: &HashSet<NodeId>,
        card_heights: &HashMap<NodeId, f32>,
        agent_column_width: Option<f32>,
        filter: SessionFilter,
        sort: &[SessionSortKey],
        view_width: f32,
    ) -> Self {
        let mut this = Self {
            column_origins: [0.; 4],
            child_count: 0,
            session_count: 0,
            nodes: vec![],
            visible: vec![],
            order: HashMap::new(),
            roots: vec![],
            cards: Default::default(),
            wires: Default::default(),
            width: 0.,
            height: 0.,
        };
        let mut project_nodes = HashMap::new();
        let mut task_nodes = HashMap::new();
        let projects: HashMap<_, _> = source.projects.iter().map(|p| (&p.id, p)).collect();
        let tasks: HashMap<_, _> = source.tasks.iter().map(|t| (&t.id, t)).collect();
        let mut roots = vec![];
        for binding in &source.bindings {
            if !scope.includes(binding) {
                continue;
            }
            let Some(task) = tasks.get(&binding.task_id) else {
                continue;
            };
            let Some(project) = projects.get(&binding.project_id) else {
                continue;
            };
            let Some(pane_id) = binding.pane.pane_id.as_ref() else {
                continue;
            };
            let key = NodeId::Pane(task.id.clone(), pane_id.clone());
            let tree = trees.get(&key);
            if !filter.includes(tree.and_then(|branch| branch.activity)) {
                continue;
            }
            let project_index = *project_nodes.entry(&project.id).or_insert_with(|| {
                let index = this.add(
                    None,
                    NodeId::Project(project.id.clone()),
                    project.name.clone(),
                    None,
                );
                this.nodes[index].icon = project.icon_data_url.clone();
                this.nodes[index].project_color = Some(saved_project_color(project));
                roots.push(index);
                index
            });
            let task_index = *task_nodes.entry(&task.id).or_insert_with(|| {
                this.add(
                    Some(project_index),
                    NodeId::Task(task.id.clone()),
                    task.title.clone(),
                    task.branch_name.clone(),
                )
            });
            let dragged_height = card_heights.get(&key).copied();
            let index = this.add(
                Some(task_index),
                key,
                binding.pane.provider.id().to_string(),
                Some(binding.pane.window_name.clone()),
            );
            this.nodes[index].dragged_height = dragged_height;
            this.nodes[index].pane = Some(binding.clone());
            this.nodes[project_index].project = project.name.clone();
            this.nodes[task_index].project = project.name.clone();
            this.nodes[index].project = project.name.clone();
            this.nodes[index].agent = binding.pane.provider.label().to_owned();
            this.nodes[index].last_activity = tree.and_then(|t| t.last_activity);
            this.nodes[index].status = match tree.and_then(|t| t.activity) {
                Some(PaneChatAgentActivity::Working) => "running",
                Some(PaneChatAgentActivity::Idle) => "waiting",
                _ => "unknown",
            };
            if let Some(branch) = tree
                && let Some(graph) = &branch.graph
            {
                let mut seen = HashSet::new();
                this.add_children(
                    &graph.roots,
                    index,
                    (graph.provider, &graph.session_id),
                    (
                        &task.id,
                        pane_id,
                        branch.launch.as_deref().unwrap_or(&graph.session_id),
                    ),
                    &mut seen,
                );
            }
        }
        // Children are added after their parent. Propagate the newest verified time
        // to each branch, then sort siblings only.
        for i in (0..this.nodes.len()).rev() {
            if let Some(parent) = this.nodes[i].parent {
                this.nodes[parent].last_activity = this.nodes[parent]
                    .last_activity
                    .max(this.nodes[i].last_activity);
            }
            let mut children = std::mem::take(&mut this.nodes[i].children);
            children.sort_by(|&a, &b| {
                compare_sessions(
                    &this.nodes[a].sort_values(),
                    &this.nodes[b].sort_values(),
                    sort,
                )
            });
            this.nodes[i].children = children;
        }
        roots.sort_by(|&a, &b| {
            compare_sessions(
                &this.nodes[a].sort_values(),
                &this.nodes[b].sort_values(),
                sort,
            )
        });
        let widths = [
            (view_width * 0.14).clamp(130., 180.),
            (view_width * 0.2).clamp(168., 240.),
            // 사용자가 에이전트 카드 오른쪽 모서리를 끌어 정한 폭이 있으면 화면 폭 대신 그것을 쓴다
            agent_column_width.unwrap_or((view_width * 0.29).clamp(244., 350.)),
            (view_width * 0.24).clamp(218., 300.),
        ];
        let gap = (view_width * 0.026).clamp(20., 34.);
        let mut x = 12.;
        for (origin, width) in this.column_origins.iter_mut().zip(widths) {
            *origin = x;
            x += width + gap;
        }
        let mut y = 34.;
        for &index in &roots {
            y = this.place(index, (12., y), 0, &widths, gap, collapsed) + 18.;
        }
        this.roots = roots;
        this.cards = VerticalIndex::from_intervals(this.visible.iter().map(|&i| {
            let b = this.nodes[i].bounds;
            (b.y, b.y + b.h, i)
        }));
        this.wires = VerticalIndex::from_intervals(this.visible.iter().filter_map(|&i| {
            let p = this.nodes[this.nodes[i].parent?].bounds;
            let b = this.nodes[i].bounds;
            Some((p.y.min(b.y) + 21., p.y.max(b.y) + 23., i))
        }));
        this
    }

    pub fn cards_in(&self, view: Box2) -> impl Iterator<Item = usize> + '_ {
        self.cards
            .candidates(view)
            .filter(move |&i| self.nodes[i].bounds.overlaps(view))
    }
    pub fn edges_in(&self, view: Box2) -> impl Iterator<Item = usize> + '_ {
        self.wires.candidates(view)
    }
    fn add(
        &mut self,
        parent: Option<usize>,
        id: NodeId,
        title: String,
        subtitle: Option<String>,
    ) -> usize {
        let index = self.nodes.len();
        self.child_count += usize::from(matches!(id, NodeId::Child(..)));
        self.session_count += usize::from(matches!(id, NodeId::Pane(..)));
        self.nodes.push(Node {
            id,
            parent,
            title,
            subtitle,
            icon: None,
            project_color: None,
            pane: None,
            children: vec![],
            preview: vec![],
            sub_agent: None,
            project: String::new(),
            agent: String::new(),
            status: "unknown",
            last_activity: None,
            dragged_height: None,
            bounds: Box2::default(),
        });
        if let Some(p) = parent {
            self.nodes[p].children.push(index);
        }
        index
    }
    fn add_children(
        &mut self,
        children: &[AgentCallNode],
        parent: usize,
        conversation: (AiSessionProvider, &str),
        scope: (&str, &str, &str),
        seen: &mut HashSet<String>,
    ) {
        for child in children {
            if !seen.insert(child.id.clone()) {
                continue;
            }
            let id = NodeId::Child(
                scope.0.into(),
                scope.1.into(),
                scope.2.into(),
                child.id.clone(),
            );
            let index = self.add(
                Some(parent),
                id,
                child
                    .task
                    .clone()
                    .or_else(|| child.agent_type.clone())
                    .unwrap_or_else(|| child.id.clone()),
                child.skill.clone().or_else(|| child.agent_type.clone()),
            );
            self.nodes[index].preview = child
                .preview
                .iter()
                .map(super::preview::bounded_message)
                .collect();
            self.nodes[index].sub_agent = Some(SubAgentMessagesTarget {
                task_id: scope.0.to_string(),
                request: SubAgentMessagesRequest {
                    provider: conversation.0,
                    parent_session_id: conversation.1.to_string(),
                    parent_source_ref: None,
                    locator: SubAgentLocator::AgentId(child.id.clone()),
                },
            });
            self.nodes[index].project = self.nodes[parent].project.clone();
            self.nodes[index].agent = child
                .agent_type
                .clone()
                .unwrap_or_else(|| self.nodes[parent].agent.clone());
            self.nodes[index].status = if child.ended_at.is_some() {
                "completed"
            } else {
                "running"
            };
            self.nodes[index].last_activity = child
                .ended_at
                .as_deref()
                .or(child.started_at.as_deref())
                .and_then(parse_iso_utc_ms);
            self.add_children(&child.children, index, conversation, scope, seen);
        }
    }
    fn place(
        &mut self,
        index: usize,
        origin: (f32, f32),
        depth: usize,
        widths: &[f32; 4],
        gap: f32,
        collapsed: &HashSet<NodeId>,
    ) -> f32 {
        let (x, y) = origin;
        let width = widths[depth.min(3)];
        let h = match self.nodes[index].id {
            NodeId::Pane(..) => self.nodes[index]
                .dragged_height
                .unwrap_or(if widths[2] <= 244. { 420. } else { 366. }),
            NodeId::Child(..) => {
                if self.nodes[index].preview.is_empty() {
                    108.
                } else {
                    184.
                }
            }
            _ => 68.,
        };
        self.nodes[index].bounds = Box2 { x, y, w: width, h };
        self.order
            .insert(self.nodes[index].id.clone(), self.visible.len());
        self.visible.push(index);
        self.width = self.width.max(x + width);
        self.height = self.height.max(y + h);
        let mut bottom = y;
        if !collapsed.contains(&self.nodes[index].id) {
            let children = self.nodes[index].children.clone();
            for child in children {
                bottom = self.place(
                    child,
                    (x + width + gap, bottom),
                    depth + 1,
                    widths,
                    gap,
                    collapsed,
                ) + 10.;
            }
        }
        (y + h).max(bottom - 10.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_ai::types::{AgentCallGraph, AiMessageRole};
    use serde_json::json;

    fn one_pane() -> SessionGraphSnapshot {
        serde_json::from_value(json!({
            "projects": [{ "id": "p1", "name": "Project", "repoPath": "/repo", "defaultBranch": "main",
                "isWorktree": false, "createdAt": "" }],
            "tasks": [{ "id": "t1", "title": "Task", "projectId": "p1", "status": "progress",
                "createdAt": "", "updatedAt": "" }],
            "bindings": [{ "taskId": "t1", "projectId": "p1", "pane": { "provider": "claude", "paneId": "%1",
                "sessionName": "t1", "windowId": "@1", "windowName": "Claude", "worktreePath": "/repo" } }],
        }))
        .expect("graph fixture")
    }

    // 사용자가 끌어 바꾼 에이전트 카드 높이가 배치에 쓰이고, 바꾸지 않은 카드는 기본 높이다
    #[test]
    fn a_pane_card_takes_the_height_the_user_dragged_it_to() {
        let pane = NodeId::Pane("t1".into(), "%1".into());
        let build = |heights: &HashMap<NodeId, f32>| {
            Layout::build(
                &one_pane(),
                &SessionScope::All,
                &HashMap::new(),
                &HashSet::new(),
                heights,
                None,
                SessionFilter::All,
                &[],
                1200.,
            )
        };
        let height_of = |layout: &Layout| {
            layout
                .nodes
                .iter()
                .find(|node| node.id == pane)
                .expect("pane node")
                .bounds
                .h
        };

        let resized = build(&HashMap::from([(pane.clone(), 600.)]));
        let untouched = build(&HashMap::new());

        assert_eq!(height_of(&resized), 600.);
        assert!(resized.height >= 34. + 600.);
        assert_eq!(height_of(&untouched), 366.);
    }

    // 사용자가 끌어 바꾼 에이전트 열 폭이 그 열의 카드 폭이 되고, 오른쪽 하위 에이전트 열은 그만큼 밀린다
    #[test]
    fn a_dragged_agent_column_width_widens_its_cards_and_moves_the_next_column() {
        let pane = NodeId::Pane("t1".into(), "%1".into());
        let build = |agent_column_width: Option<f32>| {
            Layout::build(
                &one_pane(),
                &SessionScope::All,
                &HashMap::new(),
                &HashSet::new(),
                &HashMap::new(),
                agent_column_width,
                SessionFilter::All,
                &[],
                1200.,
            )
        };
        let width_of = |layout: &Layout| {
            layout
                .nodes
                .iter()
                .find(|node| node.id == pane)
                .expect("pane node")
                .bounds
                .w
        };

        let widened = build(Some(600.));
        let untouched = build(None);

        assert_eq!(width_of(&widened), 600.);
        let next_column_shift = (widened.column_origins[3] - widened.column_origins[2])
            - (untouched.column_origins[3] - untouched.column_origins[2]);
        assert!((next_column_shift - (600. - width_of(&untouched))).abs() < 0.01);
        assert_eq!(width_of(&untouched), 348.);
    }

    // 하위 에이전트 노드는 자기 대화의 마지막 메시지를 미리보기로, 부모 대화와 노드 id를 "전체 보기" 조회 조건으로 갖는다
    #[test]
    fn a_child_node_keeps_its_preview_messages_and_the_request_that_opens_its_conversation() {
        let preview = vec![
            AggregatedAiMessage::plain(AiMessageRole::User, None, "main 함수를 찾아"),
            AggregatedAiMessage::plain(AiMessageRole::Assistant, None, "main.rs에 있습니다."),
        ];
        let graph = AgentCallGraph {
            provider: AiSessionProvider::Claude,
            session_id: "parent-session".into(),
            started_at: None,
            read_at: "2026-01-01T00:00:00.000Z".into(),
            roots: vec![AgentCallNode {
                id: "agent-a1".into(),
                preview: preview.clone(),
                agent_type: Some("Explore".into()),
                skill: None,
                task: Some("코드 조사".into()),
                started_at: None,
                ended_at: Some("2026-01-01T00:00:00.000Z".into()),
                children: vec![],
            }],
        };
        let pane = NodeId::Pane("t1".into(), "%1".into());
        let trees = HashMap::from([(
            pane,
            BranchUpdate {
                launch: None,
                graph: Some(graph),
                last_activity: None,
                activity: None,
            },
        )]);

        let layout = Layout::build(
            &one_pane(),
            &SessionScope::All,
            &trees,
            &HashSet::new(),
            &HashMap::new(),
            None,
            SessionFilter::All,
            &[],
            1200.,
        );

        let child = layout
            .nodes
            .iter()
            .find(|node| matches!(node.id, NodeId::Child(..)))
            .expect("child node");
        assert_eq!(child.preview, preview);
        let target = child.sub_agent.as_ref().expect("open target");
        assert_eq!(target.task_id, "t1");
        assert_eq!(
            target.request,
            SubAgentMessagesRequest {
                provider: AiSessionProvider::Claude,
                parent_session_id: "parent-session".into(),
                parent_source_ref: None,
                locator: SubAgentLocator::AgentId("agent-a1".into()),
            }
        );
    }
}
