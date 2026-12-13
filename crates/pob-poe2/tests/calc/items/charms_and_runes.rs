//! Charm buffs, summon skill shield needs, and rune lines.

use crate::common::builders::{life_flask, num, weapon_base};
use crate::common::{eval_build, gem_slot, skill_def, standard_constants};
use pob_core::build_xml::BuildDocument;
use pob_core::build_xml::RawItem;
use pob_poe2::calc::{CalcOutput, calculate_build, compatible_runes, item_card, resolved_runes};
use pob_poe2::item::parse_item;
use serde_json::{Value, json};

const TREE: &str = r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;

fn silver_charm() -> Value {
    json!({
        "implicit_mod_types": [],
        "name": "Silver Charm", "item_type": "Charm", "tags": [], "req_level": 12,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "charm": { "life": 0.0, "mana": 0.0, "duration": 4.0, "charges_used": 20.0,
                   "charges_max": 20.0, "buff": [] }
    })
}

fn belt() -> Value {
    json!({ "implicit_mod_types": [], "name": "Plate Belt", "item_type": "Belt", "tags": [], "req_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false })
}

fn charm_items(charm_active: bool, charm_line: &str) -> String {
    let grant = if charm_line.is_empty() {
        String::new()
    } else {
        format!("\n{charm_line}")
    };
    format!(
        "<Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: NORMAL\nPlate Belt\nHas 2 Charm Slots</Item>\
         <Item id=\"2\">Rarity: UNIQUE\nThe Fall of the Axe\nSilver Charm{grant}</Item>\
         <Item id=\"3\">Rarity: NORMAL\nUltimate Life Flask</Item>\
         <ItemSet id=\"1\"><Slot name=\"Belt\" itemId=\"1\"/>\
         <Slot name=\"Charm 1\" itemId=\"2\" active=\"{charm_active}\"/>\
         <Slot name=\"Flask 1\" itemId=\"3\" active=\"true\"/></ItemSet></Items>"
    )
}

#[test]
fn charm_buffs_are_merged_before_onslaught() -> Result<(), String> {
    let bases = json!([belt(), silver_charm(), life_flask()]);
    let speed = |active, onslaught: bool| -> Result<f64, String> {
        let items = charm_items(active, if onslaught { "Onslaught" } else { "" });
        num(
            &eval_build(&json!([]), &bases, &items, "", "")?,
            "MovementSpeedMod",
        )
    };
    // Onslaught gives 10% increased movement speed. A charm that grants it has to be merged
    // before `apply_onslaught` reads the flag.
    assert!((speed(true, true)? - 1.1).abs() < 1e-9);
    assert!((speed(false, true)? - 1.0).abs() < 1e-9);
    assert!((speed(true, false)? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn item_rarity_is_read_before_charm_buffs() -> Result<(), String> {
    let bases = json!([belt(), silver_charm(), life_flask()]);
    let rarity = |active| -> Result<f64, String> {
        let items = charm_items(active, "30% increased Rarity of Items found");
        num(
            &eval_build(&json!([]), &bases, &items, "", "")?,
            "EffectiveLootRarityMod",
        )
    };
    // `CalcPerform.lua:1450` reads the increased item rarity before it merges the charm buffs.
    assert!((rarity(true)? - 1.0).abs() < 1e-9);
    assert!((rarity(false)? - 1.0).abs() < 1e-9);
    // The same line on the belt counts, so the parser reads the line.
    let belt_items = charm_items(false, "").replace(
        "Plate Belt\nHas 2",
        "Plate Belt\n30% increased Rarity of Items found\nHas 2",
    );
    let belt_rarity = num(
        &eval_build(&json!([]), &bases, &belt_items, "", "")?,
        "EffectiveLootRarityMod",
    )?;
    assert!((belt_rarity - 1.3).abs() < 1e-9);
    Ok(())
}

#[test]
fn summon_skill_still_needs_a_shield() -> Result<(), String> {
    let skill = skill_def(
        "SummonShield",
        Some(1.0),
        &["Attack", "Melee", "RequiresShield", "SummonsMinion"],
        &["attack", "melee"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("SummonShield", false),
        "",
    )?;
    assert_eq!(num(&out, "CombinedDPS")?, 0.0);
    Ok(())
}

/// An item base without weapon or armour stats.
pub(crate) fn plain_base(name: &str, item_type: &str, tags: &[&str]) -> Value {
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "tags": tags,
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false
    })
}

/// Armour stats of a base with 1 energy shield and no other defence.
pub(crate) fn energy_shield_armour() -> Value {
    json!({ "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 1, "energy_shield_max": 1, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 0 })
}

pub(crate) fn rune_data(bases: &Value, extra_runes: &[Value]) -> Value {
    let mut runes = vec![json!({
        "name": "Perfect Mind Rune",
        "slots": [{ "can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "slot": "wand", "kind": "Rune", "lines": ["+10% to Fire Resistance"],
                    "bonded": ["5% increased maximum Mana"] }]
    })];
    runes.extend_from_slice(extra_runes);
    pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "skills": [], "bases": bases,
        "runes": runes
    }))
}

fn eval_wand(item_text: &str) -> Result<CalcOutput, String> {
    eval_wand_with(item_text, &[])
}

/// Evaluates a build with one wand in `Weapon 1`. `extra_runes` join the rune table.
pub(crate) fn eval_wand_with(item_text: &str, extra_runes: &[Value]) -> Result<CalcOutput, String> {
    eval_character_runes(item_text, extra_runes, "", "")
}

/// [`eval_wand_with`] with `rune_slots` elements in the item set and custom modifiers.
pub(crate) fn eval_character_runes(
    item_text: &str,
    extra_runes: &[Value],
    rune_slots: &str,
    custom_mods: &str,
) -> Result<CalcOutput, String> {
    let bases = json!([{ "implicit_mod_types": [], "name": "Withered Wand", "item_type": "Wand", "tags": ["wand"],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false }]);
    let data = serde_json::from_value(rune_data(&bases, extra_runes)).map_err(|e| e.to_string())?;
    let tree = serde_json::from_str(TREE).map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">{item_text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/>{rune_slots}</ItemSet></Items>\
         <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
         <Input name=\"customMods\" string=\"{custom_mods}\"/></ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build(&doc, &tree, &data, &standard_constants()?).output)
}

fn wand_text(runes: &str, rune_lines: &str) -> String {
    format!(
        "Rarity: UNIQUE\nRune Wand\nWithered Wand\nSockets: S S S\n{runes}LevelReq: 1\n{}: 2\n{rune_lines}100% increased effect of Socketed Runes",
        concat!("Implicit", "s")
    )
}

#[test]
fn rune_metadata_resolves_empty_explicit_and_inferred_sockets() -> Result<(), String> {
    let wand = json!({ "implicit_mod_types": [], "name": "Withered Wand", "item_type": "Wand", "tags": ["wand"],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false });
    let data = serde_json::from_value(rune_data(&json!([wand]), &[])).map_err(|e| e.to_string())?;
    let sockets = |runes, lines| resolved_runes(&parse_item(&wand_text(runes, lines)), &data);
    let unsocketed = parse_item("Rarity: Normal\nWithered Wand\nRune: Perfect Mind Rune");
    assert_eq!(
        resolved_runes(&unsocketed, &data),
        Vec::<Option<String>>::new()
    );
    assert_eq!(sockets("", ""), [None, None, None]);
    let imported = "{enchant}{rune}+20% to Fire Resistance\n";
    let mind = Some("Perfect Mind Rune".to_owned());
    assert_eq!(sockets("", imported), [mind.clone(), None, None]);
    assert_eq!(
        sockets("Rune: None\nRune: Perfect Mind Rune\n", imported),
        [None, mind, None],
    );
    assert_eq!(sockets("Rune: None\n", imported), [None, None, None]);
    Ok(())
}

#[test]
fn rune_catalog_matches_broad_specific_and_overridden_slots() -> Result<(), String> {
    let armour = energy_shield_armour();
    let mut body = plain_base("Silk Robe", "Body Armour", &["armour"]);
    body["armour"] = armour.clone();
    let mut focus = plain_base("Antler Focus", "Focus", &["armour", "focus"]);
    focus["armour"] = armour;
    let sword = weapon_base("Broadsword", "One Handed Sword", 1.0, 5.0, 1.2, None);
    let shield = |name: &str, sub_type: &str| {
        let mut base = plain_base(name, "Shield", &["armour", "shield"]);
        base["sub_type"] = json!(sub_type);
        base["armour"] = body["armour"].clone();
        base
    };
    let wand = plain_base("Withered Wand", "Wand", &["wand"]);
    let slots = [
        "weapon",
        "armour",
        "body armour",
        "caster",
        "focus",
        "tower shield",
        "buckler",
        "targe",
        "crest shield",
        "shield",
    ];
    let runes = slots.map(|slot| {
        json!({
            "name": slot, "slots": [{ "can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "slot": slot, "kind": "Rune", "lines": [], "bonded": [] }]
        })
    });
    let bases = json!([
        sword,
        body,
        focus,
        shield("Splintered Tower Shield", "Armour"),
        shield("Leather Buckler", "Evasion"),
        shield("Hardwood Targe", "Armour/Evasion"),
        shield("Blazon Crest Shield", "Armour/Energy Shield"),
        wand,
    ]);
    let data = serde_json::from_value(rune_data(&bases, &runes)).map_err(|e| e.to_string())?;
    let compatible = |base| {
        let item = parse_item(&format!("Rarity: Normal\n{base}\nSockets: S"));
        compatible_runes(&item, &data)
            .into_iter()
            .map(|rune| rune.name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(compatible("Broadsword"), ["weapon"]);
    assert_eq!(compatible("Silk Robe"), ["armour", "body armour"]);
    assert_eq!(compatible("Antler Focus"), ["armour", "focus"]);
    assert_eq!(compatible("Withered Wand"), ["Perfect Mind Rune", "caster"]);
    assert_eq!(
        compatible(
            "Withered Wand\nThis item gains bonuses from Socketed Items as though it was a Focus"
        ),
        ["armour", "focus"],
    );
    assert_eq!(
        compatible("Splintered Tower Shield"),
        ["armour", "tower shield"]
    );
    assert_eq!(compatible("Leather Buckler"), ["armour", "buckler"]);
    assert_eq!(compatible("Hardwood Targe"), ["armour", "targe"]);
    assert_eq!(
        compatible("Blazon Crest Shield"),
        ["armour", "crest shield"]
    );
    assert_eq!(compatible("Unknown Base"), Vec::<&str>::new());
    // A known rune that does not fit the slot keeps its name.
    let misfit = parse_item("Rarity: Normal\nWithered Wand\nSockets: S\nRune: weapon");
    assert_eq!(resolved_runes(&misfit, &data), [Some("weapon".to_owned())]);
    Ok(())
}

pub(crate) fn fire(out: &CalcOutput) -> Result<f64, String> {
    num(out, "FireResistTotal")
}

#[test]
fn rune_lines_are_rebuilt_from_listed_runes() -> Result<(), String> {
    let empty = fire(&eval_wand(&wand_text("", ""))?)?;
    // The game already scaled "+60%" (3 x 10 x 2). Upstream rebuilds it from the runes: once.
    let runes = "Rune: Perfect Mind Rune\n".repeat(3);
    let listed = eval_wand(&wand_text(
        &runes,
        "{enchant}{rune}+60% to Fire Resistance\n",
    ))?;
    assert_eq!(fire(&listed)?, empty + 60.0);
    Ok(())
}

#[test]
fn scaled_rune_lines_are_not_scaled_twice() -> Result<(), String> {
    let empty = fire(&eval_wand(&wand_text("", ""))?)?;
    // No `Rune:` fields. 20 is one rune with the 100% effect already applied.
    let inferred = eval_wand(&wand_text("", "{enchant}{rune}+20% to Fire Resistance\n"))?;
    assert_eq!(fire(&inferred)?, empty + 20.0);
    Ok(())
}

#[test]
fn unknown_rune_lines_ignore_typed_effect() -> Result<(), String> {
    let empty = fire(&eval_wand(&wand_text("", ""))?)?;
    // No rune produces this line, so it has no augment type. Upstream then applies only the
    // general effect of socketed items, not the 100% effect of socketed runes.
    let unknown = eval_wand(&wand_text("", "{enchant}{rune}+7% to Fire Resistance\n"))?;
    assert_eq!(fire(&unknown)?, empty + 7.0);
    Ok(())
}

/// A wand rune with the one line `line`.
fn stone_rune(line: &str) -> Value {
    json!({
        "name": "Test Stone Rune",
        "slots": [{ "can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "slot": "wand", "kind": "Rune", "bonded": [], "lines": [line] }]
    })
}

/// Stun threshold and energy shield of a wand with a test stone rune that grants `percent` of
/// maximum energy shield as stun threshold, and `es` flat energy shield. `socketed` sockets the
/// rune and applies the 200% effect.
fn stone_threshold(percent: u32, es: u32, socketed: bool) -> Result<(f64, f64), String> {
    let line =
        format!("Gain additional Stun Threshold equal to {percent}% of maximum Energy Shield");
    let stone = stone_rune(&line);
    let (rune_lines, runes) = if socketed {
        (
            format!("{{enchant}}{{rune}}{line}\n"),
            "Rune: Test Stone Rune\n",
        )
    } else {
        (String::new(), "")
    };
    let item = wand_text(
        runes,
        &format!("{rune_lines}+{es} to maximum Energy Shield\n"),
    )
    .replace(
        "100% increased effect of Socketed Runes",
        "200% increased effect of Socketed Runes",
    );
    let out = eval_wand_with(&item, std::slice::from_ref(&stone))?;
    Ok((num(&out, "StunThreshold")?, num(&out, "EnergyShield")?))
}

#[test]
fn percent_of_stat_rune_lines_keep_their_percentage() -> Result<(), String> {
    let (without, _) = stone_threshold(10, 100, false)?;
    let (with, energy_shield) = stone_threshold(10, 100, true)?;
    // The 200% effect adds a second modifier of three times the value of one.
    assert!(energy_shield > 0.0);
    assert!(((with - without) / energy_shield - 0.3).abs() < 1e-9);
    Ok(())
}

/// The item card shows the percentage of a percent-of-stat rune line with the effect of socketed
/// runes, as the tooltip of upstream does (`displayValueScalar` in `itemLib.formatModLine`): 10%
/// with a 200% effect shows 30%.
#[test]
fn the_card_scales_the_percentage_of_a_percent_of_stat_rune_line() -> Result<(), String> {
    let line = "Gain additional Stun Threshold equal to 10% of maximum Energy Shield";
    let stone = stone_rune(line);
    let bases = json!([plain_base("Withered Wand", "Wand", &["wand"])]);
    let data = serde_json::from_value(rune_data(&bases, &[stone])).map_err(|e| e.to_string())?;
    let text = wand_text(
        "Rune: Test Stone Rune\n",
        &format!("{{enchant}}{{rune}}{line}\n"),
    )
    .replace("100% increased effect", "200% increased effect");
    let raw = RawItem {
        text,
        ..RawItem::default()
    };
    let card = item_card(&raw, &data, &standard_constants()?, 1);
    let shown: Vec<&str> = card.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(
        shown.contains(&"Gain additional Stun Threshold equal to 30% of maximum Energy Shield"),
        "{shown:?}"
    );
    Ok(())
}

#[test]
fn percent_of_stat_rune_modifiers_round_up_separately() -> Result<(), String> {
    let (without, _) = stone_threshold(12, 111, false)?;
    let (with, energy_shield) = stone_threshold(12, 111, true)?;
    // The base (12%) and scaled (24%) modifiers each round up: 14 + 27, not one 36% modifier.
    let expected = (energy_shield * 0.12).ceil() + (energy_shield * 0.24).ceil();
    assert_eq!(with - without, expected);
    assert_ne!(expected, (energy_shield * 0.36).ceil());
    Ok(())
}

#[test]
fn consumable_mana_regeneration_applies_to_rage_regeneration() -> Result<(), String> {
    let bases = json!([belt(), silver_charm(), life_flask()]);
    let config = r#"<Input name="customMods" string="Increases and Reductions to Mana Regeneration Rate also apply to Rage Regeneration Rate"/>"#;
    let rage_regen = |active| -> Result<f64, String> {
        let items = charm_items(active, "20% increased Mana Regeneration Rate");
        num(
            &eval_build(&json!([]), &bases, &items, "", config)?,
            "RageRegenInc",
        )
    };
    // `CalcPerform.lua:2026` copies the increases after the consumable buffs (`:1858`).
    assert_eq!(rage_regen(true)?, 20.0);
    assert_eq!(rage_regen(false)?, 0.0);
    Ok(())
}
