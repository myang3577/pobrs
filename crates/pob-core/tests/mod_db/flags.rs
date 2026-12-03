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
fn keyword_flag_or_tag() {
    let tag = ModTag::KeywordFlagOr {
        keyword_flags: KeywordFlags::AURA | KeywordFlags::CURSE,
    };
    let db = db_with(&[base("Effect", 4.0).with_tag(tag)]);
    let with = EvalConfig {
        keyword_flags: KeywordFlags::CURSE,
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["Effect"], &with), 4.0));
    assert!(close(
        db.sum(ModType::Base, &["Effect"], &EvalConfig::default()),
        0.0
    ));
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
fn source_filter_matches_text_before_colon() {
    let db = db_with(&[
        base("Life", 10.0).with_source("Item:Helmet"),
        base("Life", 5.0).with_source("Tree:Node"),
        base("Life", 1.0),
    ]);
    let cfg = EvalConfig {
        source: Some("Item".into()),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["Life"], &cfg), 10.0));
}
