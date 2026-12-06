//! Core keystone stat lines.

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore};
use pob_poe1::mod_parser::{KEYSTONE_STATS, parse_keystone, parse_mod};

fn keystone_db(name: &str) -> ModDB<'static> {
    let result = parse_keystone(name).unwrap_or_default();
    assert!(
        result.is_complete(),
        "keystone {name}: {:?}",
        result.unparsed_remainder
    );
    let mut db = ModDB::new();
    db.add_list(&result.mods);
    db
}

fn has_flag(db: &ModDB<'_>, flag: &str) -> bool {
    db.flag(&[flag], &EvalConfig::default())
}

#[test]
fn every_core_keystone_parses_completely() {
    let expected = [
        "Chaos Inoculation",
        "Resolute Technique",
        "Mind Over Matter",
        "Eldritch Battery",
        "Iron Reflexes",
        "Acrobatics",
        "Point Blank",
        "Elemental Overload",
        "Ancestral Bond",
        "Avatar of Fire",
        "Blood Magic",
        "Zealot's Oath",
        "Ghost Reaver",
        "Eternal Youth",
        "Vaal Pact",
        "Pain Attunement",
        "Unwavering Stance",
        "Divine Shield",
        "Lethe Shade",
        "Iron Will",
        "Crimson Dance",
    ];
    for name in expected {
        let result = parse_keystone(name);
        assert!(result.is_some(), "missing keystone {name}");
        assert_eq!(KEYSTONE_STATS.iter().filter(|(n, _)| *n == name).count(), 1);
    }
    assert!(parse_keystone("Phase Acrobatics").is_none());
}

#[test]
fn cached_keystone_parse_matches_uncached_line_parses() {
    for (name, lines) in KEYSTONE_STATS {
        let uncached: Vec<_> = lines.iter().flat_map(|line| parse_mod(line).mods).collect();
        // The second call reads every line from the parse cache.
        for _ in 0..2 {
            let cached = parse_keystone(name).unwrap_or_default();
            assert_eq!(cached.mods, uncached, "keystone {name}");
        }
    }
}

#[test]
fn keystone_flags_reach_the_database() {
    let cases = [
        ("Chaos Inoculation", "ChaosInoculation"),
        ("Resolute Technique", "CannotBeEvaded"),
        ("Resolute Technique", "NeverCrit"),
        ("Iron Reflexes", "IronReflexes"),
        ("Acrobatics", "ConvertSpellSuppressionToSpellDodge"),
        ("Point Blank", "PointBlank"),
        ("Elemental Overload", "AilmentsAreNeverFromCrit"),
        ("Ancestral Bond", "DealNoDamage"),
        ("Blood Magic", "BloodMagicReserved"),
        ("Zealot's Oath", "ZealotsOath"),
        ("Ghost Reaver", "GhostReaver"),
        ("Ghost Reaver", "NoEnergyShieldRecharge"),
        ("Eldritch Battery", "EnergyShieldProtectsMana"),
        ("Eternal Youth", "EnergyShieldRechargeAppliesToLife"),
        ("Vaal Pact", "CannotRecoverLifeOutsideLeech"),
        ("Unwavering Stance", "CannotEvade"),
        ("Unwavering Stance", "StunImmune"),
        ("Divine Shield", "ArmourESRecoveryCap"),
        ("Iron Will", "IronWill"),
    ];
    for (keystone, flag) in cases {
        assert!(
            has_flag(&keystone_db(keystone), flag),
            "{keystone} should set {flag}"
        );
    }
}

#[test]
fn chaos_inoculation_removes_chaos_damage_taken() {
    let db = keystone_db("Chaos Inoculation");
    assert_eq!(db.more(&["ChaosDamageTaken"], &EvalConfig::default()), 0.0);
}

#[test]
fn mind_over_matter_takes_damage_from_mana() {
    let db = keystone_db("Mind Over Matter");
    let cfg = EvalConfig::default();
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["DamageTakenFromManaBeforeLife"],
            &cfg
        ),
        40.0
    );
}

