//! A live pane belongs to a registered multiplexer session on one host. A
//! worktree path or a recent history record alone cannot prove that ownership.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use kanvibe_ai::types::RunningAgentPane;
use kanvibe_domain::{project::Project, task::KanbanTask};
use serde::{Deserialize, Serialize};

use super::{ProjectService, records};
use crate::error::ServiceResult;

#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionGraphBinding {
    pub task_id: String,
    pub project_id: String,
    pub pane: RunningAgentPane,
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionGraphSnapshot {
    pub projects: Vec<Project>,
    pub tasks: Vec<KanbanTask>,
    pub bindings: Vec<SessionGraphBinding>,
}

impl ProjectService {
    pub fn session_graph(&self) -> ServiceResult<SessionGraphSnapshot> {
        let tasks = records::all_tasks(&self.database)?;
        let projects = self.get_all_projects()?;
        let by_project: HashMap<_, _> = projects.iter().map(|p| (p.id.as_str(), p)).collect();
        let mut owners = HashMap::new();
        let mut hosts = BTreeSet::new();
        for task in &tasks {
            let Some(project) = task.project_id.as_deref().and_then(|id| by_project.get(id)) else {
                continue;
            };
            let Some(session) = task.session_name.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let host = project.ssh_host.as_deref().filter(|s| !s.is_empty());
            hosts.insert(host);
            // Duplicated session registrations are ambiguous. Do not present an actionable binding.
            owners
                .entry((host, session))
                .and_modify(|owner| *owner = None)
                .or_insert(Some((&task.id, &project.id)));
        }
        let mut bindings = BTreeMap::new();
        for host in hosts {
            for pane in self.ai_sessions.running_agent_panes(host) {
                let Some(Some((task_id, project_id))) =
                    owners.get(&(host, pane.session_name.as_str()))
                else {
                    continue;
                };
                let Some(pane_id) = pane.pane_id.as_ref().filter(|id| !id.is_empty()) else {
                    continue;
                };
                let key = ((*task_id).clone(), pane_id.clone());
                bindings.insert(
                    key,
                    SessionGraphBinding {
                        task_id: (*task_id).clone(),
                        project_id: (*project_id).clone(),
                        pane,
                    },
                );
            }
        }
        let bindings: Vec<_> = bindings.into_values().collect();
        let active_tasks: BTreeSet<_> = bindings.iter().map(|b| &b.task_id).collect();
        let active_projects: BTreeSet<_> = bindings.iter().map(|b| &b.project_id).collect();
        Ok(SessionGraphSnapshot {
            projects: projects
                .into_iter()
                .filter(|p| active_projects.contains(&p.id))
                .collect(),
            tasks: tasks
                .into_iter()
                .filter(|t| active_tasks.contains(&t.id))
                .collect(),
            bindings,
        })
    }
}
