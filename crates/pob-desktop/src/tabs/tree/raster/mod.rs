//! Paints the draw list of the tree into pixmaps on the CPU with the in-game art: sprites,
//! tiled and orbit connectors, strokes with dashes and glows, fills, and text.

mod art;
pub(crate) mod art_cache;
mod bounds;
mod glow;
mod path;
mod socket_preview;
#[cfg(test)]
mod tests;
mod text;

use pob_tree_model::color::Rgba;
use pob_tree_model::draw::{
    DrawItem, Fill, OrbitConnector, Shape, SpriteDraw, StraightConnector, Stroke, TextLabel,
    TileFill,
};
use pob_tree_model::geometry::Rect;
use tiny_skia::{
    Color, FillRule, FilterQuality, Paint, PathBuilder, Pattern, PixmapMut, SpreadMode, StrokeDash,
    Transform,
};

pub(crate) use self::art::ArtPixmaps;
pub(crate) use self::bounds::item_bounds;
pub(crate) use self::path::f as view_f32;
use self::path::{f, side};
pub(crate) use self::socket_preview::SocketPreview;

/// Paints `items` in order onto `target`. `transform` maps view pixels to the pixels of
/// `target`; its scale picks the copies of the art.
pub(crate) fn paint<'a>(
    target: &mut PixmapMut<'_>,
    art: &ArtPixmaps,
    transform: Transform,
    items: impl IntoIterator<Item = &'a DrawItem>,
) {
    let mut painter = Painter {
        target,
        art,
        transform,
        scale: transform.get_scale().0.max(f32::EPSILON),
    };
    for item in items {
        painter.item(item);
    }
}

struct Painter<'t, 'p> {
    target: &'t mut PixmapMut<'p>,
    art: &'t ArtPixmaps,
    transform: Transform,
    /// Target pixels per view pixel.
    scale: f32,
}

fn color(color: Rgba) -> Color {
    Color::from_rgba(
        color.r.clamp(0.0, 1.0),
        color.g.clamp(0.0, 1.0),
        color.b.clamp(0.0, 1.0),
        color.a.clamp(0.0, 1.0),
    )
    .unwrap_or(Color::TRANSPARENT)
}

fn solid(rgba: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color(rgba));
    paint.anti_alias = true;
    paint
}

/// The transform that draws the part `inner` of a pattern into `dest`.
fn map_rect(inner: tiny_skia::Rect, dest: Rect) -> Transform {
    let sx = f(dest.size.width) / inner.width();
    let sy = f(dest.size.height) / inner.height();
    Transform::from_row(
        sx,
        0.0,
        0.0,
        sy,
        f(dest.origin.x) - inner.x() * sx,
        f(dest.origin.y) - inner.y() * sy,
    )
}

impl Painter<'_, '_> {
    fn item(&mut self, item: &DrawItem) {
        match item {
            DrawItem::Clear(rgba) => self.target.fill(color(*rgba)),
            DrawItem::Tile(tile) => self.tile(tile),
            DrawItem::Sprite(sprite) => self.sprite(sprite),
            DrawItem::StraightConnector(connector) => self.straight(connector),
            DrawItem::OrbitConnector(connector) => self.orbit(connector),
            DrawItem::Stroke(stroke) => self.stroke(stroke),
            DrawItem::Fill(fill) => self.fill(fill),
            DrawItem::Text(label) => self.text(label),
        }
    }

    fn device(&self, width: f64, height: f64) -> (f32, f32) {
        (f(width) * self.scale, f(height) * self.scale)
    }

    fn tile(&mut self, tile: &TileFill) {
        let Some(size) = self.art.full_size(tile.image) else {
            return;
        };
        let device = self.device(tile.tile.width, tile.tile.height);
        let shrink = (size.0 / device.0.max(1.0)).min(size.1 / device.1.max(1.0));
        let Some((pixmap, _, _)) = self.art.level(tile.image, shrink) else {
            return;
        };
        let (width, height) = (side(pixmap.width()), side(pixmap.height()));
        let pattern = Transform::from_row(
            f(tile.tile.width) / width,
            0.0,
            0.0,
            f(tile.tile.height) / height,
            f(tile.origin.x),
            f(tile.origin.y),
        );
        let paint = Paint {
            shader: Pattern::new(
                pixmap.as_ref(),
                SpreadMode::Repeat,
                FilterQuality::Bilinear,
                1.0,
                pattern,
            ),
            ..Paint::default()
        };
        let Some(inverse) = self.transform.invert() else {
            return;
        };
        let whole = tiny_skia::Rect::from_xywh(
            0.0,
            0.0,
            side(self.target.width()),
            side(self.target.height()),
        );
        if let Some(path) = whole
            .map(PathBuilder::from_rect)
            .and_then(|p| p.transform(inverse))
        {
            self.target
                .fill_path(&path, &paint, FillRule::Winding, self.transform, None);
        }
    }

