//! Support-gem trigger splits (`Mana Flare`, `Fan the Flames`), `TriggerOnCrit`,
//! `SkillName`-scoped `TriggeredSkillMod` isolation, and `supportContext` filtering.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::group_active_skill_entries;

use super::near;
use super::support_fixtures::{eval_support_group, support_game_data, trigger_constants};
use crate::common::builders::num;

#[test]
fn mana_flare_splits_spell_and_attack_and_uses_trigger_on_crit() -> Result<(), String> {
    for (source_id, expected_id, staff) in [
        ("SparkPlayer", "TriggeredManaFlarePlayer", false),
        ("WindBlastPlayer", "TriggeredManaFlareAttackPlayer", true),
    ] {
        let group = |main: u32| {
            format!(
                r#"<Skill mainActiveSkill="{main}" enabled="true">
                <Gem nameSpec="{source_id}" skillId="{source_id}" level="1" enabled="true"/>
                <Gem nameSpec="Mana Flare" gemId="G/ManaFlare" skillId="SupportManaFlarePlayer" level="1" enabled="true"/>
                </Skill>"#
            )
        };
        let (src, _, _) = eval_support_group(&group(1), staff, "")?;
        let (out, data, doc) = eval_support_group(&group(2), staff, "")?;
        let entries = group_active_skill_entries(&data, &doc.skill_sets[0].groups[0]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].1.id, expected_id);
        assert_eq!(entries[1].1.name, "Mana Flare");

        let source_rate = num(&src, "Speed")?;
        let crit_chance = num(&src, "CritChance")?;
        let cap = num(&out, "TriggerRateCap")?;
        let interval = 1.0 / source_rate;
        let hits_per_cd = (1.0 / cap / interval - 1e-9).ceil().max(1.0);
        let expected_rate = 1.0 / ((hits_per_cd - 1.0 + 100.0 / crit_chance) * interval);
        near(num(&out, "SkillTriggerRate")?, expected_rate)?;
        assert!(num(&out, "FireMinBase")? > 0.0);
        assert_eq!(num(&out, "PhysicalMinBase")?, 0.0);

        let (half_mana, _, _) = eval_support_group(
            &group(2),
            staff,
            r#"<Input name="multiplierCurrentManaPercentage" number="50"/>"#,
        )?;
        assert!(num(&half_mana, "FireMinBase")? < num(&out, "FireMinBase")?);
    }
    Ok(())
}

#[test]
fn fan_the_flames_spell_version_uses_gale_hit_interval() -> Result<(), String> {
    let group = |main: u32| {
        format!(
            r#"<Skill mainActiveSkill="{main}" enabled="true">
            <Gem nameSpec="Tornado" skillId="TornadoPlayer" level="1" enabled="true"/>
            <Gem nameSpec="Lundara's Gale" gemId="G/LundarasGale" skillId="SupportLundarasGalePlayer" level="1" enabled="true"/>
            <Gem nameSpec="Fan The Flames I" gemId="G/FanTheFlames" skillId="SupportFanTheFlamesPlayer" level="1" enabled="true"/>
            </Skill>"#
        )
    };
    let (gale_out, _, _) = eval_support_group(&group(2), false, "")?;
    let (not_ignited, data, doc) = eval_support_group(&group(3), false, "")?;
    let entries = group_active_skill_entries(&data, &doc.skill_sets[0].groups[0]);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].1.id, "TriggeredFanTheFlamesSpellPlayerTwo");
    near(num(&not_ignited, "SkillTriggerRate")?, 0.0)?;

    let ignited_cfg = r#"<Input name="conditionEnemyIgnited" boolean="true"/>"#;
    let (ignited, _, _) = eval_support_group(&group(3), false, ignited_cfg)?;
    near(
        num(&ignited, "SkillTriggerRate")?,
        num(&gale_out, "HitSpeed")?,
    )?;
    assert!(num(&ignited, "TotalDPS")? > 0.0);
    Ok(())
}

