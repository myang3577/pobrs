//! The rollable and craftable item affixes (`item_affixes`): the item modifier pools, the
//! crafting bench, and the crafting sources of [`super::craft_sources`].

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::craft_sources::CraftEntry;
use crate::rule_tables::lua_number;

/// A modifier of an extracted pool or of the crafting bench, in the fields of an upstream
/// `Data/Mod*.lua` entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceMod {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) affix: String,
    pub(super) lines: Vec<String>,
    #[serde(default)]
    pub(super) stat_order: Vec<f64>,
    pub(super) level: i32,
    pub(super) group: String,
    #[serde(default)]
    pub(super) families: Vec<String>,
    #[serde(default)]
    pub(super) mod_tags: Vec<String>,
    #[serde(default)]
    pub(super) weight_key: Vec<String>,
    #[serde(default)]
    pub(super) weight_val: Vec<i32>,
    #[serde(default)]
    pub(super) weight_multiplier_key: Vec<String>,
    #[serde(default)]
    pub(super) weight_multiplier_val: Vec<i32>,
    /// The item types that allow the modifier, for sources without spawn weights.
    #[serde(default)]
    pub(super) types: BTreeMap<String, bool>,
    pub(super) node_type: Option<i32>,
}

/// Modifier pools by upstream file name, such as `ModExplicit`.
pub(super) type Pools = BTreeMap<String, BTreeMap<String, SourceMod>>;

/// Returns the pool `name`.
pub(super) fn pool<'a>(
    pools: &'a Pools,
    name: &str,
) -> Result<&'a BTreeMap<String, SourceMod>, String> {
    pools
        .get(name)
        .ok_or_else(|| format!("the extracted modifiers have no pool {name}"))
}

/// The keys of `data.runeInfluences` in `PoE` 2 `Modules/Data.lua`. Only an item with an
/// influence rune rolls their modifiers.
const RUNE_INFLUENCES: [&str; 6] = [
    "chronomancy",
    "marksman",
    "decay",
    "berserking",
    "destruction",
    "soul",
];

/// The sources that `PoE` 2 `Modules/Data.lua` prefixes with the node type of a Time-Lost jewel
/// radius modifier.
const RADIUS_SOURCES: [&str; 3] = ["jewel", "emotion", "desecrated"];

/// A pool of item modifiers: its source and upstream file name.
struct PoolSource {
    source: &'static str,
    file: &'static str,
}

const POE1_POOLS: [PoolSource; 8] = [
    PoolSource {
        source: "explicit",
        file: "ModExplicit",
    },
    PoolSource {
        source: "jewel",
        file: "ModJewel",
    },
    PoolSource {
        source: "abyss_jewel",
        file: "ModJewelAbyss",
    },
    PoolSource {
        source: "cluster_jewel",
        file: "ModJewelCluster",
    },
    PoolSource {
        source: "flask",
        file: "ModFlask",
    },
    PoolSource {
        source: "tincture",
        file: "ModTincture",
    },
    PoolSource {
        source: "graft",
        file: "ModGraft",
    },
    PoolSource {
        source: "charm",
        file: "ModJewelCharm",
    },
];

const POE2_POOLS: [PoolSource; 5] = [
    PoolSource {
        source: "explicit",
        file: "ModItem",
    },
    PoolSource {
        source: "jewel",
        file: "ModJewel",
    },
    PoolSource {
        source: "flask",
        file: "ModFlask",
    },
    PoolSource {
        source: "charm",
        file: "ModCharm",
    },
    PoolSource {
        source: "prosperos_coin",
        file: "ModAssassinCoin",
    },
];

/// The bundle name of an upstream modifier type. Other types are not item affixes.
fn affix_type(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "Prefix" => "prefix",
        "Suffix" => "suffix",
        "Corrupted" => "corrupted",
        "Implicit" => "implicit",
        "Exarch" => "exarch",
        "Eater" => "eater",
        "Synthesis" => "synthesis",
        "ScourgeUpside" => "scourge_upside",
        "ScourgeDownside" => "scourge_downside",
        _ => return None,
    })
}

/// Only a fossil gives the Delve modifiers (`ItemClass:CheckIfModIsDelve`).
pub(super) fn is_delve_affix(affix: &str) -> bool {
    affix == "Subterranean" || affix == "of the Underground"
}

