//! The keys of the cards of a [`DocumentHome`].

use gpui::{Context, KeyDownEvent, Window};

use super::super::DocumentHome;
use super::document_entry;
use crate::actions::in_text_control;

/// The position that `key` selects from `selected` in `count` cards in `columns` columns. Without
/// a selected card, a key that goes back selects the last card, and each other key the first.
fn next_position(
    key: &str,
    selected: Option<usize>,
    count: usize,
    columns: usize,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let Some(from) = selected else {
        return match key {
            "right" | "down" | "home" => Some(0),
            "left" | "up" | "end" => Some(last),
            _ => None,
        };
    };
    Some(match key {
        "left" => from.saturating_sub(1),
        "right" => (from + 1).min(last),
        "up" => from.checked_sub(columns).unwrap_or(from),
        // The last row can have no card below the selected one.
        "down" if from / columns < last / columns => (from + columns).min(last),
        "down" => from,
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// The arrows, Home, and End select a card, Enter opens the selected card, and the other keys
/// change it.
pub(super) fn on_key_down<H: DocumentHome>(
    home: &mut H,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    if in_text_control(window) {
        return;
    }
    let visible = home.visible_documents();
    let selected = home.selected_index(&visible);
    let entry = home
        .list_state()
        .selected
        .as_deref()
        .filter(|_| selected.is_some())
        .map(document_entry);
    let key = event.keystroke.key.as_str();
    let plain = !event.keystroke.modifiers.modified();
    let handled = if plain && key == "enter" {
        entry.is_some_and(|entry| {
            home.open_row(entry, cx);
            true
        })
    } else if let Some(position) = plain
        .then(|| next_position(key, selected, visible.len(), home.list_state().columns))
        .flatten()
    {
        let path = home.document_paths()[visible[position]].to_owned();
        home.select_document(&path, cx);
        home.list_state().reveal.set(true);
        true
    } else {
        entry.is_some_and(|entry| home.edit_with_key(&entry, event, window, cx))
    };
    if handled {
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use super::next_position;

    #[test]
    fn the_arrows_move_in_the_grid() {
        // Five cards in two columns: the last row has one card.
        let next = |key: &str, from: usize| next_position(key, Some(from), 5, 2);
        assert_eq!(next("right", 0), Some(1));
        assert_eq!(next("right", 1), Some(2));
        assert_eq!(next("right", 4), Some(4));
        assert_eq!(next("left", 0), Some(0));
        assert_eq!(next("down", 1), Some(3));
        assert_eq!(next("down", 3), Some(4));
        assert_eq!(next("down", 4), Some(4));
        assert_eq!(next("up", 3), Some(1));
        assert_eq!(next("up", 1), Some(1));
        assert_eq!(next("home", 3), Some(0));
        assert_eq!(next("end", 0), Some(4));
        assert_eq!(next("a", 0), None);
        assert_eq!(next_position("down", None, 5, 2), Some(0));
        assert_eq!(next_position("up", None, 5, 2), Some(4));
        assert_eq!(next_position("down", None, 0, 2), None);
    }
}
