//! Cache of the item view metadata that depends only on an item and the game data, so a view
//! after an edit reads again only the items that changed.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use pob_build::{
    CardCharacter, GameData, ItemControlsMeta, ItemCraftState, ItemReader, is_jewel_text,
};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_core::item::card::ItemCard;

use super::{item_name, item_title};

/// View metadata of one item. It depends only on the item, the game, the character, and the game
/// data.
#[derive(Debug, PartialEq)]
pub(crate) struct ItemMeta {
    /// Name and base lines of the item, without the `Rarity:` line.
    pub(crate) title: String,
    /// Upstream item name of the item list.
    pub(crate) name: String,
    /// Whether the item is a jewel.
    pub(crate) is_jewel: bool,
    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata.
    pub(crate) controls: ItemControlsMeta,
    /// Structured crafting state parsed from the item text.
    pub(crate) craft_state: ItemCraftState,
    /// Computed content of the item card. `None` when no game data is loaded.
    pub(crate) card: Option<ItemCard>,
}

impl ItemMeta {
    fn read(
        reader: &ItemReader<'_>,
        raw: &RawItem,
        game_data: Option<&GameData>,
        character: CardCharacter,
    ) -> Self {
        Self {
            title: item_title(&raw.text),
            name: item_name(&raw.text),
            is_jewel: is_jewel_text(&raw.text),
            controls: reader.controls(raw),
            craft_state: reader.craft_state(raw),
            card: game_data.and_then(|game_data| reader.card(raw, game_data, character)),
        }
    }
}

/// The game, character, and game data that the cached metadata was read with. The weak
/// reference keeps the game data allocation, so replacement data cannot use the same address
/// while the cache holds it.
#[derive(Debug)]
struct Source {
    game: Game,
    character: CardCharacter,
    game_data: Option<Weak<GameData>>,
}

impl Source {
    fn new(doc: &BuildDocument, game_data: Option<&Arc<GameData>>) -> Self {
        Self {
            game: doc.game,
            character: CardCharacter::of(doc),
            game_data: game_data.map(Arc::downgrade),
        }
    }

    fn matches(&self, doc: &BuildDocument, game_data: Option<&Arc<GameData>>) -> bool {
        self.game == doc.game
            && self.character == CardCharacter::of(doc)
            && match (&self.game_data, game_data) {
                (None, None) => true,
                (Some(cached), Some(game_data)) => cached.as_ptr() == Arc::as_ptr(game_data),
                _ => false,
            }
    }
}

/// Item metadata of the last viewed build, by item ID. Each entry keeps a copy of its item, and
/// an entry is used only when the item is still equal to that copy.
#[derive(Debug, Default)]
pub(crate) struct ItemViewCache {
    source: Option<Source>,
    entries: HashMap<u32, (RawItem, Arc<ItemMeta>)>,
}

impl ItemViewCache {
    /// Returns the metadata of each item of `doc`, in item order. It reads only the items that
    /// changed since the last call and keeps only the entries of the items of `doc`.
    pub(crate) fn item_metas(
        &mut self,
        doc: &BuildDocument,
        game_data: Option<&Arc<GameData>>,
    ) -> Vec<Arc<ItemMeta>> {
        if !self
            .source
            .as_ref()
            .is_some_and(|source| source.matches(doc, game_data))
        {
            self.entries.clear();
            self.source = Some(Source::new(doc, game_data));
        }
        // Building the reader builds the `PoE` 1 base table, so build it only on a cache miss.
        let mut reader = None;
        let mut kept = HashMap::with_capacity(doc.items.len());
        let metas = doc
            .items
            .iter()
            .map(|item| {
                if let Some((cached, meta)) = kept.get(&item.id)
                    && cached == item
                {
                    return Arc::clone(meta);
                }
                let entry = self
                    .entries
                    .remove(&item.id)
                    .filter(|(cached, _)| cached == item)
                    .unwrap_or_else(|| {
                        let reader = reader.get_or_insert_with(|| {
                            ItemReader::new(doc.game, game_data.map(Arc::as_ref))
                        });
                        (
                            item.clone(),
                            Arc::new(ItemMeta::read(
                                reader,
                                item,
                                game_data.map(Arc::as_ref),
                                CardCharacter::of(doc),
                            )),
                        )
                    });
                let meta = Arc::clone(&entry.1);
                kept.insert(item.id, entry);
                meta
            })
            .collect();
        self.entries = kept;
        metas
    }

    /// Number of cached items.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}
