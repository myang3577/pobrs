//! Modifier parser tests.

mod affinity_wordings;
mod ailments;
mod buff_and_movement_wordings;
#[path = "../common/parser.rs"]
mod common_parser;
mod damage_gain_wordings;
mod defense_wordings;
mod distance_ramp_wordings;
mod flask_charge_wordings;
mod jewel_radius_wordings;
mod leech_wordings;
mod passives;
mod skills;
mod timeless_jewel_wordings;
mod unique_modifier_wordings;
mod warcry_and_distance_wordings;

use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue,
};
use pob_poe2::mod_parser::{ModParser, ParseResult, keystone_mods};

/// Returns a `PoE` 2 modifier parser built once from the committed workspace game data.
pub(crate) fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

pub(crate) fn parse_mod(line: &str) -> ParseResult {
    parser().parse_mod(line)
}

pub(crate) fn parse_mod_with_source(line: &str, source: &str) -> ParseResult {
    parser().parse_mod_with_source(line, source)
}

/// The 32-bit FNV-1a id that the calculation uses for a skill type name.
fn skill_type_id(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |hash: u32, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// Parses a line and asserts that the parser read all of it.
fn parse_ok(line: &str) -> Vec<Mod> {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    result.mods
}

/// Asserts that the line parses completely into mods with exactly these names, in order.
fn assert_names(line: &str, names: &[&str]) {
    let mods = parse_ok(line);
    let found: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(found, names, "line: {line}");
}

fn single(line: &str) -> Mod {
    let mut mods = parse_ok(line);
    assert_eq!(mods.len(), 1, "line: {line}");
    mods.remove(0)
}

fn assert_base(line: &str, name: &str, value: f64) {
    let m = single(line);
    assert_eq!(
        (m.name.as_str(), m.mod_type),
        (name, ModType::Base),
        "line: {line}"
    );
    assert_eq!(m.value, ModValue::Number(value), "line: {line}");
}

fn assert_inc(line: &str, name: &str, value: f64) {
    let m = single(line);
    assert_eq!(
        (m.name.as_str(), m.mod_type),
        (name, ModType::Inc),
        "line: {line}"
    );
    assert_eq!(m.value, ModValue::Number(value), "line: {line}");
}

#[test]
fn parses_base_stats() {
    assert_base("+10 to maximum Life", "Life", 10.0);
    assert_base("+25 to maximum Mana", "Mana", 25.0);
    assert_base("+30 to Spirit", "Spirit", 30.0);
    assert_base("+50 to maximum Energy Shield", "EnergyShield", 50.0);
    assert_base("+100 to Armour", "Armour", 100.0);
    assert_base("+120 to Evasion Rating", "Evasion", 120.0);
    assert_base("+481 to Accuracy Rating", "Accuracy", 481.0);
    assert_base("+20 to Strength", "Str", 20.0);
    assert_base("+20 to Dexterity", "Dex", 20.0);
    assert_base("-20 to Intelligence", "Int", -20.0);
    assert_base("+5% to Critical Damage Bonus", "CritMultiplier", 5.0);
    assert_base("+4.54% to Critical Hit Chance", "CritChance", 4.54);
    assert_base("+10% to Fire Resistance", "FireResist", 10.0);
    assert_base("+11% to Cold Resistance", "ColdResist", 11.0);
    assert_base("+12% to Lightning Resistance", "LightningResist", 12.0);
    assert_base("-13% to Chaos Resistance", "ChaosResist", -13.0);
    assert_base("+7% to all Elemental Resistances", "ElementalResist", 7.0);
    assert_base("+1% to Maximum Fire Resistance", "FireResistMax", 1.0);
    assert_base("+15% to Block chance", "BlockChance", 15.0);
}

#[test]
fn parses_increased_and_reduced() {
    assert_inc("20% increased Life Regeneration rate", "LifeRegen", 20.0);
    assert_inc("20% increased Mana Regeneration Rate", "ManaRegen", 20.0);
    assert_inc("10% increased Movement Speed", "MovementSpeed", 10.0);
    assert_inc("168% increased Physical Damage", "PhysicalDamage", 168.0);
    assert_inc("10% increased Fire Damage", "FireDamage", 10.0);
    assert_inc("10% increased Cold Damage", "ColdDamage", 10.0);
    assert_inc("10% increased Lightning Damage", "LightningDamage", 10.0);
    assert_inc("10% increased Chaos Damage", "ChaosDamage", 10.0);
    assert_inc("10% increased Elemental Damage", "ElementalDamage", 10.0);
    assert_inc("10% increased Damage", "Damage", 10.0);
    assert_inc(
        "5% increased Spirit Reservation Efficiency of Skills",
        "SpiritReservationEfficiency",
        5.0,
    );
    assert_inc("15% increased Stun Threshold", "StunThreshold", 15.0);
    assert_inc(
        "15% increased Elemental Ailment Threshold",
        "AilmentThreshold",
        15.0,
    );
    assert_inc(
        "15% increased Presence Area of Effect",
        "PresenceArea",
        15.0,
    );
    assert_inc("10% reduced Armour", "Armour", -10.0);
    assert_inc("15% slower Cast Speed", "Speed", -15.0);
}

#[test]
fn parses_more_and_less() {
    let m = single("20% more Damage");
    assert_eq!(
        (m.name.as_str(), m.mod_type, m.value),
        ("Damage", ModType::More, ModValue::Number(20.0))
    );
    let m = single("20% less Damage");
    assert_eq!(m.value, ModValue::Number(-20.0));
    assert_eq!(m.mod_type, ModType::More);
}

#[test]
fn parses_speed_and_damage_with_flags() {
    let m = single("10% increased Attack Speed");
    assert_eq!((m.name.as_str(), m.flags), ("Speed", ModFlags::ATTACK));
    let m = single("10% increased Cast Speed");
    assert_eq!((m.name.as_str(), m.flags), ("Speed", ModFlags::CAST));
    let m = single("12% increased Spell Damage");
    assert_eq!((m.name.as_str(), m.flags), ("Damage", ModFlags::SPELL));
    let m = single("12% increased Attack Damage");
    assert_eq!((m.name.as_str(), m.flags), ("Damage", ModFlags::ATTACK));
    let m = single("20% increased Critical Hit Chance for Attacks");
    assert_eq!((m.name.as_str(), m.flags), ("CritChance", ModFlags::ATTACK));
}

#[test]
fn parses_multi_stat_lines() {
    let mods = parse_ok("+10 to all Attributes");
    let names: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Str", "Dex", "Int", "All"]);
    let mods = parse_ok("+10% to all Resistances");
    let names: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["ElementalResist", "ChaosResist"]);
}

