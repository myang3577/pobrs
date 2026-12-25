//! Jewels socketed into the jewel sockets of equipped items.

use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build;

const SPIRIT_JEWEL: &str = "Rarity: RARE\nTest Jewel\nTime-Lost Ruby\n+7 to Spirit";

/// Spirit of a build with a jewel in each listed slot. `parent_sockets` is the `Sockets:` text of
/// the item in `Weapon 1` and in `Weapon 1 Swap`.
fn spirit_with_jewels(
    parent_sockets: &str,
    jewel_slots: &[&str],
    second_set: bool,
) -> Result<f64, String> {
    let parent = format!("Rarity: RARE\nTest Staff\nLongstaff\n{parent_sockets}");
    let jewels = jewel_slots.iter().fold(String::new(), |acc, name| {
        acc + &format!("<Slot name=\"{name}\" itemId=\"3\"/>")
    });
    let items = format!(
        "<Items><Item id=\"1\">{parent}</Item><Item id=\"2\">{parent}</Item>\
         <Item id=\"3\">{SPIRIT_JEWEL}</Item>\
         <ItemSet id=\"1\" useSecondWeaponSet=\"{second_set}\">\
         <Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Weapon 1 Swap\" itemId=\"2\"/>\
         {jewels}</ItemSet></Items>"
    );
    let out = eval_build(&json!([]), &json!([]), &items, "", "")?;
    num(&out, "Spirit")
}

#[test]
fn jewel_applies_only_up_to_the_socket_count_of_the_item() -> Result<(), String> {
    let slot = ["Weapon 1 Jewel Socket 2"];
    let without = spirit_with_jewels("Sockets: J", &slot, false)?;
    let with = spirit_with_jewels("Sockets: J J", &slot, false)?;
    assert_eq!(with - without, 7.0);
    Ok(())
}

#[test]
fn socket_lines_of_an_item_accumulate() -> Result<(), String> {
    let slot = ["Weapon 1 Jewel Socket 2"];
    let without = spirit_with_jewels("Sockets: J", &slot, false)?;
    let with = spirit_with_jewels("Sockets: J\nSockets: J", &slot, false)?;
    assert_eq!(with - without, 7.0);
    Ok(())
}

#[test]
fn jewel_of_the_inactive_weapon_set_does_not_apply() -> Result<(), String> {
    let first = ["Weapon 1 Jewel Socket 1"];
    let swap = ["Weapon 1 Swap Jewel Socket 1"];
    let base = spirit_with_jewels("Sockets: J", &[], false)?;
    assert_eq!(spirit_with_jewels("Sockets: J", &first, false)? - base, 7.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &swap, false)? - base, 0.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &first, true)? - base, 0.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &swap, true)? - base, 7.0);
    Ok(())
}

#[test]
fn a_socket_restriction_allows_only_the_named_jewel_bases() {
    let raw = |text: &str| pob_core::build_xml::RawItem {
        id: 1,
        text: text.to_owned(),
        ..Default::default()
    };
    let ring = raw(
        "Rarity: UNIQUE\nTest Ring\nGold Ring\nSockets: J\nYou can only Socket Ruby Jewels in this item",
    );
    let parser = crate::shipped_parser();
    assert!(pob_poe2::calc::jewel_socket_accepts(&ring, "Ruby", parser));
    assert!(!pob_poe2::calc::jewel_socket_accepts(
        &ring, "Sapphire", parser
    ));
    let plain = raw("Rarity: RARE\nTest Ring\nGold Ring\nSockets: J");
    assert!(pob_poe2::calc::jewel_socket_accepts(
        &plain, "Sapphire", parser
    ));
}

#[test]
fn jewel_socketed_in_item_increments_base_socketed_in_slot_multiplier() -> Result<(), String> {
    let bases = json!([
        {
            "implicit_mod_types": [],
            "name": "Test Sword",
            "item_type": "One Hand Sword",
            "tags": ["weapon", "one_hand_weapon", "sword"],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false,
            "weapon": {
                "phys_min": 100.0, "phys_max": 100.0,
                "fire_min": 0.0, "fire_max": 0.0,
                "cold_min": 0.0, "cold_max": 0.0,
                "lightning_min": 0.0, "lightning_max": 0.0,
                "chaos_min": 0.0, "chaos_max": 0.0,
                "crit_chance_base": 5.0, "attack_rate_base": 1.0, "range": 11.0
            }
        },
        {
            "implicit_mod_types": [],
            "name": "Ruby",
            "item_type": "Jewel",
            "tags": ["jewel"],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false
        }
    ]);
    let items = |with_jewel: bool| {
        let slot = if with_jewel {
            r#"<Slot name="Weapon 1 Jewel Socket 1" itemId="2"/>"#
        } else {
            ""
        };
        format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: UNIQUE\nTest Blade\nTest Sword\nSockets: J\nImplicits: 0\n\
             Gain 20% of Physical Damage as Extra Fire Damage per Ruby Socketed</Item>\
             <Item id=\"2\">Rarity: RARE\nJewel\nRuby\nImplicits: 0</Item>\
             <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/>{slot}</ItemSet></Items>"
        )
    };
    let skills = json!([crate::common::builders::mapped_skill(
        "TestPhysSpell",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": "min_phys", "value": 100.0 },
            { "key": "max_phys", "value": 100.0 }
        ]),
        &json!({})
    )]);
    let skill_xml = crate::common::gem_slot("TestPhysSpell", false);
    let zero_res = r#"<Input name="enemyFireResist" number="0"/>"#;
    let without = eval_build(&skills, &bases, &items(false), &skill_xml, zero_res)?;
    let with = eval_build(&skills, &bases, &items(true), &skill_xml, zero_res)?;
    let delta = num(&with, "AverageHit")? - num(&without, "AverageHit")?;
    assert!((delta - 20.0).abs() < 1e-6, "got delta {delta}");
    Ok(())
}

#[test]
fn main_hand_jewel_socket_keeps_off_hand_shield_equipped() -> Result<(), String> {
    use crate::common::real_data::eval_real;

    let items = |with_jewel: bool| {
        let jewel_slot = if with_jewel {
            r#"<Slot name="Weapon 1 Jewel Socket 1" itemId="3"/>"#
        } else {
            ""
        };
        format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: RARE\nTest Weapon\nWooden Club\nSockets: J</Item>\
             <Item id=\"2\">Rarity: RARE\nTest Shield\nSplintered Tower Shield\n50% increased Damage</Item>\
             <Item id=\"3\">Rarity: RARE\nTest Jewel\nRuby\n+10 to Strength</Item>\
             <ItemSet id=\"1\">\
               <Slot name=\"Weapon 1\" itemId=\"1\"/>\
               <Slot name=\"Weapon 2\" itemId=\"2\"/>\
               {jewel_slot}\
             </ItemSet></Items>"
        )
    };
    let without = eval_real("", &items(false), "", "")?;
    let with = eval_real("", &items(true), "", "")?;
    assert!(num(&without, "EffectiveBlockChance")? > 0.0);
    assert_eq!(
        num(&with, "EffectiveBlockChance")?,
        num(&without, "EffectiveBlockChance")?
    );
    assert_eq!(num(&with, "Str")? - num(&without, "Str")?, 10.0);
    Ok(())
}
