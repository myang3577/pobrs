//! Lines of text of the draw list, as filled glyph outlines.

use std::sync::LazyLock;

use pob_tree_model::draw::TextLabel;
use tiny_skia::{Path, PathBuilder};

use super::path::f;

/// The face of the labels: the semi-bold of the app font, as the labels draw at weight 600.
static FACE: LazyLock<Option<ttf_parser::Face<'static>>> =
    LazyLock::new(|| ttf_parser::Face::parse(rubigo::theme::GEIST_SEMIBOLD, 0).ok());

/// Adds the outline of one glyph, scaled and moved to the pen, with Y down.
struct Outline<'a> {
    builder: &'a mut PathBuilder,
    scale: f32,
    pen: (f32, f32),
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.pen.0 + x * self.scale, self.pen.1 - y * self.scale)
    }
}

impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.builder.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.builder.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x, y) = self.at(x, y);
        self.builder.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x2, y2) = self.at(x2, y2);
        let (x, y) = self.at(x, y);
        self.builder.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.builder.close();
    }
}

/// The outlines of the text of `label`, centered on its center, as canvas text with
/// `textAlign = "center"` and `textBaseline = "middle"`.
pub(super) fn label_path(label: &TextLabel) -> Option<Path> {
    let face = FACE.as_ref()?;
    let scale = f(label.size) / f32::from(face.units_per_em());
    let glyphs: Vec<_> = label
        .text
        .chars()
        .filter_map(|ch| face.glyph_index(ch))
        .collect();
    let width: f32 = glyphs
        .iter()
        .filter_map(|&glyph| face.glyph_hor_advance(glyph))
        .map(|advance| f32::from(advance) * scale)
        .sum();
    // The middle of the em box sits on the center.
    let middle = f32::midpoint(f32::from(face.ascender()), f32::from(face.descender())) * scale;
    let mut builder = PathBuilder::new();
    let mut pen = (f(label.center.x) - width / 2.0, f(label.center.y) + middle);
    for glyph in glyphs {
        let mut outline = Outline {
            builder: &mut builder,
            scale,
            pen,
        };
        face.outline_glyph(glyph, &mut outline);
        pen.0 += f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
    }
    builder.finish()
}

#[cfg(test)]
mod tests {
    use pob_tree_model::color::Rgba;
    use pob_tree_model::draw::TextLabel;
    use pob_tree_model::geometry::Point;

    use super::label_path;

    #[test]
    fn centers_the_text_on_its_point() -> Result<(), &'static str> {
        let label = TextLabel {
            text: "Occultist".to_owned(),
            center: Point::new(100.0, 50.0),
            size: 20.0,
            weight: 600,
            color: Rgba::rgb(255, 255, 255),
        };
        let bounds = label_path(&label).ok_or("no outlines")?.bounds();
        let middle_x = f32::midpoint(bounds.left(), bounds.right());
        assert!((middle_x - 100.0).abs() < 3.0, "middle {middle_x}");
        assert!(bounds.top() > 35.0 && bounds.bottom() < 65.0);
        assert!(bounds.width() > 60.0);
        Ok(())
    }
}
