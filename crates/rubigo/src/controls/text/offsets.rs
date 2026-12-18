//! Text boundary, word, line, and UTF-16 offset helpers shared by text controls.
//!
//! All offsets are UTF-8 byte offsets unless the name says UTF-16.

use std::{borrow::Cow, ops::Range};

use unicode_segmentation::UnicodeSegmentation;

/// The grapheme boundary immediately before `offset`, or `0`.
pub(super) fn previous_boundary(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    text[..clamped]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(index, _)| index)
}

/// The grapheme boundary immediately after `offset`, or `text.len()`.
pub(super) fn next_boundary(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    text[clamped..]
        .graphemes(true)
        .next()
        .map_or(text.len(), |grapheme| clamped + grapheme.len())
}

fn is_word(segment: &str) -> bool {
    segment.chars().any(char::is_alphanumeric)
}

/// The start of the word before `offset`, skipping spaces, newlines, and punctuation.
pub(super) fn previous_word_start(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    text[..clamped]
        .split_word_bound_indices()
        .rev()
        .find(|(_, segment)| is_word(segment))
        .map_or(0, |(start, _)| start)
}

/// The end of the word after `offset`, skipping spaces, newlines, and punctuation.
pub(super) fn next_word_end(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    text[clamped..]
        .split_word_bound_indices()
        .find(|(_, segment)| is_word(segment))
        .map_or(text.len(), |(start, segment)| {
            clamped + start + segment.len()
        })
}

/// The byte range of the logical line containing `offset`, excluding its line break.
pub(super) fn line_range_at(text: &str, offset: usize) -> Range<usize> {
    let clamped = clamp_char_boundary(text, offset);
    let start = text[..clamped].rfind('\n').map_or(0, |index| index + 1);
    let end = text[clamped..]
        .find('\n')
        .map_or(text.len(), |index| clamped + index);
    start..end
}

/// The word, space run, or punctuation mark at `offset` within its logical line.
pub(super) fn segment_at(text: &str, offset: usize) -> Range<usize> {
    let line = line_range_at(text, offset);
    let slice = &text[line.clone()];
    let local = clamp_char_boundary(text, offset).saturating_sub(line.start);
    slice
        .split_word_bound_indices()
        .map(|(start, segment)| start..start + segment.len())
        .find(|range| range.contains(&local))
        .or_else(|| {
            slice
                .split_word_bound_indices()
                .next_back()
                .map(|(start, segment)| start..start + segment.len())
        })
        .map_or(line.start..line.start, |range| {
            line.start + range.start..line.start + range.end
        })
}

/// Clamp `offset` to `text.len()` and move back to a UTF-8 char boundary if needed.
pub(super) fn clamp_char_boundary(text: &str, offset: usize) -> usize {
    let mut index = offset.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Convert a UTF-16 code-unit offset into a UTF-8 byte offset in `text`.
pub(super) fn offset_from_utf16(text: &str, offset_utf16: usize) -> usize {
    if text.is_ascii() {
        return offset_utf16.min(text.len());
    }
    let mut offset = 0;
    let mut count = 0;
    for character in text.chars() {
        if count >= offset_utf16 {
            break;
        }
        count += character.len_utf16();
        offset += character.len_utf8();
    }
    offset
}

/// Convert a UTF-8 byte offset in `text` into a UTF-16 code-unit offset.
pub(super) fn offset_to_utf16(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    if text.is_ascii() {
        return clamped;
    }
    text[..clamped].chars().map(char::len_utf16).sum()
}

/// Replace line breaks with spaces so pasted text stays on one line.
pub(super) fn single_line(text: &str) -> Cow<'_, str> {
    if text.contains(['\r', '\n']) {
        Cow::Owned(text.replace("\r\n", " ").replace(['\r', '\n'], " "))
    } else {
        Cow::Borrowed(text)
    }
}

/// Normalize CRLF and CR line endings to LF for multi-line buffers.
pub(super) fn normalize_newlines(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapheme_boundaries_keep_clusters_together() {
        let text = "ae\u{301}🙂";
        assert_eq!(next_boundary(text, 1), 4);
        assert_eq!(previous_boundary(text, 4), 1);
        assert_eq!(next_boundary(text, 4), text.len());
        assert_eq!(previous_boundary(text, 0), 0);
    }

    #[test]
    fn word_moves_skip_spaces_and_punctuation() {
        let text = "alpha, beta  gamma";
        assert_eq!(previous_word_start(text, text.len()), 13);
        assert_eq!(previous_word_start(text, 13), 7);
        assert_eq!(previous_word_start(text, 9), 7);
        assert_eq!(previous_word_start(text, 3), 0);
        assert_eq!(next_word_end(text, 0), 5);
        assert_eq!(next_word_end(text, 5), 11);
        assert_eq!(next_word_end(text, 13), text.len());
    }

    #[test]
    fn segment_at_finds_words_and_stays_within_line() {
        let text = "alpha beta\ngamma";
        assert_eq!(segment_at(text, 2), 0..5);
        assert_eq!(segment_at(text, 5), 5..6);
        assert_eq!(segment_at(text, 10), 6..10);
        assert_eq!(segment_at(text, 12), 11..16);
        assert_eq!(segment_at("", 0), 0..0);
    }

    #[test]
    fn line_range_at_handles_multi_line_and_empty_lines() {
        let text = "one\n\ntwo";
        assert_eq!(line_range_at(text, 0), 0..3);
        assert_eq!(line_range_at(text, 3), 0..3);
        assert_eq!(line_range_at(text, 4), 4..4);
        assert_eq!(line_range_at(text, 6), 5..8);
    }

    #[test]
    fn utf16_offsets_round_trip() {
        let text = "e🙂漢";
        assert_eq!(offset_to_utf16(text, 5), 3);
        assert_eq!(offset_from_utf16(text, 3), 5);
        assert_eq!(offset_from_utf16(text, 99), text.len());

        let ascii = "hello world";
        assert_eq!(offset_to_utf16(ascii, 5), 5);
        assert_eq!(offset_from_utf16(ascii, 5), 5);
    }

    #[test]
    fn line_break_helpers_normalize_endings() {
        assert_eq!(single_line("a\r\nb\nc\rd"), "a b c d");
        assert!(matches!(single_line("plain"), Cow::Borrowed(_)));
        assert_eq!(normalize_newlines("a\r\nb\nc\rd"), "a\nb\nc\nd");
        assert!(matches!(normalize_newlines("a\nb"), Cow::Borrowed(_)));
    }
}
