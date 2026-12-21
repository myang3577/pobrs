//! The modifiers of the crafting sources that upstream offers besides the item affix pools:
//! essences, corruption, Scourge, eldritch implicits, veiled, Delve, fossil, and Incursion
//! modifiers, and the `PoE` 2 equivalents.

use std::collections::BTreeMap;

use pob_core::Game;
use serde::Deserialize;

use super::affixes::{Pools, SourceMod, is_delve_affix, pool};

/// One modifier of a crafting source.
pub(super) struct CraftEntry {
    pub(super) source: &'static str,
    pub(super) id: String,
    /// The modifier id, when it differs from `id`.
    pub(super) key: Option<String>,
    pub(super) module: SourceMod,
}

/// An essence: its name and the modifier it gives to each item type.
#[derive(Deserialize)]
pub(super) struct Essence {
    name: String,
    mods: BTreeMap<String, String>,
}

/// A `PoE` 2 Liquid Emotion: its name, whether it is for Time-Lost jewels, and its modifier
/// ids by jewel color and affix type.
#[derive(Deserialize)]
pub(super) struct LiquidEmotion {
    name: String,
    #[serde(rename = "radiusJewel")]
    radius_jewel: bool,
    mods: BTreeMap<String, BTreeMap<String, String>>,
}

/// The `PoE` 1 modifiers that only drop in an area, by id, with the item types that have them
/// (`data-src/poe1/drop_only.toml`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DropOnly {
    delve: BTreeMap<String, Vec<String>>,
    incursion: BTreeMap<String, Vec<String>>,
}

/// The inputs of the crafting sources besides the modifier pools.
pub(super) struct CraftInputs {
    pub(super) essences: BTreeMap<String, Essence>,
    /// Only `PoE` 1 has them.
    pub(super) drop_only: Option<DropOnly>,
    /// Only `PoE` 2 has them.
    pub(super) emotions: BTreeMap<String, LiquidEmotion>,
}

/// Modifiers that only the Well of Souls reveals.
const DESECRATED_TAGS: [&str; 4] = ["ulaman_mod", "amanamu_mod", "kurgal_mod", "unveiled_mod"];

/// The jewel colors in upstream order.
const JEWEL_COLORS: [&str; 4] = ["Ruby", "Emerald", "Sapphire", "Diamond"];

/// The last part of a metadata path.
fn last_part(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A copy of `module` that only the item `types` allow.
fn restricted<'a>(module: &SourceMod, types: impl IntoIterator<Item = &'a String>) -> SourceMod {
    SourceMod {
        types: types.into_iter().map(|name| (name.clone(), true)).collect(),
        weight_key: Vec::new(),
        weight_val: Vec::new(),
        ..module.clone()
    }
}

fn without_weights(module: &SourceMod) -> SourceMod {
    SourceMod {
        weight_key: Vec::new(),
        weight_val: Vec::new(),
        ..module.clone()
    }
}

struct CraftList(Vec<CraftEntry>);

impl CraftList {
    fn push(&mut self, source: &'static str, id: &str, module: SourceMod) {
        self.0.push(CraftEntry {
            source,
            id: id.to_owned(),
            key: None,
            module,
        });
    }

    /// Adds the modifiers of `mods` that `change` returns, in id order.
    fn add_all(
        &mut self,
        source: &'static str,
        mods: &BTreeMap<String, SourceMod>,
        change: impl Fn(&str, &SourceMod) -> Option<SourceMod>,
    ) {
        for (id, module) in mods {
            if let Some(module) = change(id, module) {
                self.push(source, id, module);
            }
        }
    }

    /// One entry for each essence and modifier, with the item types that get this modifier.
    /// Essence modifiers that grant a passive have no text and no modifier.
    fn add_essences<'a>(
        &mut self,
        essences: &BTreeMap<String, Essence>,
        find: impl Fn(&str) -> Option<&'a SourceMod>,
    ) {
        for (key, essence) in essences {
            let mut types_of = BTreeMap::<&String, Vec<&String>>::new();
            for (item_type, mod_id) in &essence.mods {
                types_of.entry(mod_id).or_default().push(item_type);
            }
            for (mod_id, types) in types_of {
                let Some(module) = find(mod_id) else {
                    continue;
                };
                let mut module = restricted(module, types);
                module.affix.clone_from(&essence.name);
                module.kind = Some(module.kind.unwrap_or_else(|| "Suffix".to_owned()));
                self.push("essence", &format!("{}:{mod_id}", last_part(key)), module);
            }
        }
    }

    /// The corruption modifiers of the unique helmet Glimpse of Chaos, which upstream offers for
    /// all helmets.
    fn add_glimpse_of_chaos(
        &mut self,
        mods: &BTreeMap<String, SourceMod>,
        is_special: impl Fn(&str, &SourceMod) -> bool,
    ) {
        let helmet = ["Helmet".to_owned()];
        self.add_all("glimpse_of_chaos", mods, |id, module| {
            is_special(id, module).then(|| SourceMod {
                kind: Some("Corrupted".to_owned()),
                ..restricted(module, &helmet)
            })
        });
    }

    fn add_drop_only(
        &mut self,
        source: &'static str,
        categories: &BTreeMap<String, Vec<String>>,
        mods: &BTreeMap<String, SourceMod>,
    ) -> Result<(), String> {
        for (id, types) in categories {
            let module = mods
                .get(id)
                .ok_or_else(|| format!("drop-only modifier {id} is not an extracted modifier"))?;
            self.push(source, id, restricted(module, types));
        }
        Ok(())
    }

    /// The emotions that give one jewel modifier, as one entry for each emotion and modifier.
    fn add_emotions(
        &mut self,
        emotions: &BTreeMap<String, LiquidEmotion>,
        jewel_mods: &BTreeMap<String, SourceMod>,
    ) {
        for (key, emotion) in emotions {
            for color in JEWEL_COLORS {
                let base = if emotion.radius_jewel {
                    format!("Time-Lost {color}")
                } else {
                    color.to_owned()
                };
                for mod_id in emotion
                    .mods
                    .get(color)
                    .into_iter()
                    .flat_map(BTreeMap::values)
                {
                    let Some(module) = jewel_mods.get(mod_id) else {
                        continue;
                    };
                    let mut module = restricted(module, [&base]);
                    module.affix.clone_from(&emotion.name);
                    self.0.push(CraftEntry {
                        source: "emotion",
                        id: format!("{}:{color}:{mod_id}", last_part(key)),
                        key: Some(mod_id.clone()),
                        module,
                    });
                }
            }
        }
    }
}

