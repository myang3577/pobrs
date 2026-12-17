//! Offsets in single-line text. All offsets are UTF-8 byte offsets unless the name says UTF-16.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

pub(super) fn previous_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find_map(|(index, _)| (index < offset).then_some(index))
        .unwrap_or(0)
}

pub(super) fn next_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .find_map(|(index, _)| (index > offset).then_some(index))
        .unwrap_or(text.len())
}

fn is_word(segment: &str) -> bool {
    segment.chars().any(char::is_alphanumeric)
}

/// The start of the word before `offset`, skipping spaces and punctuation.
pub(super) fn previous_word_start(text: &str, offset: usize) -> usize {
    text.split_word_bound_indices()
        .rfind(|(start, segment)| *start < offset && is_word(segment))
        .map_or(0, |(start, _)| start)
}

/// The end of the word after `offset`, skipping spaces and punctuation.
pub(super) fn next_word_end(text: &str, offset: usize) -> usize {
    text.split_word_bound_indices()
        .find(|(start, segment)| start + segment.len() > offset && is_word(segment))
        .map_or(text.len(), |(start, segment)| start + segment.len())
}

/// The word, space run, or punctuation mark at `offset`.
pub(super) fn segment_at(text: &str, offset: usize) -> Range<usize> {
    text.split_word_bound_indices()
        .map(|(start, segment)| start..start + segment.len())
        .find(|range| range.contains(&offset))
        .or_else(|| {
            text.split_word_bound_indices()
                .next_back()
                .map(|(start, segment)| start..start + segment.len())
        })
        .unwrap_or(0..0)
}

pub(super) fn offset_from_utf16(text: &str, offset_utf16: usize) -> usize {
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

pub(super) fn offset_to_utf16(text: &str, offset: usize) -> usize {
    text[..offset].chars().map(char::len_utf16).sum()
}

/// Replace line breaks with spaces so pasted text stays on one line.
pub(super) fn single_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\r', '\n'], " ")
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
    fn segment_at_finds_words_and_spaces() {
        let text = "alpha beta";
        assert_eq!(segment_at(text, 2), 0..5);
        assert_eq!(segment_at(text, 5), 5..6);
        assert_eq!(segment_at(text, text.len()), 6..10);
        assert_eq!(segment_at("", 0), 0..0);
    }

    #[test]
    fn utf16_offsets_round_trip() {
        let text = "e🙂漢";
        assert_eq!(offset_to_utf16(text, 5), 3);
        assert_eq!(offset_from_utf16(text, 3), 5);
        assert_eq!(offset_from_utf16(text, 99), text.len());
    }

    #[test]
    fn single_line_replaces_line_breaks() {
        assert_eq!(single_line("a\r\nb\nc\rd"), "a b c d");
    }
}