#[test]
fn shared_trigger_source_keeps_support_conditions_separate() -> Result<(), String> {
    let group = |main: u32| {
        format!(
            r#"<Skill mainActiveSkill="{main}" enabled="true">
            <Gem nameSpec="Wind Blast" skillId="WindBlastPlayer" level="1" enabled="true"/>
            <Gem nameSpec="Fan The Flames I" gemId="G/FanTheFlames" skillId="SupportFanTheFlamesPlayer" level="1" enabled="true"/>
            <Gem nameSpec="Mana Flare" gemId="G/ManaFlare" skillId="SupportManaFlarePlayer" level="1" enabled="true"/>
            <Gem nameSpec="Bone Shrapnel" gemId="G/BoneShrapnel" skillId="SupportBoneShrapnelPlayer" level="1" enabled="true"/>
            </Skill>"#
        )
    };
    let ignited = r#"<Input name="conditionEnemyIgnited" boolean="true"/>"#;
    let (src, _, _) = eval_support_group(&group(1), true, ignited)?;
    let (fan, _, _) = eval_support_group(&group(2), true, ignited)?;
    let expected_fan = num(&src, "Speed")? * num(&src, "HitChance")? / 100.0;
    near(num(&fan, "SkillTriggerRate")?, expected_fan)?;

    // Bone Shrapnel (index 4) does not inherit Fan the Flames's ignited TriggerChance or Mana
    // Flare's TriggerOnCrit.
    let (bone, _, _) = eval_support_group(&group(4), true, ignited)?;
    near(num(&bone, "SkillTriggerRate")?, 0.0)?;
    Ok(())
}

#[test]
fn support_context_keeps_first_when_unsupported_and_both_when_both_supported() -> Result<(), String>
{
    let (tree, constants) = trigger_constants()?;
    let data = support_game_data()?;
    let parse_group = |gems_xml: &str| -> Result<BuildDocument, String> {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
            <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
            <Skills activeSkillSet="1"><SkillSet id="1">
            <Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">{gems_xml}</Skill>
            </SkillSet></Skills></PathOfBuilding2>"#
        );
        BuildDocument::parse(&xml).map_err(|e| e.to_string())
    };

    let alone = parse_group(
        r#"<Gem nameSpec="Mana Flare" gemId="G/ManaFlare" skillId="SupportManaFlarePlayer" level="1" enabled="true"/>"#,
    )?;
    let alone_ids: Vec<_> = group_active_skill_entries(&data, &alone.skill_sets[0].groups[0])
        .into_iter()
        .map(|(_, s)| s.id.as_str())
        .collect();
    assert_eq!(alone_ids, ["TriggeredManaFlarePlayer"]);

    let both = parse_group(
        r#"<Gem nameSpec="Spark" skillId="SparkPlayer" level="1" enabled="true"/>
           <Gem nameSpec="Wind Blast" skillId="WindBlastPlayer" level="1" enabled="true"/>
           <Gem nameSpec="Mana Flare" gemId="G/ManaFlare" skillId="SupportManaFlarePlayer" level="1" enabled="true"/>"#,
    )?;
    let both_entries = group_active_skill_entries(&data, &both.skill_sets[0].groups[0]);
    let both_ids: Vec<_> = both_entries.iter().map(|(_, s)| s.id.as_str()).collect();
    assert_eq!(
        both_ids,
        [
            "SparkPlayer",
            "WindBlastPlayer",
            "TriggeredManaFlarePlayer",
            "TriggeredManaFlareAttackPlayer",
        ]
    );
    let out = calculate_build(&both, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    let full_names: Vec<_> = out
        .full_dps_skills
        .iter()
        .map(|row| row.skill_name.as_str())
        .collect();
    assert!(full_names.contains(&"Mana Flare (Spell)"));
    assert!(full_names.contains(&"Mana Flare (Attack)"));
    Ok(())
}
