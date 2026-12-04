//! A keyboard selection is a stable ID plus its ancestry, independent of mounted views.
use super::{
    SessionGraph,
    layout::{Box2, Layout, NodeId},
};
use gpui_kit::{Context, KeyDownEvent, Window};

pub(super) const OVERVIEW_SCALE: f32 = 0.12;

fn fit_scale(viewport: (f32, f32), extent: (f32, f32)) -> f32 {
    ((viewport.0 - 24.).max(1.) / extent.0.max(1.))
        .min((viewport.1 - 24.).max(1.) / extent.1.max(1.))
        .min(1.)
}

pub(super) fn centered_offset(viewport: (f32, f32), bounds: Box2, scale: f32) -> (f32, f32) {
    (
        viewport.0 / 2. - (bounds.x + bounds.w / 2.) * scale,
        viewport.1 / 2. - (bounds.y + bounds.h / 2.) * scale,
    )
}

#[derive(Default)]
pub(super) struct Selection {
    pub lineage: Vec<NodeId>,
    ordinal: usize,
    pub centered: bool,
}

impl Selection {
    pub fn select(&mut self, layout: &Layout, index: usize) {
        self.lineage.clear();
        let mut ancestor = Some(index);
        while let Some(i) = ancestor {
            self.lineage.push(layout.nodes[i].id.clone());
            ancestor = layout.nodes[i].parent;
        }
        self.ordinal = layout.order[&layout.nodes[index].id];
    }

    pub fn resolve(&self, layout: &Layout) -> Option<usize> {
        self.lineage
            .iter()
            .find_map(|id| layout.order.get(id))
            .and_then(|&ordinal| layout.visible.get(ordinal).copied())
            .or_else(|| {
                layout
                    .visible
                    .get(self.ordinal.min(layout.visible.len().saturating_sub(1)))
                    .copied()
            })
    }
}

impl SessionGraph {
    pub(super) fn restore_selection(&mut self, layout: &Layout) {
        if self.selection.lineage.is_empty() {
            return;
        }
        if let Some(i) = self.selection.resolve(layout) {
            self.selection.select(layout, i);
            if self.selection.centered {
                self.offset = centered_offset(self.view_size, layout.nodes[i].bounds, self.zoom);
            }
        }
    }

    pub(super) fn graph_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus.is_focused(window)
            || event.keystroke.modifiers.control
            || event.keystroke.modifiers.platform
            || event.keystroke.modifiers.alt
        {
            return;
        }
        let scene = self.scene();
        let Some(current) = self.selection.resolve(&scene) else {
            return;
        };
        let node = &scene.nodes[current];
        let key = event.keystroke.key.as_str();
        let had_focus = !self.selection.lineage.is_empty();
        let target = match key {
            "home" => scene.visible[0],
            "end" => *scene.visible.last().unwrap(),
            "left" => node.parent.unwrap_or(current),
            "right" if !node.children.is_empty() && self.collapsed.remove(&node.id) => {
                self.layout = None;
                node.children[0]
            }
            "right" => node.children.first().copied().unwrap_or(current),
            "down" | "up" if had_focus => {
                let siblings = node
                    .parent
                    .map(|p| &scene.nodes[p].children)
                    .unwrap_or(&scene.roots);
                let pos = siblings.iter().position(|&i| i == current).unwrap_or(0);
                siblings[if key == "up" {
                    pos.saturating_sub(1)
                } else {
                    (pos + 1).min(siblings.len() - 1)
                }]
            }
            "down" | "up" => current,
            "space" | "enter" => {
                if key == "enter"
                    && let Some(binding) = node.pane.as_ref()
                {
                    self.activate(&node.id, binding.clone(), cx);
                } else if !node.children.is_empty() {
                    self.toggle(node.id.clone(), cx);
                }
                current
            }
            "+" | "=" | "-" => {
                self.zoom =
                    self.clamp_zoom(self.zoom * if key == "-" { 0.8 } else { 1.25 }, &scene);
                current
            }
            "0" => {
                self.fit(&scene);
                self.selection.centered = false;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        let next_scene = self.scene();
        self.selection.select(&next_scene, target);
        self.selection.centered = true;
        self.offset = centered_offset(self.view_size, next_scene.nodes[target].bounds, self.zoom);
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn clamp_zoom(&self, zoom: f32, scene: &Layout) -> f32 {
        let min = OVERVIEW_SCALE.min(fit_scale(self.view_size, (scene.width, scene.height)));
        zoom.clamp(min.min(self.zoom), 2.5)
    }

    pub(super) fn fit(&mut self, scene: &Layout) {
        let (w, h) = self.view_size;
        self.zoom = fit_scale(self.view_size, (scene.width, scene.height));
        self.offset = (
            (w - scene.width * self.zoom) / 2.,
            (h - scene.height * self.zoom) / 2.,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_large_and_small_graphs_within_the_viewport() {
        let view = (390., 760.);
        for extent in [(630., 417_000.), (4_000., 500.)] {
            let zoom = fit_scale(view, extent);
            assert!(zoom < 0.25);
            assert!(extent.0 * zoom <= view.0 - 24. + 0.001);
            assert!(extent.1 * zoom <= view.1 - 24. + 0.001);
        }
        assert_eq!(fit_scale(view, (180., 68.)), 1.);
    }

    #[test]
    fn centers_the_full_card_in_visible_canvas_at_zoom_extremes() {
        for view in [(320., 484.), (390., 760.), (1231., 815.), (1440., 815.)] {
            for scale in [0.001, 0.25, 1.0, 2.5] {
                for b in [
                    Box2 {
                        x: 12.,
                        y: 12.,
                        w: 180.,
                        h: 68.,
                    },
                    Box2 {
                        x: 650.07,
                        y: 294.30,
                        w: 348.86,
                        h: 365.89,
                    },
                    Box2 {
                        x: 550.,
                        y: 377_623.5,
                        w: 244.,
                        h: 420.39,
                    },
                ] {
                    let (dx, dy) = centered_offset(view, b, scale);
                    let left = dx + b.x * scale;
                    let top = dy + b.y * scale;
                    assert!((left + b.w * scale / 2. - view.0 / 2.).abs() <= 1.);
                    assert!((top + b.h * scale / 2. - view.1 / 2.).abs() <= 1.);
                }
            }
        }
    }
}
