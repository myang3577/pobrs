//! Crafting sources of an item: the affix pools of its base, and the sources that add modifiers
//! outside of them.

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, BaseItemDef, ItemAffixDef};

use super::ItemCraftState;

/// Returns the affix pools that roll on `base` (the `affixes` of upstream `ItemClass`).
fn base_pools(game: Game, base: &BaseItemDef) -> &'static [AffixSource] {
    match base.item_type.as_str() {
        "Jewel" => match base.sub_type.as_deref() {
            Some("Cluster") => &[AffixSource::ClusterJewel],
            Some("Abyss") => &[AffixSource::AbyssJewel],
            Some("Charm") => &[AffixSource::Charm],
            _ => &[AffixSource::Jewel],
        },
        "Tincture" => &[AffixSource::Tincture],
        "Graft" => &[AffixSource::Graft],
        "Flask" => match game {
            Game::Poe1 => &[AffixSource::Flask, AffixSource::Master],
            Game::Poe2 => &[AffixSource::Flask],
        },
        "Charm" => &[AffixSource::Charm],
        "Prospero's Coin" => &[AffixSource::ProsperosCoin],
        _ => match game {
            Game::Poe1 => &[AffixSource::Explicit, AffixSource::Master],
            Game::Poe2 => &[AffixSource::Explicit],
        },
    }
}

/// Returns the other sources of `base`, as upstream offers them. The weights and item types of
/// the modifiers can exclude more sources.
fn extra_sources(game: Game, base: &BaseItemDef) -> &'static [AffixSource] {
    use AffixSource::{
        Beastcraft, Corrupted, Delve, Desecrated, Eldritch, Emotion, Enchantment, Essence, Fossil,
        GlimpseOfChaos, Incursion, Necropolis, RuneInfluenced, Scourge, Veiled,
    };
    match (game, base.item_type.as_str()) {
        (Game::Poe1, "Tincture" | "Graft" | "Viscera") => &[],
        (Game::Poe1, "Flask") => &[Enchantment],
        (Game::Poe1, "Jewel") if base.sub_type.as_deref() == Some("Cluster") => &[Corrupted],
        (Game::Poe1, "Jewel") => &[Corrupted, Fossil],
        (Game::Poe1, "Helmet" | "Body Armour" | "Gloves" | "Boots") => &[
            Essence,
            Eldritch,
            Corrupted,
            GlimpseOfChaos,
            Scourge,
            Enchantment,
            Veiled,
            Fossil,
            Delve,
            Incursion,
            Beastcraft,
            Necropolis,
        ],
        (Game::Poe1, _) => &[
            Essence,
            Corrupted,
            Scourge,
            Enchantment,
            Veiled,
            Fossil,
            Delve,
            Incursion,
            Beastcraft,
        ],
        (Game::Poe2, _) => &[
            Essence,
            Desecrated,
            RuneInfluenced,
            Corrupted,
            GlimpseOfChaos,
            Emotion,
        ],
    }
}

/// Sources whose modifiers a unique item takes.
fn fits_unique(source: AffixSource) -> bool {
    use AffixSource::{Corrupted, Enchantment, GlimpseOfChaos, Scourge};
    matches!(source, Corrupted | GlimpseOfChaos | Scourge | Enchantment)
}

/// Returns the sources of an item of `base`, with the affix pools first.
pub(super) fn item_sources(
    game: Game,
    base: &BaseItemDef,
    craft: &ItemCraftState,
) -> Vec<AffixSource> {
    let unique = matches!(craft.rarity.as_str(), "UNIQUE" | "RELIC");
    let mut sources: Vec<_> = base_pools(game, base)
        .iter()
        .chain(extra_sources(game, base))
        .copied()
        .filter(|&source| !unique || fits_unique(source))
        .collect();
    if craft.synthesised {
        sources.push(AffixSource::Synthesis);
    }
    sources
}

/// Returns true for the affix pools, which an item rolls without a special craft.
pub(super) fn is_pool(source: AffixSource) -> bool {
    matches!(
        source,
        AffixSource::Explicit
            | AffixSource::Master
            | AffixSource::Jewel
            | AffixSource::AbyssJewel
            | AffixSource::ClusterJewel
            | AffixSource::Flask
            | AffixSource::Tincture
            | AffixSource::Graft
            | AffixSource::Charm
            | AffixSource::ProsperosCoin
    )
}

/// Returns true for the modifier tables that upstream crafts an item from (`ItemClass.affixes`).
/// Bench crafts are not in them: upstream keeps them as crafted lines.
pub(super) fn is_craft_table(game: Game, source: AffixSource) -> bool {
    match (game, source) {
        (_, AffixSource::Master) => false,
        (Game::Poe1, AffixSource::Fossil) | (Game::Poe2, AffixSource::RuneInfluenced) => true,
        _ => is_pool(source),
    }
}

/// Returns true when the item types of `affix` allow `base`.
pub(super) fn allows_base(game: Game, affix: &ItemAffixDef, base: &BaseItemDef) -> bool {
    let sub_type = base.sub_type.as_deref();
    // PoE 2 lists quarterstaves by their sub type.
    let item_type = match (game, base.item_type.as_str(), sub_type) {
        (Game::Poe2, "Staff", Some(sub_type)) => sub_type,
        (_, item_type, _) => item_type,
    };
    let rapier = base.tags.iter().any(|tag| tag == "rapier");
    affix.allowed_types.iter().any(|allowed| {
        allowed == item_type
            || *allowed == base.name
            || (rapier && allowed == "Thrusting One Handed Sword")
            || allowed
                .split_once(": ")
                .is_some_and(|(kind, sub)| kind == item_type && Some(sub) == sub_type)
    })
}
