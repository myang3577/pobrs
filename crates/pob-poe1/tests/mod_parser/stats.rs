//! Stat families: names, types, and values.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, ModValue};

use crate::support::{assert_mod, names, single};
use pob_poe1::mod_parser::parse_mod;

const BASE: ModType = ModType::Base;
const INC: ModType = ModType::Inc;
const MORE: ModType = ModType::More;

#[test]
fn parses_base_stats() {
    let cases: &[(&str, &str, f64)] = &[
        ("+10 to maximum Life", "Life", 10.0),
        ("+40 to maximum Mana", "Mana", 40.0),
        ("+50 to maximum Energy Shield", "EnergyShield", 50.0),
        ("+30 to Strength", "Str", 30.0),
        ("+20 to Dexterity", "Dex", 20.0),
        ("+25 to Intelligence", "Int", 25.0),
        ("+100 to Armour", "Armour", 100.0),
        ("+120 to Evasion Rating", "Evasion", 120.0),
        ("+30 to Ward", "Ward", 30.0),
        ("+40% to Fire Resistance", "FireResist", 40.0),
        ("+41% to Cold Resistance", "ColdResist", 41.0),
        ("+42% to Lightning Resistance", "LightningResist", 42.0),
        ("-30% to Chaos Resistance", "ChaosResist", -30.0),
        ("+1% to maximum Fire Resistance", "FireResistMax", 1.0),
        ("+2% to maximum Cold Resistance", "ColdResistMax", 2.0),
        (
            "+3% to maximum Lightning Resistance",
            "LightningResistMax",
            3.0,
        ),
        ("+4% to maximum Chaos Resistance", "ChaosResistMax", 4.0),
        ("+10% to all Elemental Resistances", "ElementalResist", 10.0),
        ("+15% to Critical Strike Multiplier", "CritMultiplier", 15.0),
        ("+100 to Accuracy Rating", "Accuracy", 100.0),
        ("+12% to Damage over Time Multiplier", "DotMultiplier", 12.0),
        ("+1 to Maximum Power Charges", "PowerChargesMax", 1.0),
        ("+1 to Maximum Frenzy Charges", "FrenzyChargesMax", 1.0),
        (
            "+1 to Maximum Endurance Charges",
            "EnduranceChargesMax",
            1.0,
        ),
        (
            "+1 to maximum number of Summoned Totems",
            "ActiveTotemLimit",
            1.0,
        ),
    ];
    for (line, name, value) in cases {
        assert_mod(line, name, BASE, *value);
    }
}

#[test]
fn parses_increased_stats() {
    let cases: &[(&str, &str, f64)] = &[
        ("10% increased maximum Life", "Life", 10.0),
        ("12% increased maximum Energy Shield", "EnergyShield", 12.0),
        ("14% increased Armour", "Armour", 14.0),
        ("15% increased Evasion Rating", "Evasion", 15.0),
        ("16% increased Movement Speed", "MovementSpeed", 16.0),
        ("20% increased Critical Strike Chance", "CritChance", 20.0),
        ("10% increased Physical Damage", "PhysicalDamage", 10.0),
        ("11% increased Fire Damage", "FireDamage", 11.0),
        ("12% increased Cold Damage", "ColdDamage", 12.0),
        ("13% increased Lightning Damage", "LightningDamage", 13.0),
        ("14% increased Chaos Damage", "ChaosDamage", 14.0),
        ("15% increased Elemental Damage", "ElementalDamage", 15.0),
        ("16% increased Damage", "Damage", 16.0),
        ("30% increased Mana Regeneration Rate", "ManaRegen", 30.0),
        ("31% increased Life Regeneration Rate", "LifeRegen", 31.0),
        ("10% increased Area of Effect", "AreaOfEffect", 10.0),
        ("10% increased Projectile Speed", "ProjectileSpeed", 10.0),
        ("10% increased Skill Effect Duration", "Duration", 10.0),
        (
            "10% increased Mana Reservation Efficiency of Skills",
            "ManaReservationEfficiency",
            10.0,
        ),
        (
            "10% increased Life Reservation Efficiency of Skills",
            "LifeReservationEfficiency",
            10.0,
        ),
        ("10% increased Accuracy Rating", "Accuracy", 10.0),
        (
            "5% faster Energy Shield Recharge Rate",
            "EnergyShieldRecharge",
            5.0,
        ),
    ];
    for (line, name, value) in cases {
        assert_mod(line, name, INC, *value);
    }
}

