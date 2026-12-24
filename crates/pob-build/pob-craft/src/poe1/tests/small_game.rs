//! The modifiers and the client rules of the small game.

use std::sync::LazyLock;

use serde_json::{Value, json};

/// Id, table, kind, group, level, weights, and tags of each modifier. The family is the group
/// without the suffix `Maven`.
const MODS: &str = "\
Life explicit prefix Life 1 gloves=100 life
Mana explicit prefix Mana 1 gloves=100 mana
Phys explicit prefix Phys 1 gloves=200 physical,attack
Fire1 explicit suffix FireResistance 1 gloves=100 fire
Fire2 explicit suffix FireResistance 40 gloves=100 fire
Cold1 explicit suffix ColdResistance 1 gloves=100 cold
Cold2 explicit suffix ColdResistance 50 gloves=100 cold
Cold3 explicit suffix ColdResistance 60 gloves_hunter=100 cold
Speed explicit suffix Speed 1 gloves=150 attack
Cast explicit suffix Cast 1 gloves=50 caster
Echo1 explicit prefix Echo 68 gloves_shaper=100 -
Echo2 explicit prefix Echo 80 gloves_shaper=300 -
EchoMaven explicit prefix EchoMaven 85 gloves_shaper=0 -
Chain1 explicit suffix Chain 68 gloves_shaper=100 -
Chain2 explicit suffix Chain 80 gloves_shaper=100 -
Curse1 explicit suffix Curse 68 gloves_elder=100 -
JewelA abyss_jewel prefix JewelA 1 abyss_jewel=100 -
JewelB abyss_jewel prefix JewelB 1 abyss_jewel=100 -
JewelC abyss_jewel prefix JewelC 1 abyss_jewel=100 -
JewelD abyss_jewel suffix JewelD 1 abyss_jewel=100 -
JewelE abyss_jewel suffix JewelE 1 abyss_jewel=100 -
JewelF abyss_jewel suffix JewelF 1 abyss_jewel=100 -
Charges flask prefix Charges 1 flask=100 -
Armour flask suffix Armour 1 flask=100 -
master_1 master prefix CraftedLife 1 - life
master_2 master suffix CraftedStun 1 - -
master_3 master suffix ItemGenerationCannotChangePrefixes 1 - -
master_4 master suffix ItemGenerationCannotChangePrefixesCount 1 - -
master_5 master prefix ItemGenerationCannotChangeSuffixes 1 - -
master_6 master suffix ItemGenerationCanHaveMultipleCraftedMods 1 - -
master_7 master suffix ItemGenerationCannotRollAttackAffixes 1 - -
Rage:EssenceRage essence suffix EssenceRage 1 - -
DelveGem fossil suffix DelveGem 1 gloves=400 gem
DelveSocket fossil suffix DelveSocket 1 gloves=100 -
Veil1 veiled prefix Veil1 1 gloves=100 -
Veil2 veiled prefix Veil2 1 gloves=300 -
Veil3 veiled suffix Veil3 1 gloves=100 -
ExarchA6 eldritch exarch ExarchA 1 no_tier_6_eldritch_implicit=0,gloves=100 -
ExarchB6 eldritch exarch ExarchB 1 no_tier_6_eldritch_implicit=0,gloves=300 -
ExarchA5 eldritch exarch ExarchA 1 no_tier_5_eldritch_implicit=0,gloves=100 -
EaterA6 eldritch eater EaterA 1 no_tier_6_eldritch_implicit=0,gloves=100 -
EaterA5 eldritch eater EaterA 1 no_tier_5_eldritch_implicit=0,gloves=100 -
VaalA corrupted corrupted VaalA 1 gloves=100 -
VaalB corrupted corrupted VaalB 1 gloves=300 -
";

