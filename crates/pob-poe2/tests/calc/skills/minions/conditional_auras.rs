//! Auras whose effect needs a condition of the player (`effectCond`), such as the banners that
//! need `BannerPlanted`, and hidden minions (`Artillery Squad`) that skip auras and Presence.
//! Upstream `TestSkills_spec.lua` "Banner auras" and `4b70c4a1b`.

use pob_core::build_xml::PartyBox;
use pob_poe2::calc::CalcOutput;
use serde_json::json;

use super::summoned::minion_data;
use crate::common::builders::num;
use crate::common::real_data::{eval_real, eval_real_with, shipped};
use crate::common::{eval_build_with_data, stat_mods_skill};
use pob_core::CalcPurpose;

/// The `Minion.FireResist` of the fixture minion without buffs.
const BASE_FIRE_RESIST: f64 = 20.0;

const WAR_BANNER_GROUP: &str = r#"<Skill enabled="true"><Gem nameSpec="War Banner" gemId="Metadata/Items/Gems/SkillGemWarBanner" skillId="WarBannerReservationPlayer" level="20" quality="0" enabled="true" enableGlobal1="true" enableGlobal2="true"/></Skill>"#;
const DREAD_BANNER_GROUP: &str = r#"<Skill enabled="true"><Gem nameSpec="Dread Banner" gemId="Metadata/Items/Gems/SkillGemDreadBanner" skillId="DreadBannerReservationPlayer" level="20" quality="0" enabled="true" enableGlobal1="true" enableGlobal2="true"/></Skill>"#;
const LIGHTLESS_ABOMINATION: &str = "Metadata/Monsters/LeagueAbyss/Lightless/Cocoon3Spectre";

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

fn banner_config(planted: bool) -> String {
    format!(r#"<Input name="bannerPlanted" boolean="{planted}"/>"#)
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

/// Upstream `TestSkills_spec.lua:2675`: level-20 War Banner grants 25% more attack damage, 50%
/// increased accuracy, and 25% increased attack speed only while planted, without changing spell
/// cast speed.
#[test]
fn war_banner_grants_attack_stats_to_player_only_while_planted() -> Result<(), String> {
    // High flat fire damage avoids integer rounding noise and armor nonlinearity on AverageHit.
    let club = r#"<Items activeItemSet="1"><Item id="1">Rarity: RARE
Test Club
Wooden Club
Adds 1000 to 1000 Fire Damage</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#;
    let attack_groups = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Mace Strike" gemId="Metadata/Items/Gems/SkillGemPlayerDefault1HMace" skillId="Melee1HMacePlayer" level="20" quality="0" enabled="true"/></Skill>{WAR_BANNER_GROUP}"#
    );
    let off = eval_real("", club, &attack_groups, &banner_config(false))?;
    let on = eval_real("", club, &attack_groups, &banner_config(true))?;
    let ratio = |stat: &str| -> Result<f64, String> { Ok(num(&on, stat)? / num(&off, stat)?) };
    let fire_min = ratio("MainHand.FireMin")?;
    assert!((fire_min - 1.25).abs() < 1e-4, "fire_min ratio={fire_min}");
    let acc = ratio("MainHand.Accuracy")?;
    assert!((acc - 1.50).abs() < 1e-6, "accuracy ratio={acc}");
    let spd = ratio("Speed")?;
    assert!((spd - 1.25).abs() < 1e-6, "speed ratio={spd}");

    let spell_groups = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Spark" gemId="Metadata/Items/Gems/SkillGemSpark" skillId="SparkPlayer" level="20" quality="0" enabled="true"/></Skill>{WAR_BANNER_GROUP}"#
    );
    let spell_off = eval_real("", "", &spell_groups, &banner_config(false))?;
    let spell_on = eval_real("", "", &spell_groups, &banner_config(true))?;
    assert!((num(&spell_on, "Speed")? - num(&spell_off, "Speed")?).abs() < 1e-9);
    Ok(())
}

/// Upstream `TestSkills_spec.lua:2690`: level-20 War Banner reaches a Lightless Abomination
/// companion while planted (25% more attack damage, 50% increased accuracy, 25% increased attack
/// speed) and exports to party members without a receiver condition.
#[test]
fn war_banner_reaches_companion_and_exports_to_party_while_planted() -> Result<(), String> {
    let raised = format!(r#"<BeastCompanion id="{LIGHTLESS_ABOMINATION}"/>"#);
    let groups = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Companion: {{0}}" gemId="Metadata/Items/Gems/SkillGemSummonBeast" skillId="SummonBeastPlayer" level="20" quality="0" enabled="true"/></Skill>{WAR_BANNER_GROUP}"#
    );
    let items = r#"<Import exportParty="true"/>"#;
    let cfg = |planted: bool| {
        format!(
            "{}<Input name=\"enemyArmour\" number=\"0\"/><Input name=\"customMods\" string=\"Minions have +100 to Accuracy Rating\"/>",
            banner_config(planted)
        )
    };
    let off = eval_real(&raised, items, &groups, &cfg(false))?;
    let on = eval_real(&raised, items, &groups, &cfg(true))?;
    let ratio = |stat: &str| -> Result<f64, String> { Ok(num(&on, stat)? / num(&off, stat)?) };
    // Minion hit min/max round to integers before averaging, so AverageHit is within 0.001 of 1.25.
    let dmg = ratio("Minion.MainHand.AverageHit")?;
    assert!((dmg - 1.25).abs() < 1e-3, "minion damage ratio={dmg}");
    let acc = ratio("Minion.MainHand.Accuracy")?;
    assert!((acc - 1.50).abs() < 1e-6, "minion accuracy ratio={acc}");
    let spd = ratio("Minion.Speed")?;
    assert!((spd - 1.25).abs() < 1e-6, "minion speed ratio={spd}");

    let off_export = off
        .party_exports
        .as_ref()
        .ok_or("no exports")?
        .text(PartyBox::Aura);
    assert!(!off_export.contains("WarBannerPlayer"), "{off_export}");
    let on_export = on
        .party_exports
        .as_ref()
        .ok_or("no exports")?
        .text(PartyBox::Aura);
    assert!(
        on_export.contains("25|Skill:WarBannerPlayer|Damage|MORE"),
        "{on_export}"
    );
    assert!(
        on_export.contains("50|Skill:WarBannerPlayer|Accuracy|INC"),
        "{on_export}"
    );
    assert!(
        on_export.contains("25|Skill:WarBannerPlayer|Speed|INC"),
        "{on_export}"
    );
    assert!(!on_export.contains("type=Condition"), "{on_export}");
    Ok(())
}

