//! Party Member Stats, the links, and the aura debuffs of party members (`CalcPerform.lua`,
//! `CalcDefence.lua`, and `CalcOffence.lua` read `actor.partyMembers`). The boxes are upstream
//! exports.

use super::super::debuffs::aura_debuff;
use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_bundle, rusted_sword, spell_group,
};
use crate::{Spec, TestResult, data, run};

fn party(stats: &str, links: &str) -> String {
    format!(
        "<Party destination=\"All\" append=\"false\" ShowAdvanceTools=\"false\">\
         <ImportedBuffs name=\"PartyMemberStats\">{stats}</ImportedBuffs>\
         <ImportedBuffs name=\"Link Skills\">{links}</ImportedBuffs></Party>"
    )
}

const PROTECTIVE_LINK: &str = "Protective Link\n100\n\
    1|Skill:ProtectiveLink|BlockAttackChanceIsEqualToParent|FLAG|-|-|type=GlobalEffect/effectType=Link\n\
    1|Skill:ProtectiveLink|MaximumBlockAttackChanceIsEqualToParent|FLAG|-|-|type=GlobalEffect/effectType=Link\n---";

#[test]
fn protective_link_gives_the_block_chance_of_the_party_member() -> TestResult {
    let xml = party("BlockChance=25\nBlockChanceMax=60", PROTECTIVE_LINK);
    let spec = Spec {
        party: &xml,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("BlockChanceMax"), 60.0);
    assert_eq!(out.stat("BlockChance"), 25.0);
    // The maximum of the party member also limits its block chance.
    let xml = party("BlockChance=70\nBlockChanceMax=60", PROTECTIVE_LINK);
    let capped = Spec {
        party: &xml,
        ..Spec::default()
    };
    assert_eq!(run(&capped, &[START_NODE])?.stat("BlockChance"), 60.0);
    Ok(())
}

#[test]
fn soul_link_takes_damage_from_the_energy_shield_of_the_party_member() -> TestResult {
    let link = "Soul Link\n100\n\
        30|Skill:SoulLink|TakenFromParentESBeforeYou|BASE|-|-|type=GlobalEffect/effectType=Link\n---";
    let xml = party("EnergyShieldRecoveryCap=782", link);
    let spec = Spec {
        party: &xml,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("SoulLinkMitigation"), 30.0);
    assert_eq!(out.stat("AlliedEnergyShield"), 782.0);
    Ok(())
}

#[test]
fn shared_fortification_and_endurance_charges_need_the_flag_of_the_party_member() -> TestResult {
    let shared = party(
        "PartyMemberFortifyEqualToYours\nFortificationStacks=25\n\
         PartyMemberMaximumEnduranceChargesEqualToYours\nEnduranceChargesMax=7",
        "",
    );
    let spec = Spec {
        party: &shared,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    // The stacks of the party member raise the maximum, and the player has all of them.
    assert_eq!(out.stat("MaximumFortification"), 25.0);
    assert_eq!(out.stat("FortificationStacks"), 25.0);
    assert_eq!(out.stat("EnduranceChargesMax"), 7.0);
    let unflagged = party("FortificationStacks=25\nEnduranceChargesMax=7", "");
    let spec = Spec {
        party: &unflagged,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("FortificationStacks"), 0.0);
    assert_eq!(out.stat("EnduranceChargesMax"), 3.0);
    Ok(())
}

#[test]
fn destructive_link_gives_the_main_hand_crit_chance_of_the_party_member() -> TestResult {
    let link = "Destructive Link\n100\n\
        1|Skill:DestructiveLink|MainHandCritIsEqualToParent|FLAG|-|-|type=GlobalEffect/effectType=Link,type=Condition/var=MainHandAttack\n---";
    let xml = party("MainHand.CritChance=8", link);
    let gear = rusted_sword();
    let spec = Spec {
        party: &xml,
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("MainHand.CritChance"), 8.0);
    Ok(())
}

#[test]
fn flame_link_adds_a_percent_of_the_life_of_the_party_member() -> TestResult {
    let link = "Flame Link\n100\n\
        219|Skill:FlameLink|FireMin|BASE|-|-|type=GlobalEffect/effectType=Link\n\
        3|Skill:FlameLink|FireMin|BASE|-|-|type=GlobalEffect/effectType=Link,type=PercentStat/actor=parent/percent=1/stat=Life\n---";
    let gear = rusted_sword();
    let without = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let xml = party("Life=1544", link);
    let with = Spec {
        party: &xml,
        ..without
    };
    // 219, and 3 for each 1% of 1,544 Life rounded up (46.32 is 47). The two lines differ only in
    // the tag that reads the party member, so the merge of the buff keeps both.
    let added = run(&with, &[START_NODE])?.stat("MainHand.FireMin")
        - run(&without, &[START_NODE])?.stat("MainHand.FireMin");
    assert_eq!(added, 266.0);
    Ok(())
}

/// Fire spell damage with the aura debuff of the player and a party member's aura debuff of the
/// same name at `effect` percent, divided by the damage without both.
fn party_debuff_ratio(effect: u32) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    add_skill(&mut bundle, &aura_debuff())?;
    let party = format!(
        "<Party destination=\"All\" append=\"false\" ShowAdvanceTools=\"false\">\
         <ImportedBuffs name=\"Aura\">TestDebuff\n{effect}\n\
         10|Skill:TestDebuff|FireDamageTaken|INC|-|-|type=GlobalEffect/effectType=AuraDebuff\n\
         ---</ImportedBuffs></Party>"
    );
    let plain = spell_group("PlainSpell", 1);
    let base = Spec {
        groups: &plain,
        ..Spec::default()
    };
    let groups = format!("{plain}{}", spell_group("TestDebuff", 1));
    let with = Spec {
        groups: &groups,
        party: &party,
        ..Spec::default()
    };
    let dps = |spec: &Spec<'_>| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval_bundle(spec, &[START_NODE], &bundle)?.stat("TotalDPS"))
    };
    Ok(dps(&with)? / dps(&base)?)
}

#[test]
fn a_stronger_party_aura_debuff_cancels_the_aura_debuff_of_the_player() -> TestResult {
    // Upstream sets the effect of the debuff of the player to 0, and then skips the party debuff
    // because the enemy is affected by the debuff of the name (`CalcPerform.lua:2734`).
    assert_close(party_debuff_ratio(150)?, 1.0);
    // A weaker party debuff does not change the debuff of the player.
    assert_close(party_debuff_ratio(50)?, 1.1);
    Ok(())
}
