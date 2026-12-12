//! The buffs of the party members on the minions of the player (`CalcPerform.lua:2888-2995` and
//! `3296-3306`). The boxes are in the format of upstream exports.

use pob_poe2::calc::CalcOutput;

use super::summoned::minion_data;
use crate::common::builders::num;
use crate::common::eval_build_with_data;

/// The `Minion.FireResist` of the fixture minion without buffs.
const BASE_FIRE_RESIST: f64 = 20.0;

/// Calculates a build with a minion main skill and the Aura and Warcry boxes of a party member.
fn eval_party(aura: &str, warcry: &str) -> Result<CalcOutput, String> {
    let party = format!(
        r#"<Party destination="All" append="false" ShowAdvanceTools="false"><ImportedBuffs name="Aura">{aura}</ImportedBuffs><ImportedBuffs name="Warcry Skills">{warcry}</ImportedBuffs></Party>"#
    );
    let group = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
    eval_build_with_data(&minion_data(), &party, group, "")
}

fn minion_fire_resist(aura: &str, warcry: &str) -> Result<f64, String> {
    Ok(num(&eval_party(aura, warcry)?, "Minion.FireResist")? - BASE_FIRE_RESIST)
}

#[test]
fn the_auras_of_a_party_member_reach_the_minions_at_their_effect() -> Result<(), String> {
    let aura = "Purity of Fire\n110\n\
        40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura\n---";
    // Upstream scales the aura by its effect only: 40 * 110%.
    assert_eq!(minion_fire_resist(aura, "")?, 44.0);
    Ok(())
}

#[test]
fn shared_buffs_and_warcries_of_a_party_member_reach_the_minions() -> Result<(), String> {
    let shared = "otherEffects\n\
        Flame Wall|120|10|Skill:FlameWall|FireResist|BASE|-|-|type=GlobalEffect/effectType=Buff\n---";
    // The effect of the buff adds to the effect of buffs on the minion: 10 * 120%.
    assert_eq!(minion_fire_resist(shared, "")?, 12.0);
    let warcry = "Infernal Cry\n50\n\
        10|Skill:InfernalCry|FireResist|BASE|-|-|type=GlobalEffect/effectType=Warcry\n---";
    assert_eq!(minion_fire_resist("", warcry)?, 5.0);
    Ok(())
}

#[test]
fn each_extra_aura_of_a_party_member_reaches_the_minions() -> Result<(), String> {
    // Two appended exports with the same modifier: the minion gets both.
    let extra = "extraAura\n\
        7|Tree:1|FireResist|BASE|-|-|-\n\
        7|Tree:1|FireResist|BASE|-|-|-\n---";
    assert_eq!(minion_fire_resist(extra, "")?, 14.0);
    Ok(())
}
