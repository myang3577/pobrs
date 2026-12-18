//! The colour codes of upstream texts: `^` and a digit, or `^x` and six hexadecimal digits.

use std::ops::Range;

/// The colour of `^` and a digit.
const DIGIT_COLORS: [u32; 10] = [
    0x00_00_00, 0xff_00_00, 0x00_ff_00, 0x00_00_ff, 0xff_ff_00, 0xff_00_ff, 0x00_ff_ff, 0xff_ff_ff,
    0xb3_b3_b3, 0x66_66_66,
];

/// The code that sets the default colour.
const DEFAULT_CODE: &str = "^7";
/// The colour of text before the first code.
pub const DEFAULT_COLOR: u32 = 0xff_ff_ff;
const HEX_DIGITS: usize = 6;

/// A colour button of the Notes tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorButton {
    /// Button label.
    pub label: &'static str,
    /// The code that the button inserts.
    pub code: &'static str,
    /// The colour of the code as `0xRRGGBB`.
    pub color: u32,
}

const fn button(label: &'static str, code: &'static str, color: u32) -> ColorButton {
    ColorButton { label, code, color }
}

/// The colour buttons of the upstream Notes tab, from `colorCodes` in `Global.lua`.
pub const COLOR_BUTTONS: [ColorButton; 12] = [
    button("NORMAL", "^xC8C8C8", 0xc8_c8_c8),
    button("MAGIC", "^x8888FF", 0x88_88_ff),
    button("RARE", "^xFFFF77", 0xff_ff_77),
    button("UNIQUE", "^xAF6025", 0xaf_60_25),
    button("FIRE", "^xB97123", 0xb9_71_23),
    button("COLD", "^x3F6DB3", 0x3f_6d_b3),
    button("LIGHTNING", "^xADAA47", 0xad_aa_47),
    button("CHAOS", "^xD02090", 0xd0_20_90),
    button("STRENGTH", "^xE05030", 0xe0_50_30),
    button("DEXTERITY", "^x70FF70", 0x70_ff_70),
    button("INTELLIGENCE", "^x7070FF", 0x70_70_ff),
    button("DEFAULT", DEFAULT_CODE, DEFAULT_COLOR),
];

/// A part of a text with one colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColoredPart {
    /// Byte range in the whole text.
    pub range: Range<usize>,
    /// Colour as `0xRRGGBB`.
    pub color: u32,
    /// Whether the part is a colour code.
    pub is_code: bool,
}

/// The colour code at the start of `rest`: its length and colour.
fn code_at(rest: &str) -> Option<(usize, u32)> {
    let bytes = rest.as_bytes();
    if bytes.first() != Some(&b'^') {
        return None;
    }
    match bytes.get(1)? {
        digit @ b'0'..=b'9' => Some((2, DIGIT_COLORS[usize::from(digit - b'0')])),
        b'x' => {
            let hex = rest.get(2..2 + HEX_DIGITS)?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(hex, 16)
                .ok()
                .map(|color| (2 + HEX_DIGITS, color))
        }
        _ => None,
    }
}

/// Byte ranges of the colour codes in `text` and their colours, in text order.
fn codes(text: &str) -> impl Iterator<Item = (Range<usize>, u32)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        while let Some(offset) = text.get(at..)?.find('^') {
            let start = at + offset;
            if let Some((len, color)) = code_at(&text[start..]) {
                at = start + len;
                return Some((start..at, color));
            }
            at = start + 1;
        }
        None
    })
}

/// Splits a text at its colour codes. Joined, the parts are the text.
#[must_use]
pub fn colored_parts(text: &str) -> Vec<ColoredPart> {
    let mut parts = Vec::new();
    let mut color = DEFAULT_COLOR;
    let mut end = 0;
    for (range, code_color) in codes(text) {
        parts.push(ColoredPart {
            range: end..range.start,
            color,
            is_code: false,
        });
        color = code_color;
        end = range.end;
        parts.push(ColoredPart {
            range,
            color,
            is_code: true,
        });
    }
    parts.push(ColoredPart {
        range: end..text.len(),
        color,
        is_code: false,
    });
    parts.retain(|part| !part.range.is_empty());
    parts
}

/// The text for a colour button, like upstream `SetColor`: the code at the caret, or the
/// selected text in the colour and then the last colour of the selected text.
#[must_use]
pub fn color_selection(selected: &str, code: &str) -> String {
    if selected.is_empty() {
        return code.to_owned();
    }
    let mut last = DEFAULT_CODE;
    let mut plain = String::with_capacity(selected.len());
    let mut end = 0;
    for (range, _) in codes(selected) {
        let found = &selected[range.clone()];
        if found.len() == 2 + HEX_DIGITS {
            plain.push_str(&selected[end..range.start]);
            end = range.end;
            last = found;
        }
    }
    plain.push_str(&selected[end..]);
    format!("{code}{plain}{last}")
}

#[cfg(test)]
mod tests {
    use super::{COLOR_BUTTONS, color_selection, colored_parts};

    #[test]
    fn splits_a_text_at_its_color_codes() {
        let text = "plain^1red^xAf6025unique^7";
        let parts: Vec<_> = colored_parts(text)
            .into_iter()
            .map(|part| {
                (
                    part.range.start,
                    part.color,
                    part.is_code,
                    &text[part.range],
                )
            })
            .collect();
        assert_eq!(
            parts,
            [
                (0, 0xff_ff_ff, false, "plain"),
                (5, 0xff_00_00, true, "^1"),
                (7, 0xff_00_00, false, "red"),
                (10, 0xaf_60_25, true, "^xAf6025"),
                (18, 0xaf_60_25, false, "unique"),
                (24, 0xff_ff_ff, true, "^7"),
            ]
        );
    }

    #[test]
    fn finds_no_code_in_texts_without_one() {
        for text in ["", "^", "^x12345", "^xGGGGGG", "a ^ b", "^^", "^xé12345"] {
            assert!(
                !colored_parts(text).iter().any(|part| part.is_code),
                "{text}"
            );
        }
    }

    #[test]
    fn keeps_all_text() {
        let text = "^^1a\n^x123456^7\tb^é";
        let joined: String = colored_parts(text)
            .into_iter()
            .map(|part| &text[part.range])
            .collect();
        assert_eq!(joined, text);
    }

    #[test]
    fn colors_a_selection_like_upstream() {
        for (selected, expected) in [
            ("", "^x8888FF"),
            ("text", "^x8888FFtext^7"),
            ("a^xFFFF77b", "^x8888FFab^xFFFF77"),
            ("a^1b", "^x8888FFa^1b^7"),
        ] {
            assert_eq!(
                color_selection(selected, "^x8888FF"),
                expected,
                "{selected}"
            );
        }
    }

    #[test]
    fn has_the_upstream_buttons_in_rows_of_four() {
        let labels: Vec<_> = COLOR_BUTTONS.iter().map(|b| b.label).collect();
        assert_eq!(labels[..4], ["NORMAL", "MAGIC", "RARE", "UNIQUE"]);
        assert_eq!(labels[11], "DEFAULT");
    }
}
