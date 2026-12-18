//! The Notes section of the Preview tab: the build notes in their colours, without the colour
//! codes.

use std::ops::Range;

use crate::edit::notes::colored_parts;

/// The notes as the Preview tab shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewNotes {
    /// The text without its colour codes.
    pub text: String,
    /// The colour of each part of `text` as `0xRRGGBB`, in text order.
    pub colors: Vec<(Range<usize>, u32)>,
}

/// The notes of the build without their colour codes. `None` when no visible text is left.
#[must_use]
pub fn preview_notes(notes: &str) -> Option<PreviewNotes> {
    let mut shown = PreviewNotes {
        text: String::new(),
        colors: Vec::new(),
    };
    for part in colored_parts(notes)
        .into_iter()
        .filter(|part| !part.is_code)
    {
        let start = shown.text.len();
        shown.text.push_str(&notes[part.range]);
        shown.colors.push((start..shown.text.len(), part.color));
    }
    (!shown.text.trim().is_empty()).then_some(shown)
}

#[cfg(test)]
mod tests {
    use super::{PreviewNotes, preview_notes};

    #[test]
    fn shows_the_notes_in_their_colors_without_the_codes() {
        let notes = preview_notes("Intro ^xFF0000red^7 rest");
        assert_eq!(
            notes,
            Some(PreviewNotes {
                text: "Intro red rest".to_owned(),
                colors: vec![(0..6, 0xff_ff_ff), (6..9, 0xff_00_00), (9..14, 0xff_ff_ff)],
            })
        );
    }

    #[test]
    fn has_no_notes_without_visible_text() {
        assert_eq!(preview_notes(""), None);
        assert_eq!(preview_notes(" \n\t "), None);
        assert_eq!(preview_notes("^1^xFF0000 \n^7"), None);
    }
}
