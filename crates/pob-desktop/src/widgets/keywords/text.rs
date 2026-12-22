//! [`KeywordText`]: text whose keywords show their definitions while Alt is held.

use std::ops::Range;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, ElementId, HighlightStyle, InteractiveText, IntoElement, Pixels,
    Point, RenderOnce, SharedString, StyledText, TextLayout, UnderlineStyle, Window,
    combine_highlights, point, px,
};
use pob_core::keywords::KeywordSpan;

use super::state;

/// Where the keywords of a text come from.
enum Keywords {
    /// The glossary of the window finds them in the text.
    Glossary,
    /// The links of the description of the popup `level - 1`.
    Links {
        level: usize,
        links: Arc<[KeywordSpan]>,
    },
}

/// Text that underlines its keywords while Alt is held. Hovering a keyword then opens a popup with
/// its definition. Without Alt, it is plain styled text.
#[derive(IntoElement)]
#[must_use]
pub struct KeywordText {
    id: ElementId,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    keywords: Keywords,
}

impl KeywordText {
    /// `text`, with the keywords that the glossary of the window finds in it. `id` must be unique
    /// among its siblings.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            highlights: Vec::new(),
            keywords: Keywords::Glossary,
        }
    }

    /// The description of a popup at `level`, with its links as the keywords.
    pub(super) fn links(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        level: usize,
        links: Vec<KeywordSpan>,
    ) -> Self {
        Self {
            keywords: Keywords::Links {
                level,
                links: links.into(),
            },
            ..Self::new(id, text)
        }
    }

    /// The styles of byte ranges of the text, as [`StyledText::with_highlights`].
    pub fn with_highlights(mut self, highlights: Vec<(Range<usize>, HighlightStyle)>) -> Self {
        self.highlights = highlights;
        self
    }

    /// The level of the popups that the keywords open, and the keywords that the text underlines
    /// now: none while the user does not inspect the keywords of the window.
    pub(super) fn shown_keywords(&self, window: &Window, cx: &App) -> (usize, Arc<[KeywordSpan]>) {
        match &self.keywords {
            Keywords::Glossary => match state::inspected_glossary(window, cx) {
                Some(glossary) => (0, state::spans(&glossary, &self.text, cx)),
                None => (0, Arc::from([])),
            },
            Keywords::Links { level, links } => (*level, Arc::clone(links)),
        }
    }
}

impl RenderOnce for KeywordText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (level, spans) = self.shown_keywords(window, cx);
        if spans.is_empty() {
            return StyledText::new(self.text)
                .with_highlights(self.highlights)
                .into_any_element();
        }
        render_keywords(self.id, self.text, self.highlights, level, spans)
    }
}

/// `text` with `spans` underlined, where hovering a span opens its popup at `level`.
fn render_keywords(
    id: ElementId,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    level: usize,
    spans: Arc<[KeywordSpan]>,
) -> AnyElement {
    let underline = HighlightStyle {
        underline: Some(UnderlineStyle {
            thickness: px(1.),
            ..UnderlineStyle::default()
        }),
        ..HighlightStyle::default()
    };
    let underlines = spans.iter().map(|span| (span.range.clone(), underline));
    let styled = StyledText::new(text).with_highlights(combine_highlights(highlights, underlines));
    let layout = styled.layout().clone();
    InteractiveText::new(id, styled)
        .on_hover(move |index, event, window, cx| {
            let Some(index) = index else {
                return;
            };
            if !state::hover_opens(&event, cx) {
                return;
            }
            if let Some(span) = spans.iter().find(|span| span.range.contains(&index)) {
                let anchor = span_bounds(&layout, span.range.clone(), event.position);
                state::open_popup(level, &span.id, anchor, window, cx);
            }
        })
        .into_any_element()
}

/// The bounds of the text at `range` on its first line, or of the pointer at `pointer` when the
/// layout has no position for it.
fn span_bounds(layout: &TextLayout, range: Range<usize>, pointer: Point<Pixels>) -> Bounds<Pixels> {
    let line_height = layout.line_height();
    let start = layout.position_for_index(range.start).unwrap_or(pointer);
    let end = layout
        .position_for_index(range.end)
        .filter(|end| end.y == start.y)
        .map_or(start.x, |end| end.x);
    Bounds::from_corners(start, point(end, start.y + line_height))
}
