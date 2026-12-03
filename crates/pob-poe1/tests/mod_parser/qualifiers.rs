//! Flags, conditions, multipliers, and per-stat scaling.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, PerStatTag};

use crate::support::{assert_mod, single, tags};
use pob_core::mod_db::ModType::Inc;

fn cond(var: &str) -> ModTag {
    ModTag::condition(var)
}

#[test]
fn weapon_and_mode_flags() {
    let bows = assert_mod("10% increased Damage with Bows", "Damage", Inc, 10.0);
    assert_eq!(bows.flags, ModFlags::BOW | ModFlags::HIT);
    let attacks = assert_mod("10% increased Damage with Attacks", "Damage", Inc, 10.0);
    assert_eq!(attacks.keyword_flags, KeywordFlags::ATTACK);
    let spells = assert_mod("10% increased Damage with Spells", "Damage", Inc, 10.0);
    assert_eq!(spells.keyword_flags, KeywordFlags::SPELL);
    let melee = assert_mod(
        "10% increased Damage with Melee Weapons",
        "Damage",
        Inc,
        10.0,
    );
    assert_eq!(melee.flags.bits(), 0x0400_0000);
    let swords = assert_mod("10% increased Attack Speed with Swords", "Speed", Inc, 10.0);
    assert_eq!(
        swords.flags,
        ModFlags::ATTACK | ModFlags::SWORD | ModFlags::HIT
    );
}

#[test]
fn weapon_prefix_lines() {
    let m = assert_mod("Axe Attacks deal 20% increased Damage", "Damage", Inc, 20.0);
    assert_eq!(m.flags, ModFlags::AXE);
    let m = assert_mod(
        "Wand Attacks have 5% increased Critical Strike Chance",
        "CritChance",
        Inc,
        5.0,
    );
    assert_eq!(m.flags, ModFlags::WAND);
}

#[test]
fn holding_and_wielding_conditions() {
    let shield = tags("10% increased Damage while holding a Shield");
    assert_eq!(
        shield,
        [ModTag::ConditionList {
            var_list: vec!["UsingShield".to_owned()],
            neg: false
        }]
    );
    assert_eq!(
        tags("10% increased Damage while Dual Wielding"),
        [cond("DualWielding")]
    );
    assert_eq!(
        tags("10% increased Damage while wielding a Staff"),
        [cond("UsingStaff")]
    );
    assert_eq!(
        tags("10% increased Damage while holding a Fishing Rod"),
        [cond("UsingFishing")]
    );
}

#[test]
fn life_conditions() {
    assert_eq!(
        tags("20% increased Damage while on Full Life"),
        [cond("FullLife")]
    );
    assert_eq!(
        tags("20% increased Damage while on Low Life"),
        [cond("LowLife")]
    );
    assert_eq!(
        tags("20% increased Damage while not on Low Life"),
        [ModTag::not_condition("LowLife")]
    );
}

#[test]
fn recent_event_conditions() {
    assert_eq!(
        tags("30% increased Critical Strike Chance if you have Crit Recently"),
        [cond("CritRecently")]
    );
    assert_eq!(
        tags("10% increased Damage if you've Killed Recently"),
        [cond("KilledRecently")]
    );
    assert_eq!(
        tags("10% increased Damage if you haven't dealt a Critical Strike Recently"),
        [ModTag::not_condition("CritRecently")]
    );
}

#[test]
fn enemy_conditions() {
    for (line, var) in [
        ("20% increased Damage against Chilled Enemies", "Chilled"),
        ("20% increased Damage against Ignited Enemies", "Ignited"),
        ("20% increased Damage against Shocked Enemies", "Shocked"),
    ] {
        let expected = ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some(var.to_owned()),
            neg: false,
        };
        assert_eq!(tags(line), [expected]);
    }
}

#[test]
fn charge_multipliers() {
    assert_eq!(
        tags("5% increased Damage per Power Charge"),
        [ModTag::multiplier("PowerCharge")]
    );
    assert_eq!(
        tags("5% increased Attack Speed per Frenzy Charge"),
        [ModTag::multiplier("FrenzyCharge")]
    );
    assert_eq!(
        tags("1% additional Physical Damage Reduction per Endurance Charge"),
        [ModTag::multiplier("EnduranceCharge")]
    );
}

#[test]
fn per_attribute_scaling() {
    let expected = |stat: &str, div: f64| {
        [ModTag::PerStat(PerStatTag {
            stat: stat.to_owned(),
            div: Some(div),
            ..PerStatTag::default()
        })]
    };
    assert_eq!(
        tags("1% increased Damage per 10 Strength"),
        expected("Str", 10.0)
    );
    assert_eq!(
        tags("2% increased Evasion Rating per 5 Dexterity"),
        expected("Dex", 5.0)
    );
    assert_eq!(
        tags("1% increased Spell Damage per 16 Intelligence"),
        expected("Int", 16.0)
    );
    let plain = tags("1% increased Damage per Strength");
    assert!(matches!(&plain[0], ModTag::PerStat(t) if t.stat == "Str" && t.div.is_none()));
}

#[test]
fn flags_and_tags_combine() {
    let m = single("10% increased Attack Speed with Bows while on Low Life");
    assert_eq!(m.flags, ModFlags::ATTACK | ModFlags::BOW | ModFlags::HIT);
    assert_eq!(m.tags, [cond("LowLife")]);
}

#[test]
fn unknown_qualifier_stays_unparsed() {
    let result = pob_poe1::mod_parser::parse_mod("10% increased Damage while frobnicating");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(
        result.unparsed_remainder.as_deref(),
        Some("while frobnicating")
    );
    assert!(!result.is_complete());
}

#[test]
fn skill_prefixes_and_keyword_names() {
    let m = assert_mod(
        "Attack Skills deal 20% increased Damage while holding a Shield",
        "Damage",
        Inc,
        20.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::ATTACK);
    assert_eq!(m.tags.len(), 1);
    let m = assert_mod("12% increased Trap Damage", "Damage", Inc, 12.0);
    assert_eq!(m.keyword_flags, KeywordFlags::TRAP);
    let m = assert_mod(
        "12% increased Physical Damage with Maces or Sceptres",
        "PhysicalDamage",
        Inc,
        12.0,
    );
    assert_eq!(m.flags, ModFlags::MACE | ModFlags::HIT);
    assert_mod(
        "50% increased Global Critical Strike Chance",
        "CritChance",
        Inc,
        50.0,
    );
}

#[test]
fn unencumbered_lines_need_the_unencumbered_condition() {
    for line in [
        "10% increased Damage while Unencumbered",
        "10% increased Damage while you are Unencumbered",
    ] {
        assert_eq!(tags(line), [cond("Unencumbered")], "{line}");
    }
}