#[test]
fn reduced_and_less_negate_the_value() {
    assert_mod("10% reduced Mana Reserved", "ManaReserved", INC, -10.0);
    assert_mod("30% reduced Movement Speed", "MovementSpeed", INC, -30.0);
    assert_mod("20% less Damage", "Damage", MORE, -20.0);
    assert_mod("20% more Armour", "Armour", MORE, 20.0);
    assert_mod(
        "50% less Energy Shield Recharge Rate",
        "EnergyShieldRecharge",
        MORE,
        -50.0,
    );
}

#[test]
fn speed_carries_attack_or_cast_flags() {
    let attack = assert_mod("10% increased Attack Speed", "Speed", INC, 10.0);
    assert_eq!(attack.flags, ModFlags::ATTACK);
    let cast = assert_mod("10% increased Cast Speed", "Speed", INC, 10.0);
    assert_eq!(cast.flags, ModFlags::CAST);
    let both = assert_mod("5% increased Attack and Cast Speed", "Speed", INC, 5.0);
    assert!(both.flags.is_empty());
}

#[test]
fn damage_names_carry_mode_flags() {
    let spell = assert_mod("20% increased Spell Damage", "Damage", INC, 20.0);
    assert_eq!(spell.flags, ModFlags::SPELL);
    let attack = assert_mod("20% increased Attack Damage", "Damage", INC, 20.0);
    assert_eq!(attack.flags, ModFlags::ATTACK);
    let dot = assert_mod("20% increased Damage over Time", "Damage", INC, 20.0);
    assert_eq!(dot.flags, ModFlags::DOT);
    let cold_dot = assert_mod(
        "20% increased Cold Damage over Time",
        "ColdDamage",
        INC,
        20.0,
    );
    assert_eq!(cold_dot.keyword_flags, KeywordFlags::COLD_DOT);
}

#[test]
fn multi_stat_lines_make_one_mod_per_stat() {
    assert_eq!(names("+10 to all Attributes"), ["Str", "Dex", "Int", "All"]);
    assert_eq!(
        names("+10 to Strength and Dexterity"),
        ["Str", "Dex", "StrDex"]
    );
    assert_eq!(
        names("+10% to Fire and Cold Resistances"),
        ["FireResist", "ColdResist"]
    );
    assert_eq!(
        names("+10% to all Resistances"),
        ["ElementalResist", "ChaosResist"]
    );
    assert_eq!(names("+5 to maximum Life and Mana"), ["Life", "Mana"]);
}

#[test]
fn parses_added_damage() {
    let cases: &[(&str, &str)] = &[
        ("Adds 5 to 10 Physical Damage", "Physical"),
        ("Adds 5 to 10 Fire Damage", "Fire"),
        ("Adds 5 to 10 Cold Damage", "Cold"),
        ("Adds 5 to 10 Lightning Damage", "Lightning"),
        ("Adds 5 to 10 Chaos Damage", "Chaos"),
    ];
    for (line, kind) in cases {
        let mods = crate::support::parse_complete(line).mods;
        assert_eq!(mods.len(), 2, "line: {line}");
        assert_eq!(mods[0].name, format!("{kind}Min"));
        assert_eq!(mods[0].value.as_number(), Some(5.0));
        assert_eq!(mods[1].name, format!("{kind}Max"));
        assert_eq!(mods[1].value.as_number(), Some(10.0));
        assert!(
            mods.iter()
                .all(|m| m.mod_type == BASE && m.keyword_flags.is_empty())
        );
    }
}

#[test]
fn added_damage_to_attacks_or_spells_sets_keywords() {
    let attacks = crate::support::parse_complete("Adds 3 to 8 Fire Damage to Attacks").mods;
    assert!(
        attacks
            .iter()
            .all(|m| m.keyword_flags == KeywordFlags::ATTACK)
    );
    let spells = crate::support::parse_complete("Adds 3 to 8 Cold Damage to Spells").mods;
    assert!(
        spells
            .iter()
            .all(|m| m.keyword_flags == KeywordFlags::SPELL)
    );
    let both =
        crate::support::parse_complete("Adds 3 to 8 Chaos Damage to Attacks and Spells").mods;
    let expected = KeywordFlags::ATTACK | KeywordFlags::SPELL;
    assert!(both.iter().all(|m| m.keyword_flags == expected));
}