fn poe1_sources(pools: &Pools, inputs: &CraftInputs) -> Result<Vec<CraftEntry>, String> {
    let drop_only = inputs
        .drop_only
        .as_ref()
        .ok_or("PoE 1 crafting sources need the drop-only modifiers")?;
    let mut list = CraftList(Vec::new());
    let explicit = pool(pools, "ModExplicit")?;
    let same = |_: &str, module: &SourceMod| Some(module.clone());
    list.add_all("corrupted", pool(pools, "ModCorrupted")?, same);
    list.add_glimpse_of_chaos(pool(pools, "ModItemExclusive")?, |id, _| {
        id.starts_with("UniqueSpecialCorruption")
    });
    list.add_all("scourge", pool(pools, "ModScourge")?, same);
    list.add_all("eldritch", pool(pools, "ModEldritch")?, |_, module| {
        // The variants for a Unique Enemy or a Pinnacle Boss belong to the group of the modifier.
        let group = module
            .group
            .replace("PinnaclePresence", "")
            .replace("UniquePresence", "");
        Some(SourceMod {
            group,
            ..module.clone()
        })
    });
    list.add_essences(&inputs.essences, |id| explicit.get(id));
    list.add_all("veiled", pool(pools, "ModVeiled")?, same);
    list.add_all("beastcraft", pool(pools, "BeastCraft")?, |_, module| {
        Some(without_weights(module))
    });
    let delve = pool(pools, "ModDelve")?;
    list.add_drop_only("delve", &drop_only.delve, delve)?;
    list.add_all("fossil", delve, |_, module| {
        is_delve_affix(&module.affix).then(|| module.clone())
    });
    list.add_drop_only("incursion", &drop_only.incursion, explicit)?;
    list.add_all("necropolis", pool(pools, "ModNecropolis")?, |_, module| {
        let weight_key = module
            .weight_key
            .iter()
            .map(|key| key.replace("necropolis_", ""))
            .collect();
        Some(SourceMod {
            weight_key,
            ..module.clone()
        })
    });
    list.add_all("synthesis", pool(pools, "ModSynthesis")?, |_, module| {
        Some(without_weights(module))
    });
    Ok(list.0)
}

fn poe2_sources(pools: &Pools, inputs: &CraftInputs) -> Result<Vec<CraftEntry>, String> {
    let mut list = CraftList(Vec::new());
    let item = pool(pools, "ModItem")?;
    let exclusive = pool(pools, "ModItemExclusive")?;
    let corrupted = pool(pools, "ModCorrupted")?;
    list.add_all("corrupted", corrupted, |_, module| {
        (module.kind.as_deref() == Some("Corrupted")).then(|| module.clone())
    });
    list.add_glimpse_of_chaos(corrupted, |_, module| {
        module.kind.as_deref() == Some("SpecialCorrupted")
    });
    list.add_essences(&inputs.essences, |id| {
        item.get(id).or_else(|| exclusive.get(id))
    });
    list.add_all("desecrated", pool(pools, "ModVeiled")?, |_, module| {
        let desecrated = module
            .mod_tags
            .iter()
            .any(|tag| DESECRATED_TAGS.contains(&tag.as_str()));
        (desecrated && module.kind.is_some()).then(|| module.clone())
    });
    list.add_all(
        "bloodmarked",
        pool(pools, "ModBloodmarked")?,
        |_, module| Some(module.clone()),
    );
    list.add_emotions(&inputs.emotions, pool(pools, "ModJewel")?);
    Ok(list.0)
}

/// The crafting source modifiers of `game`, in upstream order.
pub(super) fn craft_sources(
    game: Game,
    pools: &Pools,
    inputs: &CraftInputs,
) -> Result<Vec<CraftEntry>, String> {
    match game {
        Game::Poe1 => poe1_sources(pools, inputs),
        Game::Poe2 => poe2_sources(pools, inputs),
    }
}
