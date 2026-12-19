//! Lines of text of the draw list, as filled glyph outlines.

use std::sync::LazyLock;

use pob_tree_model::draw::TextLabel;
use skrifa::font::Font;
use skrifa::{DrawMemory, PathSink, ScalerFont};
use tiny_skia::{Path, PathBuilder};

use super::path::f;

/// The face of the labels: the semi-bold of the app font, as the labels draw at weight 600. It
/// draws in font units; `label_path` scales the outlines to the size of each label.
static FACE: LazyLock<Option<ScalerFont>> = LazyLock::new(|| {
    Font::new(rubigo::theme::GEIST_SEMIBOLD, 0).map(|font| ScalerFont::unhinted(font, None))
});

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

impl PathSink for Outline<'_> {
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
    let font = face.font();
    let scale = f(label.size) / f32::from(font.units_per_em());
    let charmap = font.charmap();
    let glyphs: Vec<_> = label
        .text
        .chars()
        .filter_map(|ch| charmap.map_unicode(ch))
        .collect();
    let advances = face.linear_glyph_metrics();
    let width: f32 = glyphs
        .iter()
        .map(|&glyph| advances.h_advance(glyph) * scale)
        .sum();
    // The middle of the em box sits on the center.
    let line = face.metrics().h_line()?;
    let middle = f32::midpoint(line.ascender, line.descender) * scale;
    let mut builder = PathBuilder::new();
    let mut pen = (f(label.center.x) - width / 2.0, f(label.center.y) + middle);
    for glyph in glyphs {
        if let Some(outline) = face.outline(glyph) {
            let mut sink = Outline {
                builder: &mut builder,
                scale,
                pen,
            };
            // A glyph that fails to draw leaves its space empty, as a missing outline does.
            let _ = outline.draw(DrawMemory::Scratch, &mut sink);
        }
        pen.0 += advances.h_advance(glyph) * scale;
    }
    builder.finish()
}

#[cfg(test)]
mod tests {
    use pob_tree_model::color::Rgba;
    use pob_tree_model::draw::TextLabel;
    use pob_tree_model::geometry::Point;

    use super::label_path;

    fn label(text: &str, size: f64) -> TextLabel {
        TextLabel {
            text: text.to_owned(),
            center: Point::new(300.0, 40.0),
            size,
            weight: 600,
            color: Rgba::rgb(255, 255, 255),
        }
    }

    /// Pins the outline bounds of known labels, which follow from the glyph advances, the vertical
    /// middle of the em box, and the glyph shapes.
    #[test]
    fn keeps_the_outline_bounds_of_the_face() -> Result<(), &'static str> {
        let cases = [
            ("Occultist", 20.0, [255.930_01, 32.58, 344.350_04, 47.42]),
            ("Witchhunter", 12.0, [263.88, 35.632, 336.096, 44.404]),
            (
                "+25% 0123456789 () ,.'-:",
                37.5,
                [86.3625, 25.1875, 512.1375, 59.2375],
            ),
        ];
        for (text, size, expected) in cases {
            let bounds = label_path(&label(text, size))
                .ok_or("no outlines")?
                .bounds();
            let actual = [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()];
            for (actual, expected) in actual.into_iter().zip(expected) {
                assert!(
                    (actual - expected).abs() < 1e-3,
                    "{text}: bounds {actual:?}, expected {expected:?}"
                );
            }
        }
        Ok(())
    }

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
