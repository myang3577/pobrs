//! A small game with gloves (base 0), an abyss jewel (base 1), and a flask (base 2).
//!
//! The gloves roll prefixes with the weights Life 100, Mana 100, and Phys 200, and suffixes with
//! Fire 1 and 2 (100 each, one family), Cold 1 and 2 (the same), Speed 150, and Cast 50. Hunter
//! adds Cold 3.

use pob_core::Game;
use pob_data_gen::crafting::CraftingData;
use pob_data_gen::game_data::ItemAffixDef;
use serde_json::{from_value, json};

use super::small_game::{affixes, client_rules, position};
use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::method::{Assumptions, NotUsable, Rules};
use crate::poe1::Method;
use crate::pool::{AffixId, Slot};
use crate::sampler::Sampler;
use crate::step::CountChances;

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;
pub(super) type Checked<T> = Result<T, Box<dyn std::error::Error>>;

const ITEMS: u32 = 20_000;

/// The small game with its modifiers.
pub(super) struct Small {
    pub(super) crafting: Crafting,
    pub(super) assumptions: Assumptions,
}

impl Small {
    /// The game. New magic and rare items have `count` modifiers.
    pub(super) fn with_count(count: u8) -> Checked<Self> {
        let mut gloves = pob_fixtures::item_base("Test Gloves", "Gloves", &["gloves"]);
        gloves["influence_tags"] = json!({ "shaper": "gloves_shaper", "elder": "gloves_elder",
            "basilisk": "gloves_hunter" });
        let mut jewel = pob_fixtures::item_base("Test Eye", "Jewel", &["abyss_jewel"]);
        jewel["sub_type"] = json!("Abyss");
        let flask = pob_fixtures::item_base("Test Flask", "Flask", &["flask"]);
        let bases = from_value::<Vec<_>>(json!([gloves, jewel, flask]))?;
        let affixes: Vec<ItemAffixDef> = from_value(affixes())?;
        let data: CraftingData = from_value(client_rules())?;
        assert_eq!(data.game, Game::Poe1);
        let item_types = from_value(pob_fixtures::item_types("poe1"))?;
        Ok(Self {
            crafting: Crafting::new(data, &bases, &item_types, &affixes)?,
            assumptions: Assumptions {
                magic_mods: CountChances::exactly(count),
                rare_mods: CountChances::exactly(count),
            },
        })
    }

    /// Why `item` cannot take `method`.
    pub(super) fn blocked(&self, item: &CraftItem, method: &Method) -> Option<NotUsable> {
        method.steps(&self.crafting, item, &self.assumptions).err()
    }

    /// The share of the results of `method` that `hit` accepts. Every result must be valid.
    pub(super) fn share(
        &self,
        item: &CraftItem,
        method: &Method,
        hit: impl Fn(&CraftItem) -> bool,
    ) -> Checked<f64> {
        let steps = method
            .steps(&self.crafting, item, &self.assumptions)
            .map_err(|reason| format!("{method:?}: {reason}"))?;
        let mut sampler = Sampler::new(&self.crafting, 7);
        let mut hits = 0;
        for _ in 0..ITEMS {
            let mut result = item.clone();
            sampler.apply(&mut result, &steps, &|_, _| 0);
            assert!(self.crafting.is_valid(&result), "{method:?}: {result:?}");
            hits += u32::from(hit(&result));
        }
        Ok(f64::from(hits) / f64::from(ITEMS))
    }

    /// Fails unless `hit` has `chance` within 5 standard errors.
    pub(super) fn assert_chance(
        &self,
        item: &CraftItem,
        method: &Method,
        chance: f64,
        hit: impl Fn(&CraftItem) -> bool,
    ) -> TestResult {
        let share = self.share(item, method, hit)?;
        let error = (chance * (1.0 - chance) / f64::from(ITEMS)).sqrt();
        assert!(
            (share - chance).abs() <= error.mul_add(5.0, 1e-9),
            "{method:?}: {share} is not {chance}"
        );
        Ok(())
    }
}

/// The position of the modifier `id`.
pub(super) fn id_of(id: &str) -> AffixId {
    let at = position(id).and_then(|(at, _)| u32::try_from(at).ok());
    AffixId(at.unwrap_or(u32::MAX))
}

/// Whether `item` has the modifier `id`.
pub(super) fn has(item: &CraftItem, id: &str) -> bool {
    item.affixes()
        .chain(item.implicits.iter().copied())
        .any(|affix| affix == id_of(id))
}

/// Gloves of item level 100 with modifiers. Those of the bench are crafted.
pub(super) fn gloves(rarity: Rarity, mods: &[&str]) -> CraftItem {
    let item_mod = |id: &&str| {
        let slot = match position(id) {
            Some((_, true)) => Slot::Prefix,
            _ => Slot::Suffix,
        };
        let kind = if id.starts_with("master_") {
            ModKind::Crafted
        } else {
            ModKind::Rolled
        };
        ItemMod::Known {
            affix: id_of(id),
            slot,
            kind,
            fractured: false,
        }
    };
    CraftItem {
        rarity,
        mods: mods.iter().map(item_mod).collect(),
        ..CraftItem::new(0, 100)
    }
}

/// `item` with its modifier `id` fractured.
pub(super) fn fractured(mut item: CraftItem, id: &str) -> CraftItem {
    for item_mod in &mut item.mods {
        if let ItemMod::Known {
            affix, fractured, ..
        } = item_mod
            && *affix == id_of(id)
        {
            *fractured = true;
        }
    }
    item
}

/// `item` with an influence.
pub(super) fn influenced(mut item: CraftItem, influence: Influence) -> CraftItem {
    item.add_influence(influence);
    item
}

/// `item` with implicit modifiers.
pub(super) fn with_implicits(mut item: CraftItem, ids: &[&str]) -> CraftItem {
    item.implicits = ids.iter().map(|id| id_of(id)).collect();
    item
}

/// The currency with a client action.
pub(super) fn currency(action: &str) -> Method {
    Method::Currency(action.to_owned())
}
