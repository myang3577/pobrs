//! The text of the item text dialog of upstream `ItemsTab` (`ItemsTabClass:EditDisplayItemText`):
//! the dialog edits the item text without its `Rarity:` line, and a rarity drop-down gives the
//! rarity of text that has none.

/// The rarities of upstream `rarityDropList`, as `(value, label)`.
pub const RARITIES: [(&str, &str); 5] = [
    ("NORMAL", "Normal"),
    ("MAGIC", "Magic"),
    ("RARE", "Rare"),
    ("UNIQUE", "Unique"),
    ("RELIC", "Relic"),
];

/// The rarity of text without a known `Rarity:` line.
pub const DEFAULT_RARITY: &str = "RARE";

/// The byte range of the first line that is `Rarity: <word>`, with its line break, and its word.
fn rarity_line(raw: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let mut start = 0;
    for line in raw.split_inclusive('\n') {
        let end = start + line.len();
        if let Some(body) = line.strip_suffix('\n') {
            let body = body.strip_suffix('\r').unwrap_or(body);
            if let Some(word) = body.strip_prefix("Rarity: ")
                && !word.is_empty()
                && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                return Some((start..end, word));
            }
        }
        start = end;
    }
    None
}

/// The rarity value of `raw`, from [`RARITIES`], or [`DEFAULT_RARITY`] when it has none.
#[must_use]
pub fn rarity_of(raw: &str) -> &'static str {
    let Some((_, word)) = rarity_line(raw) else {
        return DEFAULT_RARITY;
    };
    let upper = word.to_uppercase();
    RARITIES
        .iter()
        .find(|(value, _)| *value == upper)
        .map_or(DEFAULT_RARITY, |(value, _)| value)
}

/// The item text that the dialog shows: without an `Item Class:` header and its first `Rarity:`
/// line, as upstream `Item:BuildRaw` writes no header.
#[must_use]
pub fn edited_text(raw: &str) -> String {
    let mut text = raw;
    if text.starts_with("Item Class: ")
        && let Some(end) = text.find('\n')
    {
        text = &text[end + 1..];
    }
    match rarity_line(text) {
        Some((range, _)) => format!("{}{}", &text[..range.start], &text[range.end..]),
        None => text.to_owned(),
    }
}

/// The item text of the dialog: `text` as it is when it starts with its rarity (after an
/// `Item Class:` line or not), else `text` after a `Rarity:` line of `rarity`.
#[must_use]
pub fn dialog_item_text(text: &str, rarity: &str) -> String {
    let body = if text.starts_with("Item Class: ") {
        text.find('\n').map_or("", |end| &text[end + 1..])
    } else {
        text
    };
    if body.starts_with("Rarity: ") {
        text.to_owned()
    } else {
        format!("Rarity: {rarity}\n{text}")
    }
}

#[cfg(test)]
mod tests {
    use super::{dialog_item_text, edited_text, rarity_of};

    #[test]
    fn shows_the_text_without_its_rarity_line_and_keeps_the_rarity_for_the_drop_down() {
        let raw = "Rarity: UNIQUE\nHeadhunter\nLeather Belt";
        assert_eq!(edited_text(raw), "Headhunter\nLeather Belt");
        assert_eq!(rarity_of(raw), "UNIQUE");
        assert_eq!(rarity_of("Steel Ring"), "RARE");
        assert_eq!(rarity_of("Rarity: Gem\nArc"), "RARE");
    }

    #[test]
    fn adds_the_chosen_rarity_only_to_text_without_one() {
        assert_eq!(
            dialog_item_text("Doom Bite\nSteel Ring", "MAGIC"),
            "Rarity: MAGIC\nDoom Bite\nSteel Ring"
        );
        assert_eq!(
            dialog_item_text("Rarity: RARE\nDoom Bite\nSteel Ring", "MAGIC"),
            "Rarity: RARE\nDoom Bite\nSteel Ring"
        );
        assert_eq!(
            dialog_item_text("Item Class: Rings\nRarity: RARE\nDoom Bite", "NORMAL"),
            "Item Class: Rings\nRarity: RARE\nDoom Bite"
        );
    }

    #[test]
    fn drops_the_item_class_header_of_in_game_text() {
        let raw = "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring";
        let text = edited_text(raw);
        assert_eq!(text, "Doom Bite\nSteel Ring");
        assert_eq!(
            dialog_item_text(&text, rarity_of(raw)),
            "Rarity: RARE\nDoom Bite\nSteel Ring"
        );
    }

    #[test]
    fn removes_only_the_first_rarity_line_and_keeps_a_last_line_without_a_break() {
        assert_eq!(
            edited_text("Doom Bite\nRarity: RARE\nRarity: MAGIC\nSteel Ring"),
            "Doom Bite\nRarity: MAGIC\nSteel Ring"
        );
        assert_eq!(
            edited_text("Doom Bite\nRarity: RARE"),
            "Doom Bite\nRarity: RARE"
        );
    }
}