#[test]
fn parses_added_damage() {
    let mods = parse_ok("Adds 13 to 22 Physical Damage");
    assert_eq!(mods.len(), 2);
    assert_eq!(
        (mods[0].name.as_str(), &mods[0].value),
        ("PhysicalMin", &ModValue::Number(13.0))
    );
    assert_eq!(
        (mods[1].name.as_str(), &mods[1].value),
        ("PhysicalMax", &ModValue::Number(22.0))
    );
    let mods = parse_ok("Adds 5 to 9 Cold Damage to Attacks");
    assert_eq!(mods[0].name, "ColdMin");
    assert_eq!(mods[0].keyword_flags, KeywordFlags::ATTACK);
    let mods = parse_ok("Adds 5 to 9 Lightning Damage to Spells");
    assert_eq!(mods[1].name, "LightningMax");
    assert_eq!(mods[1].keyword_flags, KeywordFlags::SPELL);
}

#[test]
fn parses_regeneration() {
    assert_base("Regenerate 5 Life per second", "LifeRegen", 5.0);
    assert_base(
        "Regenerate 1.5% of maximum Life per second",
        "LifeRegenPercent",
        1.5,
    );
    assert_base("Regenerate 4.5 Mana per second", "ManaRegen", 4.5);
}

#[test]
fn parses_charm_slots() {
    assert_base("Has 2 Charm Slots", "CharmLimit", 2.0);
    assert_base("Has 1 Charm Slot", "CharmLimit", 1.0);
    let m = single("Cannot use Charms");
    assert_eq!(
        (m.name.as_str(), m.mod_type, m.value),
        ("CharmLimit", ModType::Override, ModValue::Number(0.0))
    );
}

#[test]
fn parses_keystones() {
    for (line, name, condition) in [
        (
            "Chaos Inoculation",
            "Chaos Inoculation",
            "Condition:HaveChaosInoculation",
        ),
        (
            "Mind Over Matter",
            "Mind Over Matter",
            "Condition:HaveMindOverMatter",
        ),
        (
            "Eldritch Battery",
            "Eldritch Battery",
            "Condition:HaveEldritchBattery",
        ),
        (
            "Resolute Technique",
            "Resolute Technique",
            "Condition:HaveResoluteTechnique",
        ),
        (
            "Giant's Blood",
            "Giant's Blood",
            "Condition:HaveGiant'sBlood",
        ),
        ("Acrobatics", "Acrobatics", "Condition:HaveAcrobatics"),
        (
            "Iron Reflexes",
            "Iron Reflexes",
            "Condition:HaveIronReflexes",
        ),
        (
            "Zealot's Oath",
            "Zealot's Oath",
            "Condition:HaveZealot'sOath",
        ),
        (
            "Eternal Youth",
            "Eternal Youth",
            "Condition:HaveEternalYouth",
        ),
        (
            "Pain Attunement",
            "Pain Attunement",
            "Condition:HavePainAttunement",
        ),
        ("Blood Magic", "Blood Magic", "Condition:HaveBloodMagic"),
        (
            "Avatar of Fire",
            "Avatar of Fire",
            "Condition:HaveAvatarOfFire",
        ),
        (
            "Ancestral Bond",
            "Ancestral Bond",
            "Condition:HaveAncestralBond",
        ),
    ] {
        let mods = parse_ok(line);
        assert_eq!(mods.len(), 2, "{line}");
        assert_eq!(
            (mods[0].name.as_str(), mods[0].mod_type),
            ("Keystone", ModType::List)
        );
        assert_eq!(mods[0].value, ModValue::Text(name.to_owned()));
        assert_eq!(
            (mods[1].name.as_str(), mods[1].mod_type),
            (condition, ModType::Flag)
        );
    }
    assert_eq!(
        parse_ok("chaos inoculation"),
        keystone_mods("Chaos Inoculation")
    );
}

