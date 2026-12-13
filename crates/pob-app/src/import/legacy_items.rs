//! Item text with the current base names (`PoE` 2 `data.renamedBases`).

use std::borrow::Cow;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::with_current_base_names;

/// Returns `text` with the 1.0 names of the renamed `PoE` 2 bases, as upstream writes an item
/// after it parses it.
pub(crate) fn current_item_text<'t>(
    game: Game,
    text: &'t str,
    data: Option<&GameDataBundle>,
) -> Cow<'t, str> {
    match (game, data) {
        (Game::Poe2, Some(data)) => {
            with_current_base_names(text, data).map_or(Cow::Borrowed(text), Cow::Owned)
        }
        _ => Cow::Borrowed(text),
    }
}

/// Gives the items of a loaded build the current base names.
pub(super) fn convert_renamed_bases(doc: &mut BuildDocument, data: &GameDataBundle) {
    if doc.game != Game::Poe2 {
        return;
    }
    for item in &mut doc.items {
        if let Some(text) = with_current_base_names(&item.text, data) {
            item.text = text;
        }
    }
}
