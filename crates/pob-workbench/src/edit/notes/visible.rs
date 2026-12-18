//! Edits of the notes while the text area shows the text without its colour codes.
//!
//! Positions are UTF-8 byte offsets.

use std::ops::Range;

use super::color_codes::{color_selection, colored_parts};

/// A change of a text: the bytes `start..end` became `inserted`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    /// Start of the replaced range.
    pub start: usize,
    /// End of the replaced range.
    pub end: usize,
    /// The new text.
    pub inserted: String,
}

/// The notes and the caret in them, both with the colour codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesText {
    /// The text with its codes.
    pub text: String,
    /// Caret offset in `text`.
    pub caret: usize,
}

impl NotesText {
    /// A text with the caret at its end.
    #[must_use]
    pub fn at_end(text: String) -> Self {
        let caret = text.len();
        Self { text, caret }
    }
}

/// The text without its colour codes: what the notes show when the codes are hidden.
#[must_use]
pub fn visible_text(text: &str) -> String {
    colored_parts(text)
        .into_iter()
        .filter(|part| !part.is_code)
        .map(|part| &text[part.range])
        .collect()
}

/// The offset in `text` of an offset in its visible text. At a place with colour codes,
/// `after_codes` gives the offset after them, so that new text gets their colour.
fn text_index(text: &str, index: usize, after_codes: bool) -> usize {
    let mut visible = 0;
    for part in colored_parts(text) {
        if part.is_code {
            if visible == index && !after_codes {
                return part.range.start;
            }
        } else {
            let end = visible + part.range.len();
            if index < end || (index == end && !after_codes) {
                return part.range.start + index - visible;
            }
            visible = end;
        }
    }
    text.len()
}

/// The part of `text` that a selection of the visible text covers. A selection keeps the colour
/// codes at its two ends, except when it covers the whole visible text.
#[must_use]
pub fn text_range(text: &str, start: usize, end: usize) -> Range<usize> {
    if start == end {
        let at = text_index(text, start, true);
        return at..at;
    }
    if start == 0 && end == visible_text(text).len() {
        return 0..text.len();
    }
    text_index(text, start, true)..text_index(text, end, false)
}

/// The edit that changed `before` into `after`. The caret is at `caret` after the edit, so the
/// text after the caret did not change.
#[must_use]
pub fn find_edit(before: &str, after: &str, caret: usize) -> TextEdit {
    let max_suffix = before.len().min(after.len().saturating_sub(caret));
    let mut suffix = 0;
    for (left, right) in before.chars().rev().zip(after.chars().rev()) {
        if left != right || suffix + left.len_utf8() > max_suffix {
            break;
        }
        suffix += left.len_utf8();
    }
    let max_prefix = before.len().min(after.len()) - suffix;
    let mut prefix = 0;
    for (left, right) in before.chars().zip(after.chars()) {
        if left != right || prefix + left.len_utf8() > max_prefix {
            break;
        }
        prefix += left.len_utf8();
    }
    TextEdit {
        start: prefix,
        end: before.len() - suffix,
        inserted: after[prefix..after.len() - suffix].to_owned(),
    }
}

/// Replaces a part of the text with its codes and puts the caret after the new text.
#[must_use]
pub fn replace_range(text: &str, range: Range<usize>, inserted: &str) -> NotesText {
    let mut next = String::with_capacity(text.len() + inserted.len());
    next.push_str(&text[..range.start]);
    next.push_str(inserted);
    next.push_str(&text[range.end..]);
    NotesText {
        text: next,
        caret: range.start + inserted.len(),
    }
}

/// Applies an edit of the visible text to the text with its codes.
#[must_use]
pub fn apply_visible_edit(text: &str, edit: &TextEdit) -> NotesText {
    replace_range(text, text_range(text, edit.start, edit.end), &edit.inserted)
}

/// The offset in the visible text of an offset in the text with its codes.
#[must_use]
pub fn visible_index(text: &str, index: usize) -> usize {
    visible_text(&text[..index]).len()
}

/// The notes after a colour button, like upstream `SetColor`, for the selected `range` of the
/// text with its codes.
#[must_use]
pub fn colored_text(text: &str, range: Range<usize>, code: &str) -> NotesText {
    let colored = color_selection(&text[range.clone()], code);
    replace_range(text, range, &colored)
}

#[cfg(test)]
mod tests {
    use super::{TextEdit, apply_visible_edit, find_edit, text_range, visible_index, visible_text};

    const NOTES: &str = "^xFF0000red^7 rest";

    /// The notes after the user changed the visible text to `after`, with the caret at `caret`.
    fn edited(text: &str, after: &str, caret: usize) -> String {
        apply_visible_edit(text, &find_edit(&visible_text(text), after, caret)).text
    }

    fn edit(start: usize, end: usize, inserted: &str) -> TextEdit {
        TextEdit {
            start,
            end,
            inserted: inserted.to_owned(),
        }
    }

    #[test]
    fn finds_the_changed_part_of_the_text_at_the_caret() {
        assert_eq!(find_edit("abcde", "abccde", 4), edit(3, 3, "c"));
        assert_eq!(find_edit("abcde", "abde", 2), edit(2, 3, ""));
        assert_eq!(find_edit("abcde", "aby", 3), edit(2, 5, "y"));
        assert_eq!(find_edit("aé", "aéé", 5), edit(3, 3, "é"));
    }

    #[test]
    fn puts_the_caret_after_the_codes_so_new_text_gets_their_color() {
        assert_eq!(visible_text(NOTES), "red rest");
        assert_eq!(text_range(NOTES, 0, 0), 8..8);
        assert_eq!(text_range(NOTES, 3, 3), 13..13);
        assert_eq!(visible_index(NOTES, 13), 3);
    }

    #[test]
    fn keeps_the_codes_at_the_ends_of_a_selection_except_for_the_whole_text() {
        assert_eq!(text_range(NOTES, 0, 3), 8..11);
        assert_eq!(text_range(NOTES, 0, 8), 0..NOTES.len());
        assert_eq!(text_range(NOTES, 1, 8), 9..NOTES.len());
        assert_eq!(text_range(NOTES, 1, 2), 9..10);
    }

    #[test]
    fn keeps_leading_and_trailing_codes_on_partial_edits_at_the_ends() {
        let leading = "^xB97123Fire notes^7";
        assert_eq!(edited(leading, "fire notes", 1), "^xB97123fire notes^7");
        assert_eq!(edited(leading, "ire notes", 0), "^xB97123ire notes^7");

        let trailing = "Note: ^xB97123Ruby^7";
        assert_eq!(edited(trailing, "Note: Rub", 9), "Note: ^xB97123Rub^7");
        assert_eq!(edited(trailing, "Note: Rubx", 10), "Note: ^xB97123Rubx^7");
    }

    #[test]
    fn gives_new_text_the_color_of_the_codes_before_it() {
        assert_eq!(edited(NOTES, "redd rest", 4), "^xFF0000red^7d rest");
        assert_eq!(edited(NOTES, "Xred rest", 1), "^xFF0000Xred^7 rest");
        assert_eq!(edited(NOTES, "rd rest", 1), "^xFF0000rd^7 rest");
        assert_eq!(edited(NOTES, "rXd rest", 2), "^xFF0000rXd^7 rest");
    }

    #[test]
    fn drops_all_codes_with_all_text_and_makes_a_typed_code_a_code() {
        assert_eq!(edited(NOTES, "", 0), "");
        assert_eq!(edited("red", "^1red", 2), "^1red");
        assert_eq!(visible_text("^1red"), "red");
    }
}