fn is_rune_influenced(module: &SourceMod) -> bool {
    module
        .weight_key
        .iter()
        .zip(&module.weight_val)
        .any(|(key, &val)| RUNE_INFLUENCES.contains(&key.as_str()) && val > 0)
}

/// `PoE` 2 Time-Lost jewel radius modifiers store only the granted stat. `Modules/Data.lua`
/// prefixes them by node type at load time.
fn jewel_radius_prefix(
    game: Game,
    source: &str,
    key: Option<&str>,
    module: &SourceMod,
) -> Option<&'static str> {
    let key = key?;
    if game != Game::Poe2 || !RADIUS_SOURCES.contains(&source) {
        return None;
    }
    if !key.contains("JewelRadius") && !key.contains("AbyssModRadiusJewel") {
        return None;
    }
    match module.node_type {
        Some(1) => Some("Small Passive Skills in Radius also grant "),
        Some(2) => Some("Notable Passive Skills in Radius also grant "),
        _ => None,
    }
}

fn numbers(values: &[f64]) -> Result<Vec<Value>, String> {
    values.iter().map(|&value| lua_number(value)).collect()
}

/// The text of a modifier, with the radius prefix of `PoE` 2 Time-Lost jewel modifiers.
fn affix_lines(game: Game, source: &str, key: Option<&str>, module: &SourceMod) -> Vec<String> {
    let mut lines = module.lines.clone();
    if let (Some(prefix), Some(first)) = (
        jewel_radius_prefix(game, source, key, module),
        lines.first_mut(),
    ) {
        first.insert_str(0, prefix);
    }
    lines
}

/// Whether an item of the source rolls the modifier. A modifier without weights fits every item
/// of its source, and `PoE` 1 keeps the Elevated explicit modifiers.
fn is_rollable(game: Game, source: &str, module: &SourceMod, weight_keys: &[String]) -> bool {
    let keep_elevated = game == Game::Poe1
        && source == "explicit"
        && module.affix.contains("Elevated")
        && !weight_keys.is_empty();
    weight_keys.is_empty() || module.weight_val.iter().any(|&val| val > 0) || keep_elevated
}

/// The source of an affix in the bundle: jewel pools also hold the corruption implicits of
/// jewels, and `PoE` 2 marks the explicit modifiers of influence runes.
fn bundle_source(
    game: Game,
    source: &'static str,
    affix_type: &str,
    module: &SourceMod,
) -> &'static str {
    if affix_type == "corrupted" && source != "glimpse_of_chaos" {
        "corrupted"
    } else if game == Game::Poe2 && source == "explicit" && is_rune_influenced(module) {
        "rune_influenced"
    } else {
        source
    }
}

/// The fields of an affix that differ from the fields of its modifier.
struct AffixParts<'a> {
    id: &'a str,
    affix_type: &'static str,
    source: &'static str,
    lines: Vec<String>,
    weight_keys: Vec<String>,
    allowed_types: Vec<String>,
}

/// The affix as a bundle object. Empty optional lists stay out of it.
fn affix_object(parts: AffixParts<'_>, module: &SourceMod) -> Result<Value, String> {
    let mut affix = Map::new();
    let mut put = |name: &str, value: Value| {
        affix.insert(name.to_owned(), value);
    };
    put("id", parts.id.into());
    put("affix_type", parts.affix_type.into());
    put("source", parts.source.into());
    put("affix_name", module.affix.as_str().into());
    put("lines", parts.lines.into());
    put("level", module.level.into());
    put("group", module.group.as_str().into());
    put("mod_tags", module.mod_tags.clone().into());
    put("weight_keys", parts.weight_keys.into());
    put("weight_vals", module.weight_val.clone().into());
    let optional = [
        (
            "families",
            module
                .families
                .iter()
                .map(|family| family.as_str().into())
                .collect(),
        ),
        ("stat_order", numbers(&module.stat_order)?),
        (
            "weight_multiplier_keys",
            module
                .weight_multiplier_key
                .iter()
                .map(|key| key.as_str().into())
                .collect(),
        ),
        (
            "weight_multiplier_vals",
            module
                .weight_multiplier_val
                .iter()
                .map(|&val| val.into())
                .collect(),
        ),
        (
            "allowed_types",
            parts.allowed_types.into_iter().map(Value::from).collect(),
        ),
    ];
    for (name, values) in optional {
        if !values.is_empty() {
            put(name, Value::Array(values));
        }
    }
    Ok(Value::Object(affix))
}