#[test]
fn eldritch_battery_halves_recharge() {
    let db = keystone_db("Eldritch Battery");
    assert_eq!(
        db.more(&["EnergyShieldRecharge"], &EvalConfig::default()),
        0.5
    );
}

#[test]
fn acrobatics_overrides_suppression_and_caps_dodge() {
    let db = keystone_db("Acrobatics");
    let cfg = EvalConfig::default();
    assert_eq!(db.max_val(&["SpellDodgeChanceMax"], &cfg), None);
    let value = db.override_val(&["SpellDodgeChanceMax"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(75.0));
    let value = db.override_val(&["SpellSuppressionChance"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(0.0));
}

#[test]
fn avatar_of_fire_converts_and_removes_other_damage() {
    let db = keystone_db("Avatar of Fire");
    let cfg = EvalConfig::default();
    for kind in ["Physical", "Cold", "Lightning"] {
        let name = format!("{kind}DamageConvertToFire");
        assert_eq!(
            db.sum(pob_core::mod_db::ModType::Base, &[name.as_str()], &cfg),
            50.0
        );
    }
    for kind in ["Physical", "Cold", "Lightning", "Chaos"] {
        assert!(has_flag(&db, &format!("DealNo{kind}")));
    }
    assert!(!has_flag(&db, "DealNoFire"));
}

#[test]
fn blood_magic_removes_mana_and_costs_life() {
    let db = keystone_db("Blood Magic");
    let cfg = EvalConfig::default();
    // -100% and 10% more maximum Life: only the Mana modifier is multiplied away.
    assert_eq!(db.more(&["Mana"], &cfg), 0.0);
    assert!((db.more(&["Life"], &cfg) - 1.1).abs() < 1e-9);
    assert!(has_flag(&db, "CostLifeInsteadOfMana"));
}

#[test]
fn vaal_pact_makes_melee_leech_instant() {
    let db = keystone_db("Vaal Pact");
    let melee = EvalConfig {
        flags: ModFlags::MELEE,
        ..EvalConfig::default()
    };
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["InstantLifeLeech"],
            &melee
        ),
        100.0
    );
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["InstantLifeLeech"],
            &EvalConfig::default()
        ),
        0.0
    );
}

#[test]
fn pain_attunement_needs_low_life() {
    let mut db = keystone_db("Pain Attunement");
    let cfg = EvalConfig {
        flags: ModFlags::SPELL,
        ..EvalConfig::default()
    };
    assert_eq!(db.more(&["Damage"], &cfg), 1.0);
    db.state.set_condition("LowLife", true);
    assert!((db.more(&["Damage"], &cfg) - 1.3).abs() < 1e-9);
}

#[test]
fn elemental_overload_needs_a_recent_crit() {
    let mut db = keystone_db("Elemental Overload");
    let cfg = EvalConfig {
        keyword_flags: pob_core::mod_db::KeywordFlags::HIT,
        ..EvalConfig::default()
    };
    assert_eq!(db.more(&["ElementalDamage"], &cfg), 1.0);
    db.state.set_condition("CritInPast8Sec", true);
    assert!((db.more(&["ElementalDamage"], &cfg) - 1.4).abs() < 1e-9);
}

#[test]
fn ancestral_bond_adds_a_totem_and_blocks_own_damage() {
    let db = keystone_db("Ancestral Bond");
    let cfg = EvalConfig::default();
    assert_eq!(
        db.sum(pob_core::mod_db::ModType::Base, &["ActiveTotemLimit"], &cfg),
        1.0
    );
    assert!(has_flag(&db, "DealNoDamage"));
    let totem = EvalConfig {
        skill_types: [26].into_iter().collect(),
        ..EvalConfig::default()
    };
    assert!(!db.flag(&["DealNoDamage"], &totem));
}

#[test]
fn crimson_dance_raises_bleed_stacks() {
    let db = keystone_db("Crimson Dance");
    let cfg = EvalConfig::default();
    let value = db.override_val(&["BleedStacksMax"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(8.0));
    assert!(
        (db.more(
            &["Damage"],
            &EvalConfig {
                keyword_flags: pob_core::mod_db::KeywordFlags::BLEED,
                ..cfg
            }
        ) - 0.5)
            .abs()
            < 1e-9
    );
}
