//! A small synthetic game.

use pob_core::Game;
use pob_data_gen::crafting::{CraftMod, CraftingData, ModLimits, RarityLimits};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use serde_json::from_value;

use crate::Crafting;
use crate::pool::AffixId;

/// One test modifier.
pub(crate) struct TestMod {
    pub(crate) id: &'static str,
    pub(crate) kind: AffixType,
    pub(crate) family: &'static str,
    pub(crate) level: u16,
    pub(crate) weights: &'static [(&'static str, u32)],
    pub(crate) tags: &'static [&'static str],
    pub(crate) adds: &'static [&'static str],
}

pub(crate) const fn affix(
    id: &'static str,
    kind: AffixType,
    family: &'static str,
    weights: &'static [(&'static str, u32)],
) -> TestMod {
    TestMod {
        id,
        kind,
        family,
        level: 1,
        weights,
        tags: &[],
        adds: &[],
    }
}

/// Prefixes: Life 1 (100), Life 2 (300, level 50), Mana (200), Fire (400, `fire`).
/// Suffixes: Cold (500, `cold`), Speed (500), and Caster (500, 0 after an attack modifier).
/// Speed adds `has_attack_mod`. Shaper adds `Echo` (1000).
pub(crate) const MODS: &[TestMod] = &[
    affix("Life1", AffixType::Prefix, "Life", &[("ring", 100)]),
    TestMod {
        level: 50,
        ..affix("Life2", AffixType::Prefix, "Life", &[("ring", 300)])
    },
    affix(
        "Mana",
        AffixType::Prefix,
        "Mana",
        &[("amulet", 0), ("default", 200)],
    ),
    TestMod {
        tags: &["fire"],
        ..affix("Fire", AffixType::Prefix, "Fire", &[("ring", 400)])
    },
    TestMod {
        tags: &["cold"],
        ..affix("Cold", AffixType::Suffix, "Cold", &[("ring", 500)])
    },
    TestMod {
        tags: &["attack"],
        adds: &["has_attack_mod"],
        ..affix("Speed", AffixType::Suffix, "Speed", &[("ring", 500)])
    },
    TestMod {
        tags: &["caster"],
        ..affix(
            "Caster",
            AffixType::Suffix,
            "Caster",
            &[("has_attack_mod", 0), ("ring", 500)],
        )
    },
    affix("Echo", AffixType::Suffix, "Echo", &[("ring_shaper", 1000)]),
];

/// The position of the modifier `id`.
pub(crate) fn id_of(id: &str) -> AffixId {
    let at = MODS.iter().position(|test_mod| test_mod.id == id);
    AffixId(at.and_then(|at| u32::try_from(at).ok()).unwrap_or(u32::MAX))
}

pub(crate) fn affix_def(test_mod: &TestMod) -> ItemAffixDef {
    ItemAffixDef {
        id: test_mod.id.to_owned(),
        affix_type: test_mod.kind,
        source: AffixSource::Explicit,
        affix_name: test_mod.id.to_owned(),
        lines: vec![test_mod.id.to_owned()],
        level: test_mod.level,
        group: test_mod.family.to_owned(),
        mod_tags: test_mod.tags.iter().map(|&tag| tag.to_owned()).collect(),
        stat_order: Vec::new(),
        weight_keys: test_mod
            .weights
            .iter()
            .map(|&(tag, _)| tag.to_owned())
            .collect(),
        weight_vals: test_mod.weights.iter().map(|&(_, weight)| weight).collect(),
        weight_multiplier_keys: Vec::new(),
        weight_multiplier_vals: Vec::new(),
        allowed_types: Vec::new(),
    }
}

/// Crafting rules without items.
pub(crate) fn rules(game: Game, mods: &[TestMod]) -> CraftingData {
    let limits = |min_mods, max_mods, side| ModLimits {
        min_mods,
        max_mods,
        max_prefixes: side,
        max_suffixes: side,
    };
    CraftingData {
        game,
        client_build: 1,
        rarities: RarityLimits {
            magic: limits(1, 2, 1),
            rare: limits(4, 6, 3),
        },
        mods: mods
            .iter()
            .map(|test_mod| {
                let facts = CraftMod {
                    families: vec![test_mod.family.to_owned()],
                    adds_tags: test_mod.adds.iter().map(|&tag| tag.to_owned()).collect(),
                };
                (test_mod.id.to_owned(), facts)
            })
            .collect(),
        bench: Vec::new(),
        bones: Vec::new(),
        currencies: Vec::new(),
        essences: Vec::new(),
        fossils: Vec::new(),
        harvest: Vec::new(),
        omens: Vec::new(),
        resonators: Vec::new(),
    }
}

/// A ring that Shaper influence gives the tag `ring_shaper`.
pub(crate) fn ring() -> Result<BaseItemDef, serde_json::Error> {
    let mut ring: BaseItemDef =
        from_value(pob_fixtures::item_base("Test Ring", "Ring", &["ring"]))?;
    ring.influence_tags
        .insert("shaper".to_owned(), "ring_shaper".to_owned());
    Ok(ring)
}

/// A ring (base 0) and a jewel (base 1) with [`MODS`].
pub(crate) fn crafting() -> Result<Crafting, Box<dyn std::error::Error>> {
    let jewel = from_value(pob_fixtures::item_base("Test Jewel", "Jewel", &["ring"]))?;
    let affixes: Vec<ItemAffixDef> = MODS.iter().map(affix_def).collect();
    Ok(Crafting::new(
        rules(Game::Poe1, MODS),
        &[ring()?, jewel],
        &from_value(pob_fixtures::item_types("poe1"))?,
        &affixes,
    )?)
}
