//! Block lines of the Guardian, Bastion of Hope, and Sinistral Runegraft passives, and recovery
//! on block.

use pob_core::mod_db::{ModTag, ModType};

use crate::support::{assert_mod, names, single, tags};

#[test]
fn recent_attack_grants_block_to_allies_through_an_aura() {
    let line = "If you've Attacked Recently, you and Allies within 6 metres have +10% Chance to Block Attack Damage";
    assert_eq!(single(line).name, "ExtraAura");
    assert!(tags(line).contains(&ModTag::condition("AttackedRecently")));
}

#[test]
fn recent_spell_grants_spell_block_to_allies_through_an_aura() {
    let line = "If you've Cast a Spell Recently, you and Allies within 6 metres have +25% Chance to Block Spell Damage";
    assert!(tags(line).contains(&ModTag::condition("CastSpellRecently")));
}

#[test]
fn shield_block_replacement_needs_a_shield() {
    let line = "Gain 50% Chance to Block from Equipped Shield instead of the Shield's value";
    assert_mod(line, "ReplaceShieldBlock", ModType::Override, 50.0);
    assert!(tags(line).contains(&ModTag::condition("UsingShield")));
}

#[test]
fn spell_block_scales_with_overcapped_attack_block() {
    let line =
        "+2% Chance to Block Spell Damage for each 1% Overcapped Chance to Block Attack Damage";
    assert_mod(line, "SpellBlockChance", ModType::Base, 2.0);
    assert!(
        matches!(tags(line).as_slice(), [ModTag::PerStat(t)] if t.stat == "BlockChanceOverCap")
    );
}

#[test]
fn doubled_dual_wielding_bonuses_set_both_conditions() {
    let line = "Inherent Bonuses from Dual Wielding are Doubled";
    assert_eq!(
        names(line),
        [
            "Condition:DoubledInherentDualWieldingSpeed",
            "Condition:DoubledInherentDualWieldingBlock"
        ]
    );
    assert_eq!(
        names("Dual Wielding does not inherently grant Chance to Block Attack Damage"),
        ["Condition:NoInherentBlock"]
    );
}

#[test]
fn passive_point_grants_add_extra_points() {
    assert_mod(
        "Grants 1 Passive Skill Point",
        "ExtraPoints",
        ModType::Base,
        1.0,
    );
    assert_mod(
        "Grants 2 Passive Skill Points",
        "ExtraPoints",
        ModType::Base,
        2.0,
    );
}

#[test]
fn energy_shield_on_block_scales_with_armour() {
    let m = single("Recover Energy Shield equal to 2% of Armour when you Block");
    assert_eq!(m.name, "EnergyShieldOnBlock");
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::PercentStat(tag) if tag.stat == "Armour" && tag.percent == Some(2.0)
    )));
}