/// One line of [`MODS`].
struct Row {
    id: &'static str,
    source: &'static str,
    kind: &'static str,
    group: &'static str,
    level: u16,
    weights: Vec<(&'static str, u32)>,
    tags: Vec<&'static str>,
}

impl Row {
    fn parse(line: &'static str) -> Option<Self> {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [id, source, kind, group, level, weights, tags] = fields[..] else {
            return None;
        };
        let list = |field: &'static str| field.split(',').filter(|entry| *entry != "-");
        Some(Self {
            id,
            source,
            kind,
            group,
            level: level.parse().ok()?,
            weights: list(weights)
                .map(|entry| {
                    let (tag, weight) = entry.split_once('=')?;
                    Some((tag, weight.parse().ok()?))
                })
                .collect::<Option<_>>()?,
            tags: list(tags).collect(),
        })
    }

    /// `Mods.Id` of the modifier.
    fn client_id(&self) -> &'static str {
        match self.id {
            "master_4" => "CannotChangeOnePrefixes",
            id => id.rsplit(':').next().unwrap_or(id),
        }
    }

    fn affix(&self) -> Value {
        let (keys, values): (Vec<&str>, Vec<u32>) = self.weights.iter().copied().unzip();
        let elevated = self.id.ends_with("Maven");
        json!({
            "id": self.id,
            "source": self.source,
            "affix_type": self.kind,
            "affix_name": if elevated { "Elevated" } else { self.id },
            "group": self.group,
            "level": self.level,
            "lines": [self.id],
            "mod_tags": self.tags,
            "stat_order": [],
            "weight_keys": keys,
            "weight_vals": values,
        })
    }
}

fn rows() -> impl Iterator<Item = Row> {
    MODS.lines().filter_map(Row::parse)
}

/// The position of the modifier `id`, and whether it is a prefix.
pub(super) fn position(id: &str) -> Option<(usize, bool)> {
    static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| rows().collect());
    ROWS.iter()
        .position(|row| row.id == id)
        .map(|at| (at, ROWS[at].kind == "prefix"))
}

/// The modifiers as the game data bundle holds them.
pub(super) fn affixes() -> Value {
    let affixes: Vec<Value> = rows().map(|row| row.affix()).collect();
    assert_eq!(affixes.len(), MODS.lines().count());
    affixes.into()
}

/// The actions of the currencies. The action is also the base id.
const ACTIONS: &[&str] = &[
    "transmute_to_magic",
    "reroll_magic",
    "add_mod_to_magic",
    "upgrade_magic_to_rare",
    "transmute_to_rare",
    "transmute_to_rare_with_sockets",
    "reroll",
    "add_mod_to_rare",
    "remove_random_mod",
    "convert_to_normal",
    "fracture_random_mod",
    "add_influence_mod_to_rare",
    "transfer_item_influence",
    "upgrade_influence_mod",
    "add_cleansing_fire_implicit_1",
    "add_cleansing_fire_implicit_2",
    "add_great_tangle_implicit_1",
    "add_great_tangle_implicit_2",
    "reroll_rare_eldritch",
    "add_mod_to_rare_eldritch",
    "remove_random_mod_eldritch",
    "reroll_rare_veiled",
    "replace_rare_mod_veiled",
    "corrupt_item",
    "add_mod_and_corrupt_rare_abyss_jewel",
];

/// The client rules.
pub(super) fn client_rules() -> Value {
    let mods: serde_json::Map<String, Value> = rows()
        .map(|row| {
            let family = row.group.trim_end_matches("Maven");
            (row.client_id().to_owned(), json!({ "families": [family] }))
        })
        .collect();
    let currencies: Vec<Value> = ACTIONS
        .iter()
        .map(|action| {
            let description = "Adds Shaper influence and a new Shaper modifier to a rare item";
            json!({ "base_id": action, "name": action, "action": action,
                "description": description })
        })
        .collect();
    let bench: Vec<Value> = rows()
        .filter(|row| row.source == "master")
        .map(|row| {
            json!({ "affix_id": row.id, "mod_id": row.client_id(), "item_classes": ["Gloves"],
                "cost": [["Chaos", 2]] })
        })
        .collect();
    json!({
        "game": "poe1",
        "client_build": 1,
        "rarities": {
            "magic": { "min_mods": 1, "max_mods": 2, "max_prefixes": 1, "max_suffixes": 1 },
            "rare": { "min_mods": 4, "max_mods": 6, "max_prefixes": 3, "max_suffixes": 3 },
        },
        "mods": mods,
        "currencies": currencies,
        "bench": bench,
        "essences": essences(),
        "fossils": fossils(),
        "resonators": [
            { "base_id": "One", "name": "One", "sockets": 1, "reforges_rare": true },
            { "base_id": "Two", "name": "Two", "sockets": 2, "reforges_rare": true },
        ],
        "harvest": harvest(),
    })
}

