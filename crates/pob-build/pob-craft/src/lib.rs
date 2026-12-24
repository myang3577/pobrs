//! Item crafting: which modifiers a method can add, with which chances, and what it costs.
//!
//! A method compiles to game-neutral steps ([`step::Step`]). The sampler applies the steps to items
//! with random results. The rules of each game are in its own module, and all numbers come from the
//! game client ([`pob_data_gen::crafting`]). [`method::Assumptions`] holds those that the client
//! does not have.

pub mod item;
pub mod method;
pub mod odds;
pub mod plan;
pub mod poe1;
pub mod poe2;
pub mod pool;
mod rng;
pub mod sampler;
pub mod step;
pub mod target;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use pob_core::Game;
use pob_data_gen::crafting::{CraftMod, CraftingData, mod_id};
use pob_data_gen::game_data::{AffixSource, BaseItemDef, ItemAffixDef, ItemTypeDef};

use item::{Influence, allowed_slots};
use pool::{Affix, AffixId, GroupId, Names, TagId, TagSet, influence_tags};

/// A base item with interned tags.
#[derive(Debug, Clone)]
pub struct Base {
    /// The base in the game data bundle.
    pub def: BaseItemDef,
    /// `ItemClasses.Name` of the item type.
    pub classes: Vec<String>,
    /// More prefixes and suffixes that the implicit text allows.
    allowed_slots: [i8; 2],
    /// Whether the implicit text forbids other implicit modifiers.
    fixed_implicits: bool,
    tags: TagSet,
    influence: [Vec<TagId>; Influence::ALL.len()],
}

/// The bases, modifiers, and crafting rules of one game with indexes. Build it once for each game.
#[derive(Debug, Clone)]
pub struct Crafting {
    game: Game,
    data: CraftingData,
    bases: Vec<Base>,
    affixes: Vec<Affix>,
    by_source: HashMap<AffixSource, Vec<AffixId>>,
    by_mod_id: HashMap<String, Vec<AffixId>>,
    by_item: HashMap<String, Vec<AffixId>>,
    tags: Names,
    groups: Names,
    weight_tags: TagSet,
}

