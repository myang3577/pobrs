//! Item text on the clipboard: what the copy and paste shortcuts of the Gear page accept, and the
//! items that the overlay makes the game copy.

pub mod game_item;
#[cfg(test)]
mod game_item_tests;

use super::card::ItemDisplay;

/// Item text with Windows and old Mac line endings changed to `\n`, without surrounding
/// whitespace, as the item parser expects.
#[must_use]
pub fn normalize_item_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_owned()
}

/// Whether pasted text looks like Path of Exile item text: at least 2 lines, with a `Rarity:` or
/// `Item Class:` line or a `--------` separator.
#[must_use]
pub fn looks_like_item_text(text: &str) -> bool {
    let normalized = normalize_item_text(text);
    if normalized
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
        < 2
    {
        return false;
    }
    normalized.lines().any(|line| {
        line.starts_with("Rarity:") || line.starts_with("Item Class:") || line == "--------"
    })
}

/// The display name of item text, for status messages.
#[must_use]
pub fn item_display_name(raw: &str) -> String {
    let display = ItemDisplay::parse(raw, None);
    if !display.name.is_empty() {
        return display.name;
    }
    display.base_type.unwrap_or_else(|| "item".to_owned())
}

#[cfg(test)]
mod tests {
    use super::{item_display_name, looks_like_item_text, normalize_item_text};

    #[test]
    fn detects_path_of_exile_item_text() {
        let detected: Vec<bool> = [
            "Rarity: RARE\nTitan Cord\nLeather Belt",
            "Item Class: Belts\nRarity: Rare\nTitan Cord",
            "Titan Cord\n--------\nLeather Belt",
            "Titan Cord\r\n--------\r\nLeather Belt",
            "Rarity: RARE",
            "just some\nwords",
        ]
        .into_iter()
        .map(looks_like_item_text)
        .collect();
        assert_eq!(detected, [true, true, true, true, false, false]);
    }

    #[test]
    fn normalizes_line_endings_and_names_items() {
        assert_eq!(normalize_item_text(" a\r\nb\rc \n"), "a\nb\nc");
        assert_eq!(
            item_display_name("Rarity: RARE\nTitan Cord\nLeather Belt"),
            "Titan Cord"
        );
        assert_eq!(item_display_name(""), "item");
    }
}