/// Upstream `TestSkills_spec.lua:2726`: level-20 Dread Banner grants 60% more ailment threshold
/// and +4% maximum elemental resistances while planted.
#[test]
fn dread_banner_grants_ailment_threshold_and_max_resists_while_planted() -> Result<(), String> {
    let off = eval_real("", "", DREAD_BANNER_GROUP, &banner_config(false))?;
    let on = eval_real("", "", DREAD_BANNER_GROUP, &banner_config(true))?;
    assert_eq!(
        num(&on, "FireResistMax")? - num(&off, "FireResistMax")?,
        4.0
    );
    assert_eq!(
        num(&on, "ColdResistMax")? - num(&off, "ColdResistMax")?,
        4.0
    );
    assert_eq!(
        num(&on, "LightningResistMax")? - num(&off, "LightningResistMax")?,
        4.0
    );
    assert_eq!(
        num(&on, "MissingFireResist")? - num(&off, "MissingFireResist")?,
        4.0
    );
    assert_eq!(
        num(&on, "MissingColdResist")? - num(&off, "MissingColdResist")?,
        4.0
    );
    assert!((num(&on, "AilmentThreshold")? / num(&off, "AilmentThreshold")? - 1.6).abs() < 1e-6);
    Ok(())
}

/// Upstream `4b70c4a1b`: the shipped Artillery Squad minion (`TacticianMinion`) has
/// `HiddenMonster`, so player auras and Presence effects skip it while reaching normal minions.
#[test]
fn artillery_squad_has_hidden_monster_and_skips_auras_and_presence() -> Result<(), String> {
    let data = &shipped()?.data;
    let artillery = data
        .minions
        .get("TacticianMinion")
        .ok_or("missing TacticianMinion")?;
    assert_eq!(artillery.name, "Artillery Squad");
    assert!(
        artillery
            .mod_list
            .iter()
            .any(|m| m.name == "HiddenMonster" && m.mod_type == "FLAG")
    );

    let presence = r#"<Input name="customMods" string="Allies in your Presence have +30% to Fire Resistance"/>"#;
    // Tactician notable `Unleash Hell!` (node 1988) grants `Supporting Fire` (`TacticianMinion`).
    let tactician = ("Mercenary", 9, 1, "1988");
    let artillery_groups = format!(
        r#"<Skill mainActiveSkill="1" source="Tree:1988" enabled="true"><Gem nameSpec="Supporting Fire" skillId="SupportingFirePlayer" level="20" quality="0" enabled="true"/></Skill>{DREAD_BANNER_GROUP}"#
    );
    let artillery_off = eval_real_with(
        tactician,
        ("", "", &artillery_groups, &banner_config(false)),
        CalcPurpose::Main,
    )?;
    let artillery_on = eval_real_with(
        tactician,
        (
            "",
            "",
            &artillery_groups,
            &format!("{}{presence}", banner_config(true)),
        ),
        CalcPurpose::Main,
    )?;
    assert_eq!(
        num(&artillery_on, "Minion.FireResist")?,
        num(&artillery_off, "Minion.FireResist")?
    );
    assert_eq!(
        num(&artillery_on, "Minion.FireResistMax")?,
        num(&artillery_off, "Minion.FireResistMax")?
    );

    let wolf_groups = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Wolf Pack" gemId="Metadata/Items/Gems/SkillGemWolfPack" skillId="WolfPackPlayer" level="20" quality="0" enabled="true"/></Skill>{DREAD_BANNER_GROUP}"#
    );
    let wolf_off = eval_real("", "", &wolf_groups, &banner_config(false))?;
    let wolf_on = eval_real(
        "",
        "",
        &wolf_groups,
        &format!("{}{presence}", banner_config(true)),
    )?;
    assert_eq!(
        num(&wolf_on, "Minion.FireResist")? - num(&wolf_off, "Minion.FireResist")?,
        30.0
    );
    assert_eq!(
        num(&wolf_on, "Minion.FireResistMax")? - num(&wolf_off, "Minion.FireResistMax")?,
        4.0
    );
    Ok(())
}