impl Crafting {
    /// Indexes the bases, item types, and modifiers of a game data bundle.
    ///
    /// # Errors
    ///
    /// Returns an error if a modifier has no crafting facts.
    pub fn new(
        data: CraftingData,
        bases: &[BaseItemDef],
        item_types: &std::collections::BTreeMap<String, ItemTypeDef>,
        affixes: &[ItemAffixDef],
    ) -> Result<Self, String> {
        let mut tags = Names::default();
        let mut families = Names::default();
        let mut groups = Names::default();
        let mut by_source: HashMap<AffixSource, Vec<AffixId>> = HashMap::new();
        let mut by_mod_id: HashMap<String, Vec<AffixId>> = HashMap::new();
        let mut by_item: HashMap<String, Vec<AffixId>> = HashMap::new();
        let bench_mods: HashMap<&str, &str> = data
            .bench
            .iter()
            .map(|def| (def.affix_id.as_str(), def.mod_id.as_str()))
            .collect();
        let mut compiled = Vec::with_capacity(affixes.len());
        for (index, def) in (0_u32..).zip(affixes) {
            let id = AffixId(index);
            by_source.entry(def.source).or_default().push(id);
            if let Some((item, _)) = def.id.split_once(':') {
                by_item.entry(item.to_owned()).or_default().push(id);
            }
            by_mod_id
                .entry(mod_id(&def.id).to_owned())
                .or_default()
                .push(id);
            compiled.push(Affix::compile(
                def,
                facts_of(&data, &bench_mods, def)?,
                &mut tags,
                &mut families,
                &mut groups,
            )?);
        }
        let weight_tags = compiled
            .iter()
            .flat_map(|affix| affix.weights.iter().chain(&affix.multipliers))
            .map(|&(tag, _)| tag)
            .collect();
        let bases = bases
            .iter()
            .map(|def| compile_base(def, item_types, &mut tags))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            game: data.game,
            data,
            bases,
            affixes: compiled,
            by_source,
            by_mod_id,
            by_item,
            tags,
            groups,
            weight_tags,
        })
    }

    /// The game.
    #[must_use]
    pub const fn game(&self) -> Game {
        self.game
    }

    /// The crafting rules of the client.
    #[must_use]
    pub const fn data(&self) -> &CraftingData {
        &self.data
    }

    /// The base at `index`, its position in the game data bundle.
    #[must_use]
    pub fn base(&self, index: u32) -> Option<&Base> {
        self.bases.get(index as usize)
    }

    /// The modifier `id`.
    ///
    /// # Panics
    ///
    /// Panics when `id` is not from this game data.
    #[must_use]
    pub fn affix(&self, id: AffixId) -> &Affix {
        &self.affixes[id.index()]
    }

    /// The modifiers of an upstream table.
    #[must_use]
    pub fn affixes_of(&self, source: AffixSource) -> &[AffixId] {
        self.by_source.get(&source).map_or(&[], Vec::as_slice)
    }

    /// The modifiers with the client id `Mods.Id`. Several tables can list the same modifier.
    #[must_use]
    pub fn affixes_with_mod_id(&self, id: &str) -> &[AffixId] {
        self.by_mod_id.get(id).map_or(&[], Vec::as_slice)
    }

    /// The modifiers of the essence or Liquid Emotion with the client id `BaseItemTypes.Id`.
    #[must_use]
    pub fn affixes_of_item(&self, base_id: &str) -> &[AffixId] {
        let name = base_id.rsplit('/').next().unwrap_or(base_id);
        self.by_item.get(name).map_or(&[], Vec::as_slice)
    }

    /// The tag with a client name, if the data has it.
    #[must_use]
    pub fn tag(&self, name: &str) -> Option<TagId> {
        self.tags.get(name).map(TagId)
    }

    /// The client name of `tag`.
    #[must_use]
    pub fn tag_name(&self, tag: TagId) -> &str {
        self.tags.name(tag.0)
    }

    /// The tier group with a client name (`ItemAffixDef::group`), if the data has it.
    #[must_use]
    pub fn group(&self, name: &str) -> Option<GroupId> {
        self.groups.get(name).map(GroupId)
    }

    /// The client name of `group`.
    #[must_use]
    pub fn group_name(&self, group: GroupId) -> &str {
        self.groups.name(group.0)
    }

    /// The tags that `influence` gives an item of the base at `index`.
    #[must_use]
    pub fn influence_tag_ids(&self, index: u32, influence: Influence) -> &[TagId] {
        self.base(index)
            .and_then(|base| base.influence.get(influence as usize))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether a spawn weight reads `tag`.
    #[must_use]
    pub(crate) fn is_weight_tag(&self, tag: TagId) -> bool {
        self.weight_tags.contains(tag)
    }

    /// Whether `affix` on an item changes the spawn weights of later rolls.
    #[must_use]
    pub fn changes_weights(&self, affix: AffixId) -> bool {
        self.affix(affix)
            .adds_tags
            .iter()
            .any(|&tag| self.is_weight_tag(tag))
    }
}

/// The implicit line of a base that keeps its implicit modifiers.
const FIXED_IMPLICITS: &str = "Implicit Modifiers Cannot Be Changed";

/// Facts of a bench modifier that the client turned off. No method adds it.
const NO_FACTS: &CraftMod = &CraftMod {
    families: Vec::new(),
    adds_tags: Vec::new(),
};

/// The crafting facts of `def`. `bench_mods` gives the client ids of the bench modifiers.
fn facts_of<'a>(
    data: &'a CraftingData,
    bench_mods: &HashMap<&str, &str>,
    def: &ItemAffixDef,
) -> Result<&'a CraftMod, String> {
    let bench = def.source == AffixSource::Master;
    let id = if bench {
        match bench_mods.get(def.id.as_str()) {
            Some(id) => id,
            None => return Ok(NO_FACTS),
        }
    } else {
        mod_id(&def.id)
    };
    data.mods
        .get(id)
        .ok_or_else(|| format!("modifier {id} has no crafting facts"))
}

fn compile_base(
    def: &BaseItemDef,
    item_types: &std::collections::BTreeMap<String, ItemTypeDef>,
    tags: &mut Names,
) -> Result<Base, String> {
    let mut own = TagSet::default();
    for tag in def.tags.iter().map(String::as_str).chain(["default"]) {
        own.insert(TagId(tags.intern(tag)?));
    }
    let mut influence: [Vec<TagId>; Influence::ALL.len()] = Default::default();
    for (ids, kind) in influence.iter_mut().zip(Influence::ALL) {
        for tag in influence_tags(def, kind.key()) {
            ids.push(TagId(tags.intern(&tag)?));
        }
    }
    let implicit = def.implicit.as_deref().unwrap_or_default();
    Ok(Base {
        allowed_slots: allowed_slots(implicit.lines()),
        fixed_implicits: implicit.lines().any(|line| line == FIXED_IMPLICITS),
        def: def.clone(),
        classes: item_types
            .get(&def.item_type)
            .map_or_default(|item_type| item_type.class_names.clone()),
        tags: own,
        influence,
    })
}