#[test]
fn parses_regeneration_forms() {
    assert_mod("5.5 Life Regenerated per second", "LifeRegen", BASE, 5.5);
    assert_mod("Regenerate 15 Mana per second", "ManaRegen", BASE, 15.0);
    assert_mod(
        "Regenerate 2% of Life per second",
        "LifeRegenPercent",
        BASE,
        2.0,
    );
    assert_mod(
        "0.5% of Life Regenerated per second",
        "LifeRegenPercent",
        BASE,
        0.5,
    );
    assert_mod(
        "Regenerate 1% of Energy Shield per second",
        "EnergyShieldRegenPercent",
        BASE,
        1.0,
    );
    assert_eq!(
        names("Regenerate 1% of Life and Mana per second"),
        ["LifeRegenPercent", "ManaRegenPercent"]
    );
}

#[test]
fn parses_block_and_suppression_chance() {
    assert_mod("+5% Chance to Block", "BlockChance", BASE, 5.0);
    assert_mod(
        "+4% Chance to Block Spell Damage",
        "SpellBlockChance",
        BASE,
        4.0,
    );
    assert_mod(
        "+3% Chance to Block Attack Damage",
        "BlockChance",
        BASE,
        3.0,
    );
    assert_mod(
        "+10% chance to Suppress Spell Damage",
        "SpellSuppressionChance",
        BASE,
        10.0,
    );
    assert_mod(
        "+1% to maximum Chance to Block Attack Damage",
        "BlockChanceMax",
        BASE,
        1.0,
    );
}

#[test]
fn parses_gain_as_extra_and_conversion_suffixes() {
    assert_mod(
        "Gain 10% of Physical Damage as Extra Fire Damage",
        "PhysicalDamageGainAsFire",
        BASE,
        10.0,
    );
    assert_mod(
        "Gain 15% of Cold Damage as Extra Chaos Damage",
        "ColdDamageGainAsChaos",
        BASE,
        15.0,
    );
    assert_mod(
        "25% of Physical Damage Converted to Cold Damage",
        "PhysicalDamageConvertToCold",
        BASE,
        25.0,
    );
    assert_mod(
        "2% of Physical Attack Damage Leeched as Life",
        "PhysicalDamageLifeLeech",
        BASE,
        2.0,
    );
}

#[test]
fn parses_penetration() {
    let m = assert_mod(
        "Damage Penetrates 10% Fire Resistance",
        "FirePenetration",
        BASE,
        10.0,
    );
    assert_eq!(m.tags, [] as [ModTag; 0]);
    assert_mod(
        "Damage Penetrates 5% Elemental Resistances",
        "ElementalPenetration",
        BASE,
        5.0,
    );
}

#[test]
fn parses_aura_effect_with_skill_type_tags() {
    let m = assert_mod(
        "10% increased effect of Non-Curse Auras from your Skills",
        "AuraEffect",
        INC,
        10.0,
    );
    assert_eq!(m.tags.len(), 2);
    let m = single("20% increased Mana Reservation Efficiency");
    assert_eq!(m.name, "ManaReservationEfficiency");
}

#[test]
fn attribute_requirements_do_not_collide_with_attributes() {
    let cases: &[(&str, &[&str])] = &[
        ("+10 Strength Requirement", &["StrRequirement"]),
        ("-20 Dexterity Requirement", &["DexRequirement"]),
        ("+5 Intelligence Requirement", &["IntRequirement"]),
        (
            "+5 Strength and Intelligence Requirement",
            &["StrRequirement", "IntRequirement"],
        ),
        (
            "20% reduced Attribute Requirements",
            &["StrRequirement", "DexRequirement", "IntRequirement"],
        ),
    ];
    for (line, expected) in cases {
        assert_eq!(&names(line), expected, "line: {line}");
    }
}

#[test]
fn parses_convert_armour_es_to_life_and_cull() {
    assert_eq!(
        names("Gain maximum Life instead of maximum Energy Shield from equipped Armour Items"),
        ["ConvertArmourESToLife"]
    );
    assert_mod(
        "Kill Enemies that have 30% or lower Life when Hit by your Skills",
        "CullPercent",
        ModType::Max,
        30.0,
    );
}

#[test]
fn parses_recoup_lines() {
    assert_mod(
        "20% of Damage taken Recouped as Life",
        "LifeRecoup",
        BASE,
        20.0,
    );
    assert_mod(
        "10% of Fire Damage taken Recouped as Life",
        "FireLifeRecoup",
        BASE,
        10.0,
    );
    assert_mod(
        "15% of Damage taken Recouped as Energy Shield",
        "EnergyShieldRecoup",
        BASE,
        15.0,
    );
    assert_mod(
        "25% increased Recovery from Recoup",
        "RecoupRecoveryAmount",
        INC,
        25.0,
    );
}