#[test]
fn parses_conditions() {
    let m = single("30% increased Armour while on Low Life");
    assert_eq!(m.name, "Armour");
    assert_eq!(m.tags, [ModTag::condition("LowLife")]);
}

#[test]
fn reports_unparsed_remainder() {
    let result = parse_mod("Gain an unknown benefit on Skill use");
    assert_eq!(result.mods, [] as [Mod; 0]);
    assert!(result.unparsed_remainder.is_some());
    assert!(!result.is_complete());
    let result = parse_mod("+10 to maximum Life and some unknown words");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(
        result.unparsed_remainder.as_deref(),
        Some("and some unknown words")
    );
    assert_eq!(
        parse_mod(""),
        ParseResult {
            mods: Vec::new(),
            unparsed_remainder: Some(String::new())
        }
    );
}

#[test]
fn sets_source() {
    let result = parse_mod_with_source("+10 to maximum Life", "Item:Foo");
    assert_eq!(result.mods[0].source.as_deref(), Some("Item:Foo"));
}

#[test]
fn parsed_mods_evaluate_in_mod_db() {
    let mut db = ModDB::new();
    for line in [
        "+50 to maximum Life",
        "20% increased maximum Life",
        "10% more maximum Life",
        "+30 to Spirit",
        "+10% to Fire Resistance",
        "+15% to all Elemental Resistances",
        "+20% to Cold Resistance",
        "Chaos Inoculation",
    ] {
        for m in parse_mod(line).mods {
            db.add_mod(m);
        }
    }
    let cfg = EvalConfig::default();
    assert!((db.sum(ModType::Base, &["Life"], &cfg) - 50.0).abs() < 1e-9);
    assert!((db.sum(ModType::Inc, &["Life"], &cfg) - 20.0).abs() < 1e-9);
    assert!((db.more(&["Life"], &cfg) - 1.1).abs() < 1e-9);
    assert!((db.combine(&["Life"], &cfg) - 50.0 * 1.2 * 1.1).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["Spirit"], &cfg) - 30.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["FireResist", "ElementalResist"], &cfg) - 25.0).abs() < 1e-9);
    assert!(db.get_condition("HaveChaosInoculation", &cfg));
    assert_eq!(
        db.list(&["Keystone"], &cfg),
        vec![ModValue::Text("Chaos Inoculation".to_owned())]
    );
}

#[test]
fn conditional_mods_respect_db_state() {
    let mut db = ModDB::new();
    for m in parse_mod("30% increased Armour while on Low Life").mods {
        db.add_mod(m);
    }
    let cfg = EvalConfig::default();
    assert!(db.sum(ModType::Inc, &["Armour"], &cfg).abs() < 1e-9);
    db.state.set_condition("LowLife", true);
    assert!((db.sum(ModType::Inc, &["Armour"], &cfg) - 30.0).abs() < 1e-9);
}

#[test]
fn defense_conversion_lines() {
    let m = single("Removes all Mana");
    assert_eq!((m.name.as_str(), m.mod_type), ("Mana", ModType::Override));
    assert_eq!(m.value, ModValue::Number(0.0));
    assert_base(
        "Convert 100% of maximum Energy Shield to maximum Mana",
        "EnergyShieldConvertToMana",
        100.0,
    );
    assert_base(
        "5% of Maximum Life Converted to Energy Shield",
        "LifeConvertToEnergyShield",
        5.0,
    );
    assert_base(
        "15% of Damage is taken from Mana before Life",
        "DamageTakenFromManaBeforeLife",
        15.0,
    );
    assert_base(
        "Has +3 to Evasion Rating per player level",
        "EvasionPerLevel",
        3.0,
    );
    assert_base(
        "Has +2 to maximum Energy Shield per player level",
        "EnergyShieldPerLevel",
        2.0,
    );
    assert_eq!(
        single("Inherent Life granted by Strength is halved").name,
        "HalvesLifeFromStrength"
    );
    assert_inc(
        "20% slower start of Energy Shield Recharge",
        "EnergyShieldRechargeFaster",
        -20.0,
    );
    let names: Vec<String> = parse_ok("+15% of Armour also applies to Elemental Damage")
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(
        names,
        [
            "ArmourAppliesToFireDamageTaken",
            "ArmourAppliesToColdDamageTaken",
            "ArmourAppliesToLightningDamageTaken"
        ]
    );
}

