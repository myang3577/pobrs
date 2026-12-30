//! Bases that share a name (`ResolveBaseCandidate`).

use crate::{parse_item, shipped_parser};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::find_base;
use pob_poe2::item::parse_item_with_data;
use serde_json::{Value, json};

use super::augments::charms_and_runes::{plain_base, rune_data};

fn base(id: &str, name: &str, item_type: &str, changes: &[(&str, Value)]) -> Value {
    let mut base = plain_base(name, item_type, &[]);
    base["base_id"] = json!(id);
    for (key, value) in changes {
        base[*key] = value.clone();
    }
    base
}

fn hammer(id: &str, attack_rate: f64, crit_chance: f64) -> Value {
    let weapon = json!({
        "phys_min": 59, "phys_max": 99, "fire_min": 0, "fire_max": 0, "cold_min": 0,
        "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
        "crit_chance_base": crit_chance, "attack_rate_base": attack_rate, "range": 13,
        "reload_time_base": null
    });
    base(id, "Forgehammer", "One Handed Mace", &[("weapon", weapon)])
}

fn data() -> Result<GameDataBundle, String> {
    let scepter = |id: &str, skill: &str| {
        let implicit = json!(format!("Grants Skill: Level (1-20) {skill}"));
        base(id, "Shrine Sceptre", "Sceptre", &[("implicit", implicit)])
    };
    let mail = |id: &str, attributes: &[(&str, Value)]| {
        base(id, "Grasping Mail", "Body Armour", attributes)
    };
    let buckler = |id: &str, level: u32| {
        base(
            id,
            "Ornate Buckler",
            "Buckler",
            &[("req_level", json!(level))],
        )
    };
    let bases = json!([
        scepter("Sceptre/Fire", "Purity of Fire"),
        scepter("Sceptre/Ice", "Purity of Ice"),
        mail(
            "Mail/StrDex",
            &[("req_str", json!(61)), ("req_dex", json!(61))]
        ),
        mail(
            "Mail/DexInt",
            &[("req_dex", json!(61)), ("req_int", json!(61))]
        ),
        buckler("Buckler/52", 52),
        buckler("Buckler/65", 65),
        hammer("Hammer/Fast", 1.75, 5.0),
        hammer("Hammer/Crit", 1.45, 10.0),
    ]);
    serde_json::from_value(rune_data(&bases, &[])).map_err(|e| e.to_string())
}

fn assert_base(text: &str, id: &str) -> Result<(), String> {
    let data = data()?;
    let item = parse_item_with_data(text, &data, shipped_parser());
    let found = find_base(&data, &item).and_then(|base| base.base_id.as_deref());
    assert_eq!(found, Some(id), "{text}");
    Ok(())
}

#[test]
fn saved_base_id_wins() -> Result<(), String> {
    let text = "Rarity: RARE\nDoom Song\nShrine Sceptre\nBase Type Id: Sceptre/Ice\n\
                Implicits: 1\nGrants Skill: Level 12 Purity of Fire";
    assert_base(text, "Sceptre/Ice")
}

#[test]
fn saved_base_id_follows_the_selected_base_variant() -> Result<(), String> {
    let text = |selected: u32| {
        format!(
            "Rarity: UNIQUE\nDoom Song\nOrnate Buckler\nBase Variant: Regular Base\n\
             Base Variant: Runeforged\nBase Type Id: 1=Buckler/52\nBase Type Id: 2=Buckler/65\n\
             Selected Base Variant: {selected}"
        )
    };
    assert_base(&text(1), "Buckler/52")?;
    assert_base(&text(2), "Buckler/65")
}

#[test]
fn implicit_lines_select_the_base() -> Result<(), String> {
    let text = "Rarity: RARE\nDoom Song\nShrine Sceptre\nImplicits: 1\n\
                Grants Skill: Level 12 Purity of Ice";
    assert_base(text, "Sceptre/Ice")?;
    assert_base(
        "Rarity: RARE\nDoom Song\nShrine Sceptre\nImplicits: 0",
        "Sceptre/Fire",
    )
}

#[test]
fn requirements_select_the_base() -> Result<(), String> {
    let mail = |attributes: &str| {
        format!("Rarity: RARE\nDoom Coat\nGrasping Mail\nRequires: Level 65, {attributes}")
    };
    assert_base(&mail("61 Dex, 61 Int"), "Mail/DexInt")?;
    assert_base(&mail("61 Str, 61 Dex"), "Mail/StrDex")?;

    let buckler =
        |level: u32| format!("Rarity: RARE\nDoom Guard\nOrnate Buckler\nLevelReq: {level}");
    assert_base(&buckler(52), "Buckler/52")?;
    assert_base(&buckler(65), "Buckler/65")
}

#[test]
fn weapon_values_break_ties() -> Result<(), String> {
    let text = "Rarity: NORMAL\nForgehammer\nAttacks per Second: 1.45\nCritical Hit Chance: 10%";
    assert_base(text, "Hammer/Crit")
}

#[test]
fn magic_and_suffixed_names_find_a_shared_base() -> Result<(), String> {
    let magic = "Rarity: MAGIC\nSturdy Ornate Buckler of the Fox\nLevelReq: 65";
    assert_base(magic, "Buckler/65")?;
    let suffixed = "Rarity: RARE\nDoom Song\nShrine Sceptre (Purity of Cold)\nImplicits: 1\n\
                    Grants Skill: Level 12 Purity of Ice";
    assert_base(suffixed, "Sceptre/Ice")
}

#[test]
fn variant_selects_the_base() -> Result<(), String> {
    let text = |selected: u32| {
        format!(
            "Rarity: UNIQUE\nDoom Guard\nShrine Sceptre\n{{variant:1}}Forgehammer\n\
             {{variant:2}}Shrine Sceptre\nVariant: Old\nVariant: New\n\
             Selected Variant: {selected}\nAttacks per Second: 1.45"
        )
    };
    assert_base(&text(1), "Hammer/Crit")?;
    assert_base(&text(2), "Sceptre/Fire")?;
    let item = parse_item_with_data(&text(1), &data()?, shipped_parser());
    assert_eq!(item.explicit_lines, [], "a base is not a modifier");
    Ok(())
}

#[test]
fn renamed_pre_1_0_bases_resolve_without_joining_the_base_list() -> Result<(), String> {
    let bundle: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [
            base("Body/Adorned", "Adorned Coat", "Body Armour", &[("req_level", json!(30))]),
            base("Boots/Studded", "Studded Boots", "Boots", &[("req_level", json!(20))]),
        ],
        "renamed_bases": {
            "Armoured Vest": "Adorned Coat",
            "Steeltoe Boots": "Studded Boots",
        },
        "gems": [],
        "skills": [],
    })))
    .map_err(|e| e.to_string())?;
    assert!(bundle.bases.iter().all(|b| b.name != "Armoured Vest"));
    let rare = parse_item("Rarity: RARE\nDoom Shell\nArmoured Vest\nImplicits: 0");
    assert_eq!(
        find_base(&bundle, &rare).and_then(|b| b.base_id.as_deref()),
        Some("Body/Adorned")
    );
    let magic = parse_item("Rarity: MAGIC\nSturdy Steeltoe Boots of the Fox\nImplicits: 0");
    assert_eq!(
        find_base(&bundle, &magic).and_then(|b| b.base_id.as_deref()),
        Some("Boots/Studded")
    );
    Ok(())
}
