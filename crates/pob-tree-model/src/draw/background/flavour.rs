//! The flavour text on the `PoE` 2 ascendancy art.

use super::class_art::{INACTIVE_ALPHA, active_of, shown_ascendancies};
use crate::camera::Camera;
use crate::color::Rgba;
use crate::geometry::{Point, Size, is_box_offscreen};
use crate::layout::{ClassBackground, TreeGraph};
use crate::overlay::ascendancy_background;
use crate::scene::BuildMarks;

/// The height of a line in tree units.
const LINE_HEIGHT: f64 = 73.0;
/// The smallest line that shows, in view pixels.
const MIN_LINE_HEIGHT: f64 = 8.0;
/// The tree units of a unit of the text width. Upstream wraps the text at 1.027 times its width in
/// letters of height 56, and draws it in letters of height 73.
const WIDTH_SCALE: f64 = 1.027 * LINE_HEIGHT / 56.0;

/// A flavour text in the view. A renderer wraps it at `width`, and centers its lines on `center`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlavourText<'a> {
    /// The text, with `\n` between its paragraphs.
    pub text: &'a str,
    /// The color, darker for an ascendancy that the build does not have.
    pub color: Rgba,
    /// The center of the text.
    pub center: Point,
    /// The width of the text.
    pub width: f64,
    /// The height of a line.
    pub line_height: f64,
}

/// The flavour texts in a `view` at `camera`: on the art of each ascendancy, and on the art of the
/// ascendancy of `build` in the center of the tree. Empty where the text is too small to read.
#[must_use]
pub fn flavour_texts<'a>(
    graph: &'a TreeGraph,
    build: &BuildMarks,
    (camera, view): (Camera, Size),
) -> Vec<FlavourText<'a>> {
    let line_height = LINE_HEIGHT * camera.scale;
    if line_height < MIN_LINE_HEIGHT {
        return Vec::new();
    }
    let backgrounds = graph.class_backgrounds();
    let active = active_of(graph, build);
    let in_center = ascendancy_background(graph, build).and_then(|ascendancy| {
        let class = backgrounds
            .iter()
            .find(|bg| bg.ascendancy_name.is_none() && bg.class_name == ascendancy.class_name)?;
        Some((ascendancy, class.center, 1.0))
    });
    let on_art = shown_ascendancies(backgrounds, &active)
        .into_iter()
        .map(|bg| {
            let name = bg.ascendancy_name.as_deref().unwrap_or_default();
            let brightness = if active.contains(name) {
                1.0
            } else {
                INACTIVE_ALPHA
            };
            (bg, bg.center, brightness)
        });
    let text = |(background, at, brightness): (&'a ClassBackground, Point, f32)| {
        let flavour = background.flavour.as_ref()?;
        let width = f64::from(flavour.width) * WIDTH_SCALE * camera.scale;
        // The art is twice as large as its size in the tree data.
        let center = camera.project(Point::new(
            at.x + f64::from(flavour.x) * 2.0,
            at.y + f64::from(flavour.y) * 2.0,
        ));
        let [r, g, b] = flavour
            .color
            .map(|channel| f32::from(channel) / 255.0 * brightness);
        (!is_box_offscreen(center, Size::new(width, width), view)).then_some(FlavourText {
            text: &flavour.text,
            color: Rgba { r, g, b, a: 1.0 },
            center,
            width,
            line_height,
        })
    };
    in_center
        .into_iter()
        .chain(on_art)
        .filter_map(text)
        .collect()
}
