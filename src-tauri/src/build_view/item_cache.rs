//! Cache of the item view metadata that depends only on an item and the game data, so a view
//! after an edit reads again only the items that changed.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use pob_app::{GameBundle, ItemControlsMeta, ItemCraftState, ItemReader, is_jewel_text};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_core::item::card::ItemCard;

use super::item_views::item_title;

/// View metadata of one item. It depends only on the item, the game, the character level, and the
/// game data.
#[derive(Debug, PartialEq)]
pub(crate) struct ItemMeta {
    /// Name and base lines of the item, without the `Rarity:` line.
    pub(crate) title: String,
    /// Whether the item is a jewel.
    pub(crate) is_jewel: bool,
    /// Equipment slots that can accept the item.
    pub(crate) compatible_slots: Vec<String>,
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
        bundle: Option<&GameBundle>,
        level: u32,
    ) -> Self {
        Self {
            title: item_title(&raw.text),
            is_jewel: is_jewel_text(&raw.text),
            compatible_slots: reader.compatible_slots(raw),
            controls: reader.controls(raw),
            craft_state: reader.craft_state(raw),
            card: bundle.and_then(|bundle| reader.card(raw, &bundle.constants, level)),
        }
    }
}

/// The game, character level, and game data that the cached metadata was read with. The weak
/// reference keeps the bundle allocation, so a later bundle cannot get the same address while the
/// cache holds it.
#[derive(Debug)]
struct Source {
    game: Game,
    level: u32,
    bundle: Option<Weak<GameBundle>>,
}

impl Source {
    fn new(doc: &BuildDocument, bundle: Option<&Arc<GameBundle>>) -> Self {
        Self {
            game: doc.game,
            level: doc.meta.level,
            bundle: bundle.map(Arc::downgrade),
        }
    }

    fn matches(&self, doc: &BuildDocument, bundle: Option<&Arc<GameBundle>>) -> bool {
        self.game == doc.game
            && self.level == doc.meta.level
            && match (&self.bundle, bundle) {
                (None, None) => true,
                (Some(cached), Some(bundle)) => cached.as_ptr() == Arc::as_ptr(bundle),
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
        bundle: Option<&Arc<GameBundle>>,
    ) -> Vec<Arc<ItemMeta>> {
        if !self
            .source
            .as_ref()
            .is_some_and(|source| source.matches(doc, bundle))
        {
            self.entries.clear();
            self.source = Some(Source::new(doc, bundle));
        }
        let data = bundle.map(|bundle| &bundle.data);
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
                        let reader = reader.get_or_insert_with(|| ItemReader::new(doc.game, data));
                        (
                            item.clone(),
                            Arc::new(ItemMeta::read(
                                reader,
                                item,
                                bundle.map(Arc::as_ref),
                                doc.meta.level,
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
