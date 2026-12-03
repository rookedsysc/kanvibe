//! Run with --release --features session-graph-profile. Reports frame cadence at GPUI's
//! window boundary and key dispatch to the first following frame with the focused card centered.
use gpui_kit::{
    AppContext, Context, Entity, IntoElement, Keystroke, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use kanvibe_app::{
    assets::KanvibeAssets,
    components::session_graph::{SessionGraph, profile::Feeds},
    theme::{ThemeMode, ThemeTokens},
};
use serde_json::json;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Samples {
    start: Option<Instant>,
    previous: Option<Instant>,
    frames: Vec<u64>,
    input: Vec<u64>,
    rss: Vec<u64>,
    nodes: usize,
    subscriptions: usize,
    bytes: usize,
    layouts: usize,
    updates: usize,
    keys: usize,
    error: (f32, f32),
}
fn rss() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|line| line.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()
        .map(|kb| kb * 1024)
}
fn percentile(v: &[u64], q: f64) -> Option<u64> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v.get(((v.len().saturating_sub(1) as f64) * q).ceil() as usize)
        .copied()
}
/// Subtract the warm-up before reporting GPUI's own draw and presentation histograms.
macro_rules! duration_quantiles {
    ($after:expr, $before:expr) => {{
        let mut histogram = $after;
        histogram.subtract(&$before).expect("monotonic frame histogram");
        if histogram.is_empty() {
            json!({"samples": 0})
        } else {
            json!({
                "samples": histogram.len(),
                "p95us": histogram.value_at_quantile(0.95) / 1000,
                "p99us": histogram.value_at_quantile(0.99) / 1000
            })
        }
    }};
}
fn frame_loop(samples: Rc<RefCell<Samples>>, seconds: u64, window: &mut Window) {
    window.on_next_frame(move |window, _| {
        let now = Instant::now();
        {
            let mut s = samples.borrow_mut();
            if s.start
                .is_none_or(|start| start.elapsed().as_secs() >= seconds)
            {
                return;
            }
            if let Some(last) = s.previous.replace(now) {
                s.frames.push(now.duration_since(last).as_micros() as u64);
            }
        }
        frame_loop(samples, seconds, window);
    });
}
struct Replay {
    graph: Option<Entity<SessionGraph>>,
}
impl Render for Replay {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.graph.clone())
    }
}
impl Replay {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let feeds = Arc::new(Feeds::default());
        let graph = cx.new(|cx| SessionGraph::profile_graph(feeds.clone(), window, cx));
        let active = std::env::var("GRAPH_ACTIVE_SECONDS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(60);
        let retention = std::env::var("GRAPH_RETENTION_SECONDS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(300);
        let driver = std::env::var("GRAPH_DRIVER").unwrap_or_else(|_| "keyboard".into());
        let navigate = driver != "output";
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let samples = Rc::new(RefCell::new(Samples::default()));
            let before = cx.update(|window, _| window.frame_duration_snapshot()).unwrap();
            let begin = Instant::now();
            samples.borrow_mut().start = Some(begin);
            this.update_in(cx, |_, window, _| frame_loop(samples.clone(), active, window))
                .unwrap();
            println!("KANVIBE_GRAPH {}", json!({
                "phase": "start", "driver": driver, "indexedNodes": 1000, "availableFeeds": 900,
                "activeSeconds": active, "retentionSeconds": retention
            }));
            let keys = ["home", "right", "right", "down", "down", "end", "up"];
            let mut reported = false;
            let mut tick = 0usize;
            while begin.elapsed() < Duration::from_secs(active + retention) {
                let deadline = begin + Duration::from_millis((tick as u64 + 1) * 50);
                cx.background_executor()
                    .timer(deadline.saturating_duration_since(Instant::now())).await;
                feeds.tick(tick);
                let entity = this.update(cx, |root, _| root.graph.clone().unwrap()).unwrap();
                cx.update(|window, cx| {
                    samples.borrow_mut().updates += 10;
                    if let Some((dx, dy, latency)) = entity.read(cx).profile_take_focus()
                        && begin.elapsed().as_secs() < active
                    {
                        let mut sample = samples.borrow_mut();
                        sample.error = (sample.error.0.max(dx), sample.error.1.max(dy));
                        sample.input.push(latency);
                    }
                    if navigate && tick.is_multiple_of(4) {
                        entity.read(cx).profile_start_input(Instant::now());
                        let key = Keystroke::parse(keys[tick / 4 % keys.len()]).unwrap();
                        window.dispatch_keystroke(key, cx);
                        samples.borrow_mut().keys += 1;
                    }
                    if navigate && tick % 10 == 9 {
                        entity.update(cx, |graph, cx| graph.profile_pan_zoom(tick / 10, cx));
                    }
                    if tick.is_multiple_of(20) {
                        let (nodes, layouts, bytes) = entity.read(cx).profile_sample(cx);
                        let mut sample = samples.borrow_mut();
                        sample.nodes = sample.nodes.max(nodes);
                        sample.subscriptions = sample.subscriptions.max(feeds.active());
                        sample.bytes = sample.bytes.max(bytes);
                        sample.layouts = layouts;
                        sample.rss.extend(rss());
                    }
                }).unwrap();
                if !reported && begin.elapsed().as_secs() >= active {
                    let after = cx.update(|window, _| window.frame_duration_snapshot()).unwrap();
                    let durations = json!({
                        "draw": duration_quantiles!(after.draw_duration_histogram, before.draw_duration_histogram),
                        "dirtyToPresent": duration_quantiles!(after.dirty_to_present_histogram, before.dirty_to_present_histogram),
                        "presentInterval": duration_quantiles!(after.present_interval_histogram, before.present_interval_histogram),
                        "detectedRefreshMicros": after.by_refresh_interval.iter()
                            .map(|r| r.refresh_interval.map(|d| d.as_micros())).collect::<Vec<_>>()
                    });
                    let mut sample = samples.borrow_mut();
                    println!("KANVIBE_GRAPH {}", json!({
                        "phase": "active", "framework": durations, "frames": sample.frames.len(),
                        "frameP95us": percentile(&sample.frames, 0.95),
                        "frameP99us": percentile(&sample.frames, 0.99),
                        "keys": sample.keys, "inputSamples": sample.input.len(),
                        "inputP95us": percentile(&sample.input, 0.95),
                        "inputP99us": percentile(&sample.input, 0.99),
                        "maxCenterError": sample.error, "updates": sample.updates,
                        "maxMountedNodes": sample.nodes, "maxSubscriptions": sample.subscriptions,
                        "maxPreviewBytes": sample.bytes, "layoutPasses": sample.layouts
                    }));
                    sample.rss.clear();
                    reported = true;
                }
                tick += 1;
            }
            this.update(cx, |root, cx| { root.graph = None; cx.notify(); }).unwrap();
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let closed = feeds.active();
            let closed_rss = rss();
            this.update_in(cx, |root, window, cx| {
                root.graph = Some(cx.new(|cx| SessionGraph::profile_graph(feeds.clone(), window, cx)));
                cx.notify();
            }).unwrap();
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let reopened = feeds.active();
            let reopened_rss = rss();
            this.update(cx, |root, cx| { root.graph = None; cx.notify(); }).unwrap();
            cx.background_executor().timer(Duration::from_secs(1)).await;
            println!("KANVIBE_GRAPH {}", json!({
                "phase": "retention", "rssBytes": samples.borrow().rss,
                "closedSubscriptions": closed, "reopenedSubscriptions": reopened,
                "finalSubscriptions": feeds.active(), "rssAfterCloseBytes": closed_rss,
                "rssAfterReopenBytes": reopened_rss, "rssAfterFinalCloseBytes": rss(),
                "peakMountedNodes": samples.borrow().nodes, "peakPreviewBytes": samples.borrow().bytes
            }));
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
        Self { graph: Some(graph) }
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(KanvibeAssets::new())
        .run(|cx| {
            gpui_kit::init(cx);
            cx.set_global(ThemeTokens::for_mode(ThemeMode::Dark));
            let bounds = WindowBounds::centered(None, size(px(1440.), px(900.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Replay::new(window, cx)),
            )
            .unwrap();
            cx.activate(true);
        });
}
