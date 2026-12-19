//! Test fixtures for Enchant Item, Corrupt Item / Corrupted Item, and Add Implicit edits.

mod corrupt;
mod enchant;
mod implicit;

use pob_core::Game;
use serde_json::{Value, json};

use crate::BuildState;
use crate::build_state::items::craft::tests::TestResult;

fn base_def(name: &str, item_type: &str, tags: &[&str]) -> Value {
    json!({
        "granted_skills_have_no_reservation": false,
        "hidden": false,
        "implicit_mod_types": [],
        "item_type": item_type,
        "name": name,
        "req_dex": 0,
        "req_int": 0,
        "req_level": 1,
        "req_str": 0,
        "sub_type": null,
        "tags": tags
    })
}

fn unique_def(name: &str, base_name: &str, item_type: &str, source: Option<&str>) -> Value {
    json!({
        "name": name, "base_name": base_name, "item_type": item_type,
        "raw": format!("Rarity: UNIQUE\n{name}\n{base_name}\nImplicits: 0"),
        "league": null, "source": source, "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0
    })
}

fn affix_def(
    id: &str,
    kind: (&str, &str),
    line: &str,
    level: u16,
    group_and_tag: (&str, &str),
    stat_order: &[f64],
    weight_key: &str,
) -> Value {
    json!({
        "id": id, "affix_type": kind.0, "source": kind.1,
        "affix_name": "", "lines": [line], "level": level,
        "group": group_and_tag.0, "mod_tags": [group_and_tag.1], "stat_order": stat_order,
        "weight_keys": [weight_key, "default"], "weight_vals": [100, 0]
    })
}

fn poe1_affixes() -> Vec<Value> {
    vec![
        affix_def(
            "CorruptLife",
            ("corrupted", "corrupted"),
            "+(20-30) to maximum Life",
            1,
            ("IncreasedLife", "life"),
            &[],
            "helmet",
        ),
        affix_def(
            "CorruptLifeT2",
            ("corrupted", "corrupted"),
            "+(31-40) to maximum Life",
            50,
            ("IncreasedLife", "life"),
            &[],
            "helmet",
        ),
        affix_def(
            "CorruptRes",
            ("corrupted", "corrupted"),
            "+10% to all Elemental Resistances",
            1,
            ("AllResistances", "resistance"),
            &[],
            "helmet",
        ),
        json!({
            "id": "GlimpseMod", "affix_type": "corrupted", "source": "glimpse_of_chaos",
            "affix_name": "", "lines": ["+1 to Level of Socketed Gems"], "level": 1,
            "group": "SocketedGemLevel", "mod_tags": ["gem"],
            "allowed_types": ["Helmet"], "weight_keys": [], "weight_vals": []
        }),
        affix_def(
            "ScourgeUp1",
            ("scourge_upside", "scourge"),
            "+15 to Strength",
            1,
            ("ScourgeStr", "attribute"),
            &[],
            "helmet",
        ),
        affix_def(
            "ScourgeDown1",
            ("scourge_downside", "scourge"),
            "-15% to Fire Resistance",
            1,
            ("ScourgeNegFire", "fire"),
            &[],
            "helmet",
        ),
        affix_def(
            "ExarchFire1",
            ("exarch", "eldritch"),
            "+(10-12)% to Fire Resistance",
            75,
            ("FireRes", "fire"),
            &[400.0],
            "helmet",
        ),
        affix_def(
            "ExarchFire2",
            ("exarch", "eldritch"),
            "+(13-15)% to Fire Resistance",
            75,
            ("FireRes", "fire"),
            &[400.0],
            "helmet",
        ),
        affix_def(
            "ExarchFireUnique1",
            ("exarch", "eldritch"),
            "While a Unique Enemy is in your Presence, +(20-22)% to Fire Resistance",
            75,
            ("FireResUniquePresence", "fire"),
            &[400.0],
            "helmet",
        ),
        affix_def(
            "EaterMana1",
            ("eater", "eldritch"),
            "+(10-12) to maximum Mana",
            75,
            ("MaxMana", "mana"),
            &[200.0],
            "helmet",
        ),
    ]
}

