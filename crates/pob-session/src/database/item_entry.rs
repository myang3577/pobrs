//! The entry of an item in the game.

use std::cmp::Reverse;

use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_data_gen::game_data::BaseItemDef;
use pob_data_gen::reference::{ReferenceCategory, ReferenceData};

use super::entries::{base_key, gem_options, unique_key};
use super::mechanics::viscera;
use super::{DatabaseCategory, EntryId};
use crate::assets::item_art::is_same_name;
use crate::import::trade::price_check::known::is_base;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};
use crate::{SessionError, Sessions};

impl Sessions {
    /// The entry of `item`: a unique item and a gem have their own, and each other item has the one
    /// of its base. `None` for an item without an entry.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded.
    pub fn item_entry(&self, game: Game, item: &GameItem) -> Result<Option<EntryId>, SessionError> {
        let loaded = self.game_data();
        let data = loaded.games().iter().find(|data| data.game == game);
        let data = data.ok_or(BuildError::GameDataNotLoaded(game))?;
        if item.is_beast() {
            return self.monster_entry(data, &item.base_type);
        }
        // An unidentified unique item shows only its base, which can have only one unique item.
        if item.rarity == GameItemRarity::Unique && item.title.is_none() {
            return Ok(match &self.possible_uniques(game, item)[..] {
                [name] => unique(data, name, &item.base_type),
                _ => thing(data, &item.base_type, &item.text),
            });
        }
        let name = item.wiki_page();
        Ok(match item.rarity {
            GameItemRarity::Unique => match unique(data, name, &item.base_type) {
                Some(entry) => Some(entry),
                None => self.reference_entry(game, name)?,
            },
            GameItemRarity::Gem => gem(data, &item.base_type).or_else(|| gem(data, name)),
            _ => match thing(data, name, &item.text) {
                Some(entry) => Some(entry),
                None => self.reference_entry(game, &item.base_type)?,
            },
        })
    }

    /// The entry of the item `name`, which a group of related items names.
    pub(crate) fn named_entry(
        &self,
        data: &GameData,
        rarity: GameItemRarity,
        name: &str,
    ) -> Option<EntryId> {
        let entry = match rarity {
            GameItemRarity::Unique => unique(data, name, ""),
            GameItemRarity::Gem => return gem(data, name),
            _ => thing(data, name, ""),
        };
        // Without the reference data, the name is only no link.
        entry.or_else(|| self.reference_entry(data.game, name).ok().flatten())
    }

    /// The entry of the monster `name`, such as a captured beast.
    pub(crate) fn monster_entry(
        &self,
        data: &GameData,
        name: &str,
    ) -> Result<Option<EntryId>, SessionError> {
        let mut spectres = data.data.minions.iter();
        let spectre = spectres
            .find(|(_, minion)| minion.monster.is_some() && is_same_name(&minion.name, name));
        if let Some((id, _)) = spectre {
            return Ok(Some(entry(DatabaseCategory::Monsters, id.clone())));
        }
        let dir = self.assets().data_dir(data.game);
        let reference = self.game_data().reference(data.game, dir.as_deref())?;
        let monsters = reference.entries.get(&ReferenceCategory::Monsters);
        let mut monsters = monsters.into_iter().flatten();
        let monster = monsters.find(|monster| is_same_name(&monster.name, name));
        Ok(monster.map(|monster| entry(DatabaseCategory::Monsters, monster.id.clone())))
    }

    /// The currency, the fragment, the divination card or the map `name`. A blighted map has the
    /// entry of its tier.
    fn reference_entry(&self, game: Game, name: &str) -> Result<Option<EntryId>, SessionError> {
        let dir = self.assets().data_dir(game);
        let data = self.game_data().reference(game, dir.as_deref())?;
        let blighted = ["Blighted ", "Blight-ravaged "]
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix));
        let names = [Some(name), blighted];
        let mut names = names.into_iter().flatten();
        Ok(names.find_map(|name| item_of(&data, name)))
    }
}

const fn entry(category: DatabaseCategory, key: String) -> EntryId {
    EntryId { category, key }
}

/// The unique item `name`. Some share their name, and then `base` decides.
fn unique(data: &GameData, name: &str, base: &str) -> Option<EntryId> {
    let named = || {
        let uniques = data.data.uniques.iter();
        uniques.filter(|unique| is_same_name(&unique.name, name))
    };
    let found = named().find(|unique| is_base(&unique.base_name, base));
    let found = found.or_else(|| named().next())?;
    let key = unique_key(&found.name, &found.base_name);
    Some(entry(DatabaseCategory::Uniques, key))
}

/// The gem `name`. The database has a support gem without the last word of its name.
fn gem(data: &GameData, name: &str) -> Option<EntryId> {
    let gems = gem_options(data);
    let names = [Some(name), name.strip_suffix(" Support")];
    let found = names
        .into_iter()
        .flatten()
        .find_map(|name| gems.iter().find(|gem| is_same_name(&gem.name, name)))?;
    Some(entry(DatabaseCategory::Gems, found.gem_id.clone()))
}

/// The rune, the tattoo or the base `name` of an item with the text `text`.
fn thing(data: &GameData, name: &str, text: &str) -> Option<EntryId> {
    let mut runes = data.data.runes.iter();
    if let Some(rune) = runes.find(|rune| is_same_name(&rune.name, name)) {
        return Some(entry(DatabaseCategory::Runes, rune.base_id.clone()));
    }
    let mut tattoos = data.data.tattoos.iter();
    if let Some(tattoo) = tattoos.find(|tattoo| is_same_name(&tattoo.name, name)) {
        return Some(entry(DatabaseCategory::Tattoos, tattoo.name.clone()));
    }
    // A Viscera without items has no entry.
    let has_items = |base: &BaseItemDef| {
        let mut viscera = data.data.viscera.iter();
        base.item_type != viscera::ITEM_TYPE || viscera.any(|item| item.base_name == base.name)
    };
    let bases = data.data.bases.iter();
    let bases = bases.filter(|base| !base.hidden && is_base(&base.name, name) && has_items(base));
    // The first of the bases that fit best.
    let base = bases.min_by_key(|base| Reverse(common_lines(base, text)))?;
    let key = base_key(base.base_id.as_deref(), &base.name);
    Some(entry(DatabaseCategory::Bases, key))
}

/// The entry of `data` of the item `name`.
fn item_of(data: &ReferenceData, name: &str) -> Option<EntryId> {
    data.entries.iter().find_map(|(category, entries)| {
        let mut entries = entries.iter().filter(|_| category.has_items());
        let found = entries.find(|entry| is_same_name(&entry.name, name))?;
        Some(entry(
            DatabaseCategory::Reference(*category),
            found.id.clone(),
        ))
    })
}

/// The number of defences and implicits of `base` that the item text `text` has. Some bases share
/// their name and differ only in these, such as the Two-Stone Rings.
fn common_lines(base: &BaseItemDef, text: &str) -> usize {
    let letters = |line: &str| -> String { line.chars().filter(|ch| ch.is_alphabetic()).collect() };
    let lines: Vec<String> = text.lines().map(letters).collect();
    let defences = base
        .sub_type
        .iter()
        .flat_map(|defences| defences.split('/'));
    let implicits = base.implicit.iter().flat_map(|implicit| implicit.lines());
    defences
        .chain(implicits)
        .map(letters)
        .filter(|part| lines.iter().any(|line| line.starts_with(part.as_str())))
        .count()
}
