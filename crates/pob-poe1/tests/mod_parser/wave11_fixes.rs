//! Regression tests of the `rev-phase4-wave11` parser findings.

use pob_core::mod_db::ModType::Inc;
use pob_core::mod_db::{KeywordFlags, ModTag};

use crate::support::{assert_mod, single};

#[test]
fn triggered_spells_use_the_spell_keyword_flag() {
    let m = assert_mod(
        "10% increased Damage with Triggered Spells",
        "Damage",
        Inc,
        10.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::SPELL);
    assert_eq!(m.flags.bits(), 0);
    assert!(m.tags.iter().any(|t| matches!(t, ModTag::SkillType { .. })));
}

#[test]
fn magic_ring_crit_line_needs_a_magic_ring_in_the_left_slot() {
    let m =
        single("Take no extra damage from Critical Strikes if you have a Magic Ring in Left Slot");
    assert_eq!(m.name, "ReduceCritExtraDamage");
    assert!(m.tags.contains(&ModTag::condition("MagicItemInRing 1")));
}