fn poe1_enchantments() -> Value {
    json!({
        "sources": [
            {"id": "ENKINDLING", "label": "Enkindling Orb"},
            {"id": "HARVEST", "label": "Harvest"},
            {"id": "ENDGAME", "label": "Eternal Labyrinth"},
            {"id": "MERCILESS", "label": "Merciless Labyrinth"}
        ],
        "helmet": {
            "Arc": { "ENDGAME": ["15% increased Arc Damage"] },
            "Fireball": {
                "MERCILESS": ["25% increased Fireball Damage"],
                "ENDGAME": ["40% increased Fireball Damage"]
            }
        },
        "by_type": {
            "Boots": {
                "ENDGAME": [
                    "16% increased Attack and Cast Speed if you've Killed Recently",
                    "+8% chance to Suppress Spell Damage if you've/taken Spell Damage Recently"
                ]
            },
            "Bow": {
                "HARVEST": ["Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality"]
            },
            "Flask": {
                "ENKINDLING": ["(60-70)% increased effect/Gains no Charges during Effect"]
            }
        }
    })
}

pub(super) fn poe1_data() -> Value {
    pob_fixtures::complete_game_data(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "bases": [
            base_def("Hubris Circlet", "Helmet", &["helmet", "armour", "default"]),
            base_def("Sorcerer Boots", "Boots", &["boots", "armour", "default"]),
            base_def("Short Bow", "Bow", &["bow", "weapon", "default"]),
            base_def("Vaal Regalia", "Body Armour", &["body_armour", "armour", "default"]),
            {
                "name": "Quicksilver Flask", "item_type": "Flask", "sub_type": "Utility",
                "tags": ["flask", "utility_flask", "default"], "implicit_mod_types": [],
                "req_level": 4, "req_str": 0, "req_dex": 0, "req_int": 0,
                "hidden": false, "granted_skills_have_no_reservation": false,
                "flask": {"life": 0, "mana": 0, "duration": 6, "charges_used": 30, "charges_max": 60, "buff": []}
            }
        ],
        "gems": [{
            "id": "Metadata/Items/Gems/SkillGemFireball", "name": "Fireball",
            "granted_effect_id": "Fireball", "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": [], "tags": ["spell", "fire"],
            "req_str": 0, "req_dex": 0, "req_int": 100, "natural_max_level": 20, "is_support": false
        }],
        "skills": [{
            "id": "Fireball", "name": "Fireball", "is_support": false, "color": "blue",
            "cast_time": 0.75, "skill_types": ["Spell"], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [],
            "quality_stats": [], "alt_quality_stats": [],
            "stat_sets": [{"base_flags": [], "stat_keys": [], "constant_stats": [], "levels": [], "stat_map": {}}]
        }],
        "uniques": [
            unique_def("Crown of Eyes", "Hubris Circlet", "Helmet", None),
            unique_def("Starkonja's Head", "Hubris Circlet", "Helmet", None),
            unique_def("Boss Helmet", "Hubris Circlet", "Helmet", Some("Drops from unique{Shaper}")),
            unique_def("Darkray Vectors", "Sorcerer Boots", "Boots", None)
        ],
        "enchantments": poe1_enchantments(),
        "vestigial_mods": [
            {"id": "DivergentHelmetOther", "unique_title": "Starkonja's Head", "group": "GroupA", "lines": ["+50 to Dexterity"], "mod_tags": ["attribute"]},
            {"id": "DivergentHelmetSelf", "unique_title": "Crown of Eyes", "group": "GroupB", "lines": ["+10 to Intelligence"], "mod_tags": ["attribute"]},
            {"id": "DivergentBoots", "unique_title": "Darkray Vectors", "group": "GroupC", "lines": ["+1 to Maximum Frenzy Charges"], "mod_tags": ["frenzy_charge"]}
        ],
        "item_affixes": poe1_affixes()
    }))
}

pub(super) fn poe2_data() -> Value {
    pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [
            base_def("Gold Amulet", "Amulet", &["amulet", "default"]),
            base_def("Visage", "Helmet", &["helmet", "default"])
        ],
        "item_affixes": [
            affix_def("Poe2CorruptA", ("corrupted", "corrupted"), "+10 to Spirit", 1, ("Spirit", "spirit"), &[200.0], "amulet"),
            affix_def("Poe2CorruptB", ("corrupted", "corrupted"), "+20 to maximum Life", 1, ("Life", "life"), &[100.0], "amulet"),
            {
                "id": "Poe2Glimpse1", "affix_type": "corrupted", "source": "glimpse_of_chaos",
                "affix_name": "", "lines": ["+5% to Maximum Fire Resistance"], "level": 1,
                "group": "MaxFire", "mod_tags": ["fire"], "stat_order": [50],
                "allowed_types": ["Helmet"], "weight_keys": [], "weight_vals": []
            }
        ]
    }))
}

pub(super) fn load_game_data(state: &mut BuildState, game: Game, data: Value) -> TestResult {
    let mut game_data = state.game_data(game).cloned().ok_or("missing game data")?;
    game_data.data = serde_json::from_value(data)?;
    state.load_game_data(game_data);
    Ok(())
}