fn essences() -> Value {
    let essence = |id: &str, usage: &str, level: Option<u16>, mod_id: &str| {
        let mut essence = json!({ "base_id": id, "name": id, "usage": usage,
            "outcomes": [{ "item_classes": ["Gloves"], "mods": [[mod_id, 1]] }] });
        if let Some(level) = level {
            essence["max_mod_level"] = json!(level);
        }
        essence
    };
    json!([
        essence("Whispering", "upgrade_normal", Some(35), "Fire1"),
        essence("Deafening", "upgrade_normal_or_reforge_rare", None, "Fire2"),
        essence(
            "X/CurrencyEssenceHorror1",
            "upgrade_normal_or_reforge_rare",
            None,
            "EssenceRage"
        ),
    ])
}

fn fossils() -> Value {
    let fossil = |id: &str, mut rest: Value| {
        rest["base_id"] = json!(id);
        rest["name"] = json!(id);
        rest["descriptions"] = json!([]);
        rest
    };
    json!([
        fossil(
            "Scorched",
            json!({ "tag_weights": [["fire", 1000], ["cold", 0]] })
        ),
        fossil(
            "Frigid",
            json!({ "tag_weights": [["cold", 1000], ["fire", 0]] })
        ),
        fossil("Jagged", json!({ "tag_weights": [["physical", 1000]] })),
        fossil(
            "Serrated",
            json!({ "tag_weights": [["attack", 1000], ["caster", 15]] })
        ),
        fossil(
            "Faceted",
            json!({ "added_mods": ["DelveGem"], "tag_weights": [["gem", 1000]] })
        ),
        fossil(
            "Hollow",
            json!({ "forced_mods": ["DelveSocket"], "allowed_tags": ["gloves"] })
        ),
        fossil("Glyphic", json!({ "corrupted_essence_chance": 30 })),
        fossil("Fractured", json!({ "effects": ["fractures"] })),
        fossil("Bloodstained", json!({ "effects": ["corrupts"] })),
        fossil("Sanctified", json!({ "effects": ["lucky_rolls"] })),
        fossil("Contract", json!({ "forbidden_tags": ["gloves"] })),
    ])
}

fn harvest() -> Value {
    let craft = |id: &str, action: Value| {
        let cost = json!([["Lifeforce", 50]]);
        json!({ "id": id, "description": id, "action": action, "cost": cost })
    };
    let convert = |from: &str, to: &str, group: &str| {
        let kind = "convert_tag";
        json!({ "kind": kind, "groups": [group], "from": from, "to": to })
    };
    json!([
        craft(
            "ReforgeFire",
            json!({ "kind": "reforge_with_tag", "tag": "fire" })
        ),
        craft(
            "MoreLikely",
            json!({ "kind": "reforge_tag_affinity", "added_percent": 900 })
        ),
        craft(
            "LessLikely",
            json!({ "kind": "reforge_tag_affinity", "added_percent": -90 })
        ),
        craft("Influence", json!({ "kind": "reforge_with_influence" })),
        craft("Reroll", json!({ "kind": "reroll_influences" })),
        craft(
            "AugmentFire",
            json!({ "kind": "replace_with_tag", "tag": "fire" })
        ),
        craft("FireToCold", convert("fire", "cold", "FireResistance")),
        craft("ColdToFire", convert("cold", "fire", "ColdResistance")),
    ])
}