#[test]
fn parses_stun_threshold_and_duration_stats() {
    let cases: &[(&str, &str, ModType, f64)] = &[
        ("20% increased Stun Threshold", "StunThreshold", INC, 20.0),
        (
            "10% reduced Enemy Stun Threshold",
            "EnemyStunThreshold",
            INC,
            -10.0,
        ),
        (
            "20% increased Stun Duration on Enemies",
            "EnemyStunDuration",
            INC,
            20.0,
        ),
        (
            "20% reduced Stun Duration on you",
            "StunDuration",
            INC,
            -20.0,
        ),
        ("20% increased Block Recovery", "BlockRecovery", INC, 20.0),
    ];
    for (line, name, kind, value) in cases {
        assert_mod(line, name, *kind, *value);
    }
}

#[test]
fn parses_multi_word_gem_level_keywords() {
    let m = single("+1 to Level of all Lightning Spell Skill Gems");
    assert_eq!(m.name, "GemProperty");
    let single_word = single("+1 to Level of all Spell Skill Gems");
    assert_eq!(single_word.name, "GemProperty");
    assert_ne!(m.value, single_word.value);
}

#[test]
fn socketed_gem_damage_wraps_into_an_extra_skill_mod() {
    let m = single("Socketed Gems deal 30% more Elemental Damage");
    assert_eq!(m.name, "ExtraSkillMod");
    assert!(m.tags.iter().any(|t| matches!(t, ModTag::SocketedIn(_))));
    assert_eq!(
        single("+3 to Level of all Ethereal Knives Gems").name,
        "GemProperty"
    );
    assert_eq!(
        single("Socketed Skills deal 40% more Attack Damage").name,
        "ExtraSkillMod"
    );
}

#[test]
fn shrine_buff_lines_set_the_shrine_condition() {
    for (line, name) in [
        (
            "You have Lesser Massive Shrine Buff",
            "Condition:LesserMassiveShrine",
        ),
        (
            "You have Acceleration Shrine Buff",
            "Condition:AccelerationShrine",
        ),
    ] {
        let m = single(line);
        assert_eq!(m.name, name);
        assert_eq!(m.value, ModValue::Bool(true));
    }
    assert_mod(
        "58% increased Effect of Shrine Buffs on you",
        "ShrineBuffEffect",
        INC,
        58.0,
    );
}

#[test]
fn pierce_lines_add_their_counts_for_every_target_wording() {
    for (line, count) in [
        ("Projectiles Pierce 2 additional Targets", 2.0),
        ("Projectiles Pierce 1 additional Target", 1.0),
        ("Projectiles Pierce an additional Target", 1.0),
        ("Projectiles Pierce 2 Targets", 2.0),
        ("Projectiles Pierce 1 Target", 1.0),
    ] {
        let m = assert_mod(line, "PierceCount", BASE, count);
        assert!(m.tags.is_empty(), "line: {line}");
    }
}

#[test]
fn conditional_pierce_lines_keep_their_conditions() {
    let phasing = assert_mod(
        "Projectiles Pierce 5 additional Targets while you have Phasing",
        "PierceCount",
        BASE,
        5.0,
    );
    assert_eq!(phasing.tags, [ModTag::condition("Phasing")]);
    let hunter = assert_mod(
        "Projectiles Pierce 2 additional Targets if 2 Hunter Items are Equipped",
        "PierceCount",
        BASE,
        2.0,
    );
    assert!(matches!(
        hunter.tags.as_slice(),
        [ModTag::MultiplierThreshold(tag)] if tag.var == "HunterItem" && tag.threshold == Some(2.0)
    ));
}

#[test]
fn eaten_soul_lines_add_their_counts() {
    assert_mod(
        "+5 to maximum number of eaten souls",
        "SoulEaterMax",
        BASE,
        5.0,
    );
}

#[test]
fn spells_have_a_chance_to_deal_double_damage_with_the_spell_flag() {
    let m = assert_mod(
        "Spells have a 10% chance to deal Double Damage",
        "DoubleDamageChance",
        BASE,
        10.0,
    );
    assert_eq!(m.flags, ModFlags::SPELL);
}

#[test]
fn the_article_is_skipped_only_after_spells() {
    assert_eq!(
        single("Spells have a 10% chance to deal Double Damage").name,
        "DoubleDamageChance"
    );
    let attacks = parse_mod("Attacks have a 10% chance to deal Double Damage");
    assert_ne!(attacks.unparsed_remainder, None);
}
