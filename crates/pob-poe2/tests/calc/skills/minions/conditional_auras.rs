//! Auras whose effect needs a condition of the player (`effectCond`), such as the banners that
//! need `BannerPlanted`. Upstream `TestSkills_spec.lua` "Banner auras": the aura reaches the
//! minions and the party members while the player has the condition, and the exported modifiers
//! have no condition that the receiver must have.

use pob_core::build_xml::PartyBox;
use pob_poe2::calc::CalcOutput;
use serde_json::json;

use super::summoned::minion_data;
use crate::common::builders::num;
use crate::common::{eval_build_with_data, stat_mods_skill};

/// The `Minion.FireResist` of the fixture minion without buffs.
const BASE_FIRE_RESIST: f64 = 20.0;

/// A build with a minion main skill and an aura that gives 10% fire resistance while the player
/// uses a flask, which the config option `conditionUsingFlask` sets.
fn eval(using_flask: bool) -> Result<CalcOutput, String> {
    let tag = json!({ "type": "GlobalEffect", "effectType": "Aura", "effectCond": "UsingFlask" });
    let mods = json!([{ "name": "FireResist", "mod_type": "BASE", "value": null, "flags": 0,
        "keyword_flags": 0, "tags": [tag] }]);
    let aura = stat_mods_skill("TestBanner", &["Aura"], ("test_banner", 10.0), &mods);
    let mut data = minion_data();
    data["skills"].as_array_mut().ok_or("no skills")?.push(aura);
    let groups = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>
        <Skill enabled="true"><Gem nameSpec="TestBanner" skillId="TestBanner" level="1" enabled="true" enableGlobal1="true"/></Skill>"#;
    let config = format!(r#"<Input name="conditionUsingFlask" boolean="{using_flask}"/>"#);
    eval_build_with_data(&data, r#"<Import exportParty="true"/>"#, groups, &config)
}

#[test]
fn an_aura_with_a_player_condition_reaches_the_minions_while_the_player_has_it()
-> Result<(), String> {
    assert_eq!(num(&eval(false)?, "Minion.FireResist")?, BASE_FIRE_RESIST);
    assert_eq!(
        num(&eval(true)?, "Minion.FireResist")?,
        BASE_FIRE_RESIST + 10.0
    );
    Ok(())
}

#[test]
fn an_aura_with_a_player_condition_exports_without_a_receiver_condition() -> Result<(), String> {
    let exported = |using_flask: bool| -> Result<String, String> {
        let exports = eval(using_flask)?.party_exports.ok_or("no exports")?;
        Ok(exports.text(PartyBox::Aura))
    };
    assert!(!exported(false)?.contains("TestBanner"));
    let text = exported(true)?;
    assert!(
        text.contains("10|Skill:TestBanner|FireResist|BASE"),
        "{text}"
    );
    assert!(!text.contains("type=Condition"), "{text}");
    Ok(())
}