    fn sprite(&mut self, sprite: &SpriteDraw) {
        let dest = sprite.dest;
        let device = self.device(dest.size.width, dest.size.height);
        let Some(part) = self
            .art
            .part(sprite.image, sprite.source, device, sprite.tint)
        else {
            return;
        };
        let Some(inner) = part.rect() else {
            return;
        };
        let center = dest.center();
        let (cx, cy) = (f(center.x), f(center.y));
        let mut place = Transform::identity();
        if sprite.flip_y {
            place = place.pre_concat(Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, 2.0 * cy));
        }
        let around = Transform::from_rotate_at(f(sprite.rotation.to_degrees()), cx, cy);
        let place = around.pre_concat(place);
        let shape = if sprite.clip_circle {
            let radius = dest.size.width.min(dest.size.height) / 2.0;
            PathBuilder::from_circle(cx, cy, f(radius))
        } else {
            rect_of(dest).map(PathBuilder::from_rect)
        };
        let Some(shape) = shape else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                part.pixmap.as_ref().as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                sprite.alpha.clamp(0.0, 1.0),
                map_rect(inner, dest),
            ),
            anti_alias: true,
            ..Paint::default()
        };
        self.target.fill_path(
            &shape,
            &paint,
            FillRule::Winding,
            self.transform.pre_concat(place),
            None,
        );
    }

    /// Tiles the art along the edge: one fill of the edge with the tile repeated, the last
    /// tile cut to fit.
    fn straight(&mut self, connector: &StraightConnector) {
        let (dx, dy) = (
            connector.to.x - connector.from.x,
            connector.to.y - connector.from.y,
        );
        let length = dx.hypot(dy);
        if length <= 0.0 || connector.tile_length <= 0.0 || connector.thickness <= 0.0 {
            return;
        }
        let device = self.device(connector.tile_length, connector.thickness);
        let Some(part) = self
            .art
            .part(connector.image, connector.source, device, connector.tint)
        else {
            return;
        };
        let half = connector.thickness / 2.0;
        let tile = Rect {
            origin: pob_tree_model::geometry::Point::new(0.0, -half),
            size: pob_tree_model::geometry::Size::new(connector.tile_length, connector.thickness),
        };
        let Some(band) =
            tiny_skia::Rect::from_xywh(0.0, f(-half), f(length), f(connector.thickness))
        else {
            return;
        };
        let along = Transform::from_rotate(f(dy.atan2(dx).to_degrees()))
            .post_translate(f(connector.from.x), f(connector.from.y));
        let Some(inner) = part.rect() else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                part.pixmap.as_ref().as_ref(),
                SpreadMode::Repeat,
                FilterQuality::Bilinear,
                1.0,
                map_rect(inner, tile),
            ),
            anti_alias: true,
            ..Paint::default()
        };
        self.target.fill_path(
            &PathBuilder::from_rect(band),
            &paint,
            FillRule::Winding,
            self.transform.pre_concat(along),
            None,
        );
    }

    /// Draws the square of orbit art turned about the orbit center, clipped to the wedge.
    fn orbit(&mut self, connector: &OrbitConnector) {
        let side = connector.outer_radius;
        if side <= 0.0 {
            return;
        }
        let device = self.device(side, side);
        let Some(part) = self
            .art
            .part(connector.image, connector.source, device, connector.tint)
        else {
            return;
        };
        let Some(inner) = part.rect() else {
            return;
        };
        let square = Rect {
            origin: pob_tree_model::geometry::Point::new(-side, -side),
            size: pob_tree_model::geometry::Size::new(side, side),
        };
        let turn = Transform::from_rotate(f(connector.rotation.to_degrees()))
            .post_translate(f(connector.center.x), f(connector.center.y));
        let Some(wedge) = path::wedge_path(
            connector.center,
            (connector.inner_radius, connector.outer_radius),
            (connector.start_angle, connector.end_angle),
        ) else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                part.pixmap.as_ref().as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                turn.pre_concat(map_rect(inner, square)),
            ),
            anti_alias: true,
            ..Paint::default()
        };
        self.target
            .fill_path(&wedge, &paint, FillRule::Winding, self.transform, None);
    }

    fn stroke(&mut self, stroke: &Stroke) {
        let Some(path) = path::segments_path(&stroke.segments) else {
            return;
        };
        let mut style = tiny_skia::Stroke {
            width: f(stroke.width),
            ..tiny_skia::Stroke::default()
        };
        if !stroke.dash.is_empty() {
            style.dash = StrokeDash::new(stroke.dash.iter().map(|&len| f(len)).collect(), 0.0);
        }
        if let Some(glow) = stroke.glow {
            let shadow = solid(glow.color.with_alpha(glow.color.a * stroke.color.a));
            glow::draw_shadow(
                self.target,
                (&path, &style, &shadow),
                self.transform,
                f(glow.blur) / 2.0,
            );
        }
        self.target
            .stroke_path(&path, &solid(stroke.color), &style, self.transform, None);
    }

    fn fill(&mut self, fill: &Fill) {
        let Some(path) = path::shape_path(&fill.shape) else {
            return;
        };
        let rule = if matches!(fill.shape, Shape::Annulus { .. }) {
            FillRule::EvenOdd
        } else {
            FillRule::Winding
        };
        self.target
            .fill_path(&path, &solid(fill.color), rule, self.transform, None);
    }

    fn text(&mut self, label: &TextLabel) {
        if let Some(path) = text::label_path(label) {
            self.target.fill_path(
                &path,
                &solid(label.color),
                FillRule::Winding,
                self.transform,
                None,
            );
        }
    }
}

fn rect_of(rect: Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_xywh(
        f(rect.origin.x),
        f(rect.origin.y),
        f(rect.size.width),
        f(rect.size.height),
    )
}
