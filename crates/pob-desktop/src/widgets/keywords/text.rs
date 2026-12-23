//! [`KeywordText`]: text whose keywords show their definitions while Alt is held.

use std::ops::Range;
use std::sync::Arc;

use gpui::{
    App, ElementId, HighlightStyle, Hsla, IntoElement, RenderOnce, SharedString, StyledText, Window,
};
use pob_core::keywords::KeywordSpan;

use super::hover::KeywordHover;
use super::pin::PopupPresses;
use super::state;

/// Where the keywords of a text come from.
enum Keywords {
    /// The glossary of the window finds them in the text.
    Glossary,
    /// The links of the description of a popup, which open popups at `level`. `presses` handles
    /// the presses on the popup.
    Links {
        level: usize,
        links: Arc<[KeywordSpan]>,
        presses: PopupPresses,
    },
}

/// Text that underlines its keywords with dots while Alt is held, as in the game. Hovering a
/// keyword then opens a popup with its definition, and Alt+click pins it. Without Alt, it is plain
/// styled text.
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

    /// The description of a popup, with its links as the keywords, which open popups at `level`.
    pub(super) fn links(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        level: usize,
        links: Vec<KeywordSpan>,
        presses: PopupPresses,
    ) -> Self {
        Self {
            keywords: Keywords::Links {
                level,
                links: links.into(),
                presses,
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
            Keywords::Links { level, links, .. } => (*level, Arc::clone(links)),
        }
    }

    /// The styles of byte ranges of the text.
    #[cfg(test)]
    pub(crate) fn highlights(&self) -> &[(Range<usize>, HighlightStyle)] {
        &self.highlights
    }

    /// The keywords that the text underlines now, each with the color of its underline (`None`:
    /// the color of the text style).
    #[cfg(test)]
    pub(crate) fn resolved_underlines(
        &self,
        window: &Window,
        cx: &App,
    ) -> Vec<(Range<usize>, Option<Hsla>)> {
        let (_, spans) = self.shown_keywords(window, cx);
        let colors = span_colors(&self.highlights, &spans);
        spans
            .iter()
            .zip(colors.iter())
            .map(|(span, color)| (span.range.clone(), *color))
            .collect()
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
        let colors = span_colors(&self.highlights, &spans);
        let presses = match self.keywords {
            Keywords::Glossary => None,
            Keywords::Links { presses, .. } => Some(presses),
        };
        KeywordHover {
            id: self.id,
            text: StyledText::new(self.text).with_highlights(self.highlights),
            level,
            spans,
            colors,
            presses,
        }
        .into_any_element()
    }
}

/// The color of the text at the start of each of `spans`, where `highlights` set one.
fn span_colors(
    highlights: &[(Range<usize>, HighlightStyle)],
    spans: &[KeywordSpan],
) -> Arc<[Option<Hsla>]> {
    spans
        .iter()
        .map(|span| {
            highlights
                .iter()
                .find(|(range, _)| range.contains(&span.range.start))
                .and_then(|(_, style)| style.color)
        })
        .collect()
}
