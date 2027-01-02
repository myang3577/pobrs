//! The text that a tree canvas paints over the tiles of its base layer.

use gpui::{
    App, Bounds, Hsla, Pixels, Rgba, SharedString, TextAlign, TextRun, Window, WrappedLine,
};
use gpui::{point, px, size};
use pob_tree_model::draw::FlavourText;
use rubigo::Theme;

/// The size of the letters in a line, as a part of its height.
const LETTER_SIZE: f32 = 0.8;

/// A text in place. Its box is relative to the canvas.
#[derive(Debug)]
pub(crate) struct CanvasText {
    bounds: Bounds<Pixels>,
    paragraphs: Vec<WrappedLine>,
    line_height: Pixels,
}

impl CanvasText {
    /// Wraps `text` in italics at its width, and centers its lines on its center. `None` when the
    /// text system cannot shape it.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "view pixels fit f32 with room to spare"
    )]
    pub(crate) fn new(text: &FlavourText<'_>, window: &Window, cx: &App) -> Option<Self> {
        let line_height = px(text.line_height as f32);
        let width = px(text.width as f32);
        // Empty lines do not show.
        let paragraphs: Vec<&str> = text.text.lines().filter(|line| !line.is_empty()).collect();
        let content = SharedString::from(paragraphs.join("\n"));
        let mut font = gpui::font(Theme::get(cx).text.family.clone());
        font.style = gpui::FontStyle::Italic;
        let color = text.color;
        let run = TextRun {
            len: content.len(),
            font,
            color: Hsla::from(Rgba {
                r: color.r,
                g: color.g,
                b: color.b,
                a: color.a,
            }),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let paragraphs = window
            .text_system()
            .shape_text(
                content,
                line_height * LETTER_SIZE,
                &[run],
                Some(width),
                None,
            )
            .ok()?
            .into_vec();
        let height = paragraphs.iter().fold(px(0.), |height, line| {
            height + line.size(line_height).height
        });
        let center = point(px(text.center.x as f32), px(text.center.y as f32));
        Some(Self {
            bounds: Bounds::centered_at(center, size(width, height)),
            paragraphs,
            line_height,
        })
    }

    /// Paints the text on the canvas at `canvas`.
    pub(super) fn paint(&self, canvas: gpui::Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut bounds = self.bounds + canvas;
        for line in &self.paragraphs {
            let _ = line.paint(
                bounds.origin,
                self.line_height,
                TextAlign::Center,
                Some(bounds),
                window,
                cx,
            );
            bounds.origin.y += line.size(self.line_height).height;
        }
    }

    /// The box of the text, relative to the canvas.
    #[cfg(test)]
    pub(crate) fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
}