#[test]
fn scaling_and_condition_suffixes() {
    let m = single("3% increased Spell Damage per 100 maximum Mana");
    assert!(m.tags.iter().any(|tag| matches!(
        tag,
        ModTag::PerStat(per) if per.stat == "Mana" && per.div == Some(100.0)
    )));
    let m = single("80% increased Armour from Equipped Body Armour");
    assert_eq!(m.name, "Armour");
    assert!(m.tags.iter().any(|tag| matches!(
        tag,
        ModTag::SlotName { slot_name, neg: false } if slot_name == "Body Armour"
    )));
    let m = single("20% increased Evasion Rating if you haven't been Hit Recently");
    assert!(m.tags.iter().any(|tag| matches!(
        tag,
        ModTag::Condition { var, neg: true } if var == "BeenHitRecently"
    )));
    assert_eq!(single("Maximum Life is 1").name, "Life");
    let ci = parse_mod("Maximum Life becomes 1, Immune to Chaos Damage");
    assert!(ci.is_complete());
    assert!(ci.mods.iter().any(|m| m.name == "ChaosInoculation"));
    assert!(
        ci.mods
            .iter()
            .any(|m| m.name == "ChaosDamageTaken" && m.mod_type == ModType::More)
    );
    let ci_bleed = parse_mod("Immune to Chaos Damage and Bleeding");
    assert!(ci_bleed.is_complete());
    assert!(ci_bleed.mods.iter().any(|m| m.name == "BleedImmune"));
}

#[test]
fn parses_gem_level_lines() {
    let all_spells = single("+3 to Level of all Spell Skills");
    assert_eq!(all_spells.name, "GemLevel");
    assert_eq!(all_spells.keyword_flags, KeywordFlags::SPELL);
    let fire_spells = single("+7 to Level of all Fire Spell Skills");
    assert_eq!(
        fire_spells.tags,
        vec![ModTag::KeywordFlagAnd {
            keyword_flags: KeywordFlags::FIRE | KeywordFlags::SPELL
        }]
    );
    let named = single("+3 to Level of all Volcano Skills");
    assert!(matches!(
        named.tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn parses_flask_penetration_and_totem_speed_wordings() {
    assert_base(
        "Flasks gain 0.17 charges per Second",
        "FlaskChargesGenerated",
        0.17,
    );
    assert_base(
        "Damage Penetrates 8% Cold Resistance",
        "ColdPenetration",
        8.0,
    );
    assert_base(
        "Damage Penetrates 8% of Enemy Elemental Resistances",
        "ElementalPenetration",
        8.0,
    );
    let mana_flask = single("30% increased Mana Recovery from Flasks");
    assert_eq!(mana_flask.name, "FlaskManaRecovery");
    let totem_speed = single("Spells Cast by Totems have 4% increased Cast Speed");
    assert_eq!(totem_speed.name, "Speed");
    assert_eq!(totem_speed.keyword_flags, KeywordFlags::TOTEM);
}

#[test]
fn parses_enemy_and_recent_event_conditions() {
    let dazed = single("15% increased Damage against Dazed Enemies");
    assert!(dazed.tags.iter().any(|t| matches!(
        t,
        ModTag::ActorCondition { actor: Some(a), var: Some(v), neg: false } if a == "enemy" && v == "Dazed"
    )));
    let crit = single("25% increased Damage if you've dealt a Critical Hit in the past 8 seconds");
    assert!(crit.tags.contains(&ModTag::Condition {
        var: "CritInPast8Sec".to_owned(),
        neg: false
    }));
    let charge =
        single("20% increased Critical Damage Bonus if you've consumed a Power Charge Recently");
    assert!(matches!(
        charge.tags.as_slice(),
        [ModTag::Multiplier(m)] if m.var == "RemovablePowerCharge" && m.limit == Some(1.0)
    ));
    let endurance = single("10% increased Armour if you've consumed an Endurance Charge Recently");
    assert!(matches!(
        endurance.tags.as_slice(),
        [ModTag::Multiplier(m)] if m.var == "RemovableEnduranceCharge" && m.limit == Some(1.0)
    ));
}
