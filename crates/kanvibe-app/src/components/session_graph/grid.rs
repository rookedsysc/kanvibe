use std::sync::OnceLock;

use gpui_kit::{
    App, Bounds, Hsla, Pixels, SharedString, TransformationMatrix, Window, point, px, size,
};

struct Tile {
    step: f32,
    name: SharedString,
    svg: String,
}

/// Eight fixed masks keep the sprite atlas bounded during continuous zoom. Each sprite
/// paints 64 dots, with the closest native spacing scaled to the exact camera spacing.
pub(super) fn paint(
    bounds: Bounds<Pixels>,
    camera: (f32, f32),
    zoom: f32,
    color: Hsla,
    window: &mut Window,
    cx: &App,
) {
    static TILES: OnceLock<[Tile; 8]> = OnceLock::new();
    let tiles = TILES.get_or_init(|| [7, 10, 14, 20, 25, 32, 40, 50].map(|step| {
        let side = step * 8;
        let half = step as f32 / 2.;
        Tile {
            step: step as f32,
            name: format!("session-grid-{step}").into(),
            svg: format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}"><defs><pattern id="d" width="{step}" height="{step}" patternUnits="userSpaceOnUse"><circle cx="{half}" cy="{half}" r="0.93" fill="white"/></pattern></defs><rect width="{side}" height="{side}" fill="url(#d)"/></svg>"##),
        }
    }));
    let spacing = (zoom * 20.).max(7.);
    let tile = tiles
        .iter()
        .min_by(|a, b| {
            (a.step - spacing)
                .abs()
                .total_cmp(&(b.step - spacing).abs())
        })
        .unwrap();
    let side = tile.step * 8.;
    let stride = spacing * 8.;
    let scale = spacing / tile.step;
    let first = |offset: f32| offset.rem_euclid(spacing) - spacing;
    let mut y = first(camera.1);
    while y < f32::from(bounds.size.height) {
        let mut x = first(camera.0);
        while x < f32::from(bounds.size.width) {
            let origin = bounds.origin + point(px(x), px(y));
            let transform = TransformationMatrix::unit()
                .translate(origin.scale(window.scale_factor()))
                .scale(size(scale, scale))
                .translate(origin.scale(-window.scale_factor()));
            let _ = window.paint_svg(
                Bounds::new(origin, size(px(side), px(side))),
                tile.name.clone(),
                Some(tile.svg.as_bytes()),
                transform,
                color,
                cx,
            );
            x += stride;
        }
        y += stride;
    }
}
