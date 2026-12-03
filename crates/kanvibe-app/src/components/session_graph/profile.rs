//! Feed boundary and counters for the opt-in native session graph profiler.
use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
};

use super::{SessionGraph, preview::PreviewSource};
use gpui_kit::{Context, Window};
use kanvibe_ai::{
    pane_chat::{snapshot::PaneChatPushEvent, timeline::PaneChatTimelineRow},
    types::{AggregatedAiMessage, AiMessageRole},
};
use kanvibe_domain::i18n::Locale;
use kanvibe_services::project::session_graph::SessionGraphSnapshot;
use kanvibe_terminal::pane_chat::subscription::{PaneChatPushSender, PaneChatSubscriberOwner};
use serde_json::json;

type Listeners = HashMap<PaneChatSubscriberOwner, (usize, PaneChatPushSender)>;

pub struct Feeds {
    listeners: Mutex<Listeners>,
    sequences: Mutex<Vec<u64>>,
}
impl Default for Feeds {
    fn default() -> Self {
        Self {
            listeners: Default::default(),
            sequences: Mutex::new(vec![0; 900]),
        }
    }
}
impl Feeds {
    pub(super) fn sequence(&self, pane: &str) -> u64 {
        self.sequences.lock().unwrap()[pane[1..].parse::<usize>().unwrap()]
    }
    pub(super) fn subscribe(
        &self,
        owner: PaneChatSubscriberOwner,
        pane: String,
        send: PaneChatPushSender,
    ) {
        self.listeners
            .lock()
            .unwrap()
            .insert(owner, (pane[1..].parse().unwrap(), send));
    }
    pub(super) fn unsubscribe(&self, owner: PaneChatSubscriberOwner) {
        self.listeners.lock().unwrap().remove(&owner);
    }
    pub fn active(&self) -> usize {
        self.listeners.lock().unwrap().len()
    }
    /// Ten sources advance at 20 Hz, even when a subset is outside the viewport.
    pub fn tick(&self, n: usize) {
        let listeners = self.listeners.lock().unwrap();
        let mut targets: BTreeSet<_> = listeners
            .values()
            .map(|(i, _)| *i)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(10)
            .collect();
        for i in 0..10 {
            if targets.len() == 10 {
                break;
            }
            targets.insert((10 * (n / 20) + i) % 900);
        }
        let mut seq = self.sequences.lock().unwrap();
        for i in targets {
            seq[i] += 1;
            let pane = format!("%{i}");
            let event = PaneChatPushEvent::Rows {
                task_id: format!("t{}", i / 10),
                pane_id: pane.clone(),
                epoch: pane,
                rows: vec![PaneChatTimelineRow {
                    seq: seq[i],
                    message: AggregatedAiMessage::plain(
                        AiMessageRole::Assistant,
                        None,
                        &format!("updated sample {}", seq[i]),
                    ),
                }],
            };
            for (_, sink) in listeners.values().filter(|(target, _)| *target == i) {
                sink(event.clone());
            }
        }
    }
}

fn fixture() -> SessionGraphSnapshot {
    let projects=(0..10).map(|p|json!({"id":format!("p{p}"),"name":format!("Project {p}"),"repoPath":format!("/fixture/p{p}"),"defaultBranch":"main","isWorktree":false,"createdAt":""})).collect::<Vec<_>>();
    let tasks=(0..90).map(|t|json!({"id":format!("t{t}"),"title":format!("Task {t}"),"projectId":format!("p{}",t/9),"status":"progress","createdAt":"","updatedAt":""})).collect::<Vec<_>>();
    let bindings=(0..900).map(|i|json!({"taskId":format!("t{}",i/10),"projectId":format!("p{}",i/90),"pane":{"provider":"codex","paneId":format!("%{i}"),"sessionName":format!("t{}",i/10),"windowId":format!("@{}",i/2),"windowName":format!("Codex {i}"),"worktreePath":format!("/fixture/{}",i/10)}})).collect::<Vec<_>>();
    serde_json::from_value(json!({"projects":projects,"tasks":tasks,"bindings":bindings}))
        .expect("profile fixture")
}

impl SessionGraph {
    pub fn profile_graph(source: Arc<Feeds>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut graph = Self::new(Locale::Ko, window, cx);
        graph.preview_source = Some(PreviewSource::Fixture(source));
        graph.source = fixture();
        graph.ready = true;
        graph.focus.focus(window, cx);
        graph
    }
    pub fn profile_sample(&self, cx: &gpui_kit::App) -> (usize, usize, usize) {
        (
            self.profile_counts.0,
            self.profile_counts.1,
            self.previews
                .values()
                .map(|(p, _)| p.read(cx).retained_bytes())
                .sum(),
        )
    }
    pub fn profile_pan_zoom(&mut self, tick: usize, cx: &mut Context<Self>) {
        let d = if tick.is_multiple_of(2) { 1. } else { -1. };
        self.profile_input.set(None);
        self.selection.centered = false;
        self.offset.0 += 5. * d;
        self.offset.1 += 3. * d;
        self.scale_at(
            self.zoom * (1. + d * 0.04),
            (self.view_size.0 / 2., self.view_size.1 / 2.),
        );
        cx.notify();
    }
    pub fn profile_start_input(&self, time: std::time::Instant) {
        self.profile_input.set(Some(time));
    }
    pub fn profile_take_focus(&self) -> Option<(f32, f32, u64)> {
        self.measured_focus.take()
    }
}