/// Encodes one modifier as an item affix. Returns `None` for a modifier that is not an item
/// affix: a type without an affix slot, no text, or no item that rolls it.
fn encode_affix(
    game: Game,
    source: &'static str,
    key: Option<&str>,
    id: &str,
    module: &SourceMod,
) -> Result<Option<Value>, String> {
    let Some(affix_type) = module.kind.as_deref().and_then(affix_type) else {
        return Ok(None);
    };
    let delve = matches!(source, "jewel" | "abyss_jewel") && is_delve_affix(&module.affix);
    let source = if game == Game::Poe1 && delve {
        "fossil"
    } else {
        source
    };
    let lines = affix_lines(game, source, key, module);
    if lines.is_empty() {
        return Ok(None);
    }
    let allowed_types: Vec<String> = module
        .types
        .iter()
        .filter(|&(_, &allowed)| allowed)
        .map(|(name, _)| name.clone())
        .collect();
    let weight_keys = if affix_type == "corrupted" && source == "abyss_jewel" {
        // The other jewels and items have their own corruption implicits.
        vec!["abyss_jewel".to_owned()]
    } else {
        module.weight_key.clone()
    };
    if allowed_types.is_empty() && !is_rollable(game, source, module, &weight_keys) {
        return Ok(None);
    }
    let parts = AffixParts {
        id,
        affix_type,
        source: bundle_source(game, source, affix_type, module),
        lines,
        weight_keys,
        allowed_types,
    };
    affix_object(parts, module).map(Some)
}

/// The encoded affixes and their ids.
#[derive(Default)]
struct AffixList {
    affixes: Vec<Value>,
    ids: HashSet<String>,
}

impl AffixList {
    /// `id`, or `<source>:<id>` when an earlier affix has `id`.
    fn unique_id(&self, source: &str, id: &str) -> String {
        if self.ids.contains(id) {
            format!("{source}:{id}")
        } else {
            id.to_owned()
        }
    }

    fn add(
        &mut self,
        game: Game,
        source: &'static str,
        key: Option<&str>,
        id: String,
        module: &SourceMod,
    ) -> Result<(), String> {
        if let Some(affix) = encode_affix(game, source, key, &id, module)? {
            self.ids.insert(id);
            self.affixes.push(affix);
        }
        Ok(())
    }
}

/// The item affixes in upstream order: the pools, with the `PoE` 1 crafting bench after the
/// explicit modifiers, then the crafting sources. An id that an earlier affix has gets the prefix
/// `<source>:`.
pub(super) fn item_affixes(
    game: Game,
    pools: &Pools,
    master_mods: &[SourceMod],
    craft_sources: &[CraftEntry],
) -> Result<Vec<Value>, String> {
    let mut list = AffixList::default();
    let pool_sources: &[PoolSource] = match game {
        Game::Poe1 => &POE1_POOLS,
        Game::Poe2 => &POE2_POOLS,
    };
    for spec in pool_sources {
        for (key, module) in pool(pools, spec.file)? {
            // The corruption implicits of cluster jewels are those of the other jewels.
            if spec.source == "cluster_jewel" && module.kind.as_deref() == Some("Corrupted") {
                continue;
            }
            let id = list.unique_id(spec.source, key);
            list.add(game, spec.source, Some(key), id, module)?;
        }
        if spec.source == "explicit" {
            for (number, module) in master_mods.iter().enumerate() {
                list.add(
                    game,
                    "master",
                    None,
                    format!("master_{}", number + 1),
                    module,
                )?;
            }
        }
    }
    for entry in craft_sources {
        let id = list.unique_id(entry.source, &entry.id);
        let key = entry.key.as_deref().unwrap_or(&entry.id);
        list.add(game, entry.source, Some(key), id, &entry.module)?;
    }
    Ok(list.affixes)
}
