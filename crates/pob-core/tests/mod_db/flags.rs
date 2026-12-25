//! Mod flag, keyword flag, and source matching.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModTag, ModType};

use super::support::{base, cfg_flags, close, db_with};

#[test]
fn mod_flags_require_all_bits() {
    let db = db_with(&[
        base("Damage", 10.0).with_flags(ModFlags::ATTACK | ModFlags::MELEE),
        base("Damage", 1.0),
    ]);
    let sum = |flags| db.sum(ModType::Base, &["Damage"], &cfg_flags(flags));
    assert!(close(
        sum(ModFlags::ATTACK | ModFlags::MELEE | ModFlags::HIT),
        11.0
    ));
    assert!(close(sum(ModFlags::ATTACK), 1.0));
    assert!(close(sum(ModFlags::NONE), 1.0));
}

#[test]
fn mod_flag_or_requires_any_bit() {
    let tag = ModTag::ModFlagOr {
        mod_flags: ModFlags::ATTACK | ModFlags::SPELL,
    };
    let db = db_with(&[base("Damage", 10.0).with_tag(tag)]);
    let sum = |flags| db.sum(ModType::Base, &["Damage"], &cfg_flags(flags));
    assert!(close(sum(ModFlags::SPELL | ModFlags::HIT), 10.0));
    assert!(close(sum(ModFlags::HIT), 0.0));
    assert!(close(sum(ModFlags::NONE), 0.0));
}

#[test]
fn keyword_flags_match_any_by_default() {
    let kw = KeywordFlags::FIRE | KeywordFlags::COLD;
    let db = db_with(&[base("Damage", 5.0).with_keyword_flags(kw)]);
    let sum = |kw| {
        let cfg = EvalConfig {
            keyword_flags: kw,
            ..EvalConfig::default()
        };
        db.sum(ModType::Base, &["Damage"], &cfg)
    };
    assert!(close(sum(KeywordFlags::FIRE), 5.0));
    assert!(close(sum(KeywordFlags::LIGHTNING), 0.0));
    assert!(close(sum(KeywordFlags::NONE), 0.0));
}

#[test]
fn keyword_flags_match_all_with_match_all_bit() {
    let kw = KeywordFlags::FIRE | KeywordFlags::COLD | KeywordFlags::MATCH_ALL;
    assert!(!KeywordFlags::FIRE.matches(kw));
    assert!((KeywordFlags::FIRE | KeywordFlags::COLD).matches(kw));
    assert!(KeywordFlags::NONE.matches(KeywordFlags::NONE));
    assert!(KeywordFlags::NONE.matches(KeywordFlags::MATCH_ALL));
}

#[test]
fn keyword_flag_and_tag_requires_all_bits() {
    let tag = ModTag::KeywordFlagAnd {
        keyword_flags: KeywordFlags::AURA | KeywordFlags::CURSE,
    };
    let db = db_with(&[base("Effect", 4.0).with_tag(tag)]);
    let sum = |kw| {
        let cfg = EvalConfig {
            keyword_flags: kw,
            ..EvalConfig::default()
        };
        db.sum(ModType::Base, &["Effect"], &cfg)
    };
    assert!(close(sum(KeywordFlags::AURA | KeywordFlags::CURSE), 4.0));
    assert!(close(
        sum(KeywordFlags::AURA | KeywordFlags::CURSE | KeywordFlags::FIRE),
        4.0
    ));
    assert!(close(sum(KeywordFlags::CURSE), 0.0));
    assert!(close(sum(KeywordFlags::NONE), 0.0));
}

#[test]
fn flag_bit_helpers() {
    let mut flags = ModFlags::ATTACK;
    flags |= ModFlags::HIT;
    assert!(flags.contains(ModFlags::ATTACK));
    assert!(flags.intersects(ModFlags::HIT | ModFlags::SPELL));
    assert!(!flags.contains(ModFlags::HIT | ModFlags::SPELL));
    assert_eq!((flags & ModFlags::HIT).bits(), 0x4);
    assert_eq!(ModFlags::from_bits(0x600), ModFlags::SOURCE_MASK);
    assert_eq!(ModFlags::POE2_WEAPON_MASK.bits(), 0xF_5FFF_0000);
}

#[test]
fn poe2_weapon_flags_fill_the_weapon_mask() {
    let types = ModFlags::AXE
        | ModFlags::BOW
        | ModFlags::CLAW
        | ModFlags::DAGGER
        | ModFlags::MACE
        | ModFlags::STAFF
        | ModFlags::SWORD
        | ModFlags::WAND
        | ModFlags::UNARMED
        | ModFlags::FISHING
        | ModFlags::CROSSBOW
        | ModFlags::FLAIL
        | ModFlags::SPEAR
        | ModFlags::TALISMAN;
    let classes = ModFlags::POE2_WEAPON_MELEE
        | ModFlags::POE2_WEAPON_RANGED
        | ModFlags::POE2_WEAPON_1H
        | ModFlags::POE2_WEAPON_2H;
    assert_eq!(ModFlags::CROSSBOW.bits(), 0x0400_0000);
    assert_eq!(ModFlags::TALISMAN.bits(), 0x4000_0000);
    assert_eq!(ModFlags::TRAP.bits(), 0x8000_0000);
    assert_eq!(
        ModFlags::from_upstream_name(pob_core::Game::Poe2, "Trap"),
        Some(ModFlags::TRAP)
    );
    assert_eq!(ModFlags::POE2_WEAPON_2H.bits(), 0x8_0000_0000);
    // Upstream `WeaponMask` has no Warstaff or Trap bit.
    assert!(ModFlags::POE2_WEAPON_MASK.contains(types));
    assert!(!ModFlags::POE2_WEAPON_MASK.intersects(ModFlags::QUARTERSTAFF));
    assert!(!ModFlags::POE2_WEAPON_MASK.intersects(ModFlags::TRAP));
    assert!(ModFlags::POE2_WEAPON_MASK.contains(classes));
}

#[test]
fn source_filter_matches_text_before_colon() {
    let db = db_with(&[
        base("Life", 10.0).with_source("Item:Helmet"),
        base("Life", 5.0).with_source("Tree:Node"),
        base("Life", 1.0),
        base("Life", 2.0).with_source(""),
    ]);
    let cfg = EvalConfig {
        source: Some("Item".into()),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["Life"], &cfg), 10.0));
    let mut breakdown = pob_core::breakdown::StatBreakdown::new("Life");
    breakdown.add_entries(&db, ModType::Base, &["Life"], &EvalConfig::default());
    let unknown: Vec<f64> = breakdown
        .entries
        .iter()
        .filter(|e| e.source == "Unknown")
        .map(|e| e.value)
        .collect();
    assert_eq!(unknown, [1.0, 2.0]);
}
