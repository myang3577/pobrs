//! Tests for the adoption of plain groups by item-granted skill groups.

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;

use super::apply_adopted_group_target;
use super::legacy_groups::with_adopted_legacy_groups;

const BUILD: &str = r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/><Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="7"/>
        <Gem skillId="SupportA" nameSpec="Support A" level="1"/></Skill>
      <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Skull Call">
        <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="0"/></Skill>
      <Skill enabled="true"><Gem skillId="Other" nameSpec="Other" level="14"/></Skill>
    </SkillSet></Skills></PathOfBuilding2>"#;

fn skill_entry(id: &str, name: &str, highest: u32) -> serde_json::Value {
    let levels: Vec<_> = (1..=highest)
        .map(|level| {
            serde_json::json!({ "stat_interpolation": [], "level": level, "level_requirement": 1,
                "cost": {}, "reservation": {} })
        })
        .collect();
    serde_json::json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": false,
        "cast_time": null, "base_effectiveness": null,
        "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": [], "add_skill_types": [],
        "exclude_skill_types": [], "levels": levels,
        "stat_sets": [{
            "levels": [{ "level": 1, "actor_level": 1.0, "values": [],
                "stat_interpolation": [] }],
            "stat_map": {}, "constant_stats": [], "stat_keys": [], "base_flags": [],
            "label": null
        }]
    })
}

/// Game data with one skill that defines levels 1 to `highest`.
fn data(highest: u32) -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
        "skills": [skill_entry("SigilOfPowerPlayer", "Sigil", highest)]
    })))
    .map_err(|e| e.to_string())
}

#[test]
fn plain_group_with_the_granted_skill_takes_the_item_slot() -> Result<(), String> {
    let doc = BuildDocument::parse(BUILD).map_err(|e| e.to_string())?;
    let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.doc.skill_sets[0].groups;
    assert_eq!(groups[0].slot.as_deref(), Some("Weapon 1 Swap"));
    assert_eq!(groups[0].source.as_deref(), Some("Item:10:Skull Call"));
    assert_eq!(groups[0].gems.len(), 2);
    assert_eq!(groups[0].gems[0].quality, Some(0));
    assert_eq!(groups.len(), 2);
    assert!(groups[1].slot.is_none());
    assert_eq!(adopted.map_group_index(0), (0, false));
    assert_eq!(adopted.map_group_index(1), (0, true));
    assert_eq!(adopted.map_group_index(2), (1, false));
    Ok(())
}

#[test]
fn granted_group_adopts_only_the_first_matching_plain_group() -> Result<(), String> {
    let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1">
        <Skill enabled="true" slot="Weapon 1" source="Item:1:Staff">
            <Gem skillId="SigilOfPowerPlayer" level="14"/>
        </Skill>
        <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
            <Gem skillId="SupportA" level="1"/></Skill>
        <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
            <Gem skillId="SupportB" level="1"/></Skill>
    </SkillSet></Skills></PathOfBuilding2>"#;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(adopted.map_group_index(0), (0, true));
    assert_eq!(adopted.map_group_index(1), (0, false));
    assert_eq!(adopted.map_group_index(2), (1, false));
    assert_eq!(groups[0].gems[1].skill_id.as_deref(), Some("SupportA"));
    assert_eq!(groups[1].gems[1].skill_id.as_deref(), Some("SupportB"));

    let mut rows = [0, 1, 3].map(|index| FullDpsSkillRow::new(index, "Sigil", "Sigil", 1.0));
    adopted.align_full_dps_rows(&mut rows);
    assert_eq!(rows.map(|row| row.group_index), [1, 2, 3]);
    Ok(())
}

#[test]
fn adopted_group_replaces_the_merged_granted_group_as_main_group() -> Result<(), String> {
    let doc = BuildDocument::parse(BUILD).map_err(|e| e.to_string())?;
    assert_eq!(doc.meta.main_socket_group, 2);
    let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(adopted.doc.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn removed_granted_group_shifts_a_later_main_group() -> Result<(), String> {
    let xml = BUILD
        .replace("mainSocketGroup=\"2\"", "mainSocketGroup=\"3\"")
        .replace("</SkillSet>", "<Skill enabled=\"true\"/></SkillSet>");
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(adopted.doc.skill_sets[0].groups.len(), 3);
    assert_eq!(adopted.doc.meta.main_socket_group, 2);
    Ok(())
}

#[test]
fn disabled_granted_group_still_adopts() -> Result<(), String> {
    let xml = BUILD.replacen(
        "<Skill enabled=\"true\" slot",
        "<Skill enabled=\"false\" slot",
        1,
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(
        adopted.doc.skill_sets[0].groups[0].slot.as_deref(),
        Some("Weapon 1 Swap")
    );
    Ok(())
}

#[test]
fn granted_level_above_the_skill_levels_matches_the_normalized_level() -> Result<(), String> {
    let xml = BUILD.replace("level=\"14\" quality=\"0\"", "level=\"21\" quality=\"0\"");
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    assert!(with_adopted_legacy_groups(&doc, &data(14)?).is_some());
    Ok(())
}

#[test]
fn groups_with_another_level_are_not_adopted() -> Result<(), String> {
    let xml = BUILD.replacen(
        "level=\"14\" quality=\"7\"",
        "level=\"13\" quality=\"7\"",
        1,
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    assert!(with_adopted_legacy_groups(&doc, &data(20)?).is_none());
    Ok(())
}

fn multi_skill_data() -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
        "skills": [
            skill_entry("SigilOfPowerPlayer", "Sigil", 20),
            skill_entry("LegacyExtra", "Legacy Extra", 20),
            skill_entry("GrantedExtra", "Granted Extra", 20),
        ]
    })))
    .map_err(|e| e.to_string())
}

/// Legacy group 1 selects `LegacyExtra` (active skill 2) and skill part 1 of the sigil. Granted
/// main group 2 selects `GrantedExtra` (active skill 2) with skill part 2.
const SELECTION_BUILD: &str = r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/>
  <Skills activeSkillSet="1"><SkillSet id="1">
    <Skill enabled="true" mainActiveSkill="2">
      <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" skillPart="1"/>
      <Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>
    </Skill>
    <Skill enabled="true" mainActiveSkill="2" slot="Weapon 1 Swap" source="Item:10:Skull Call">
      <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" skillPart="3"/>
      <Gem skillId="GrantedExtra" nameSpec="Granted Extra" level="14" skillPart="2"/>
    </Skill>
  </SkillSet></Skills></PathOfBuilding2>"#;

fn adopt(xml: &str, target: bool) -> Result<BuildDocument, String> {
    let bundle = multi_skill_data()?;
    let mut doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    if target {
        apply_adopted_group_target(&mut doc, &bundle);
    }
    Ok(with_adopted_legacy_groups(&doc, &bundle)
        .ok_or("no group adopted")?
        .doc)
}

#[test]
fn default_adoption_keeps_the_legacy_group_selection() -> Result<(), String> {
    let adopted = adopt(SELECTION_BUILD, false)?;
    let group = &adopted.skill_sets[0].groups[0];
    assert_eq!(adopted.meta.main_socket_group, 1);
    assert_eq!(group.main_active_skill, 2);
    assert_eq!(group.gems[0].skill_part, Some(1));
    assert_eq!(group.gems[2].skill_id.as_deref(), Some("GrantedExtra"));

    // A gem that the user turned off stays off.
    let disabled = SELECTION_BUILD.replacen(
        r#"nameSpec="Legacy Extra" level="14""#,
        r#"nameSpec="Legacy Extra" level="14" enabled="false""#,
        1,
    );
    let disabled = adopt(&disabled, false)?;
    let group = &disabled.skill_sets[0].groups[0];
    assert!(!group.gems[1].enabled);
    assert_eq!(group.main_active_skill, 2);
    Ok(())
}

#[test]
fn calcs_target_on_the_granted_group_selects_its_skill_on_the_legacy_group() -> Result<(), String> {
    let adopted = adopt(SELECTION_BUILD, true)?;
    let group = &adopted.skill_sets[0].groups[0];
    // GrantedExtra goes after LegacyExtra, so active skill 2 of the granted group becomes 3.
    assert_eq!(adopted.meta.main_socket_group, 1);
    assert_eq!(group.main_active_skill, 3);
    assert_eq!(group.gems[2].skill_part, Some(2));

    // A target on the first active skill keeps the skill part of the granted group.
    let first = adopt(
        &SELECTION_BUILD.replacen(
            r#"mainActiveSkill="2" slot"#,
            r#"mainActiveSkill="1" slot"#,
            1,
        ),
        true,
    )?;
    let group = &first.skill_sets[0].groups[0];
    assert_eq!(group.main_active_skill, 1);
    assert_eq!(group.gems[0].skill_part, Some(3));

    // A target that selects a gem that the legacy group turned off turns it on.
    let disabled = SELECTION_BUILD
        .replacen(
            r#"mainActiveSkill="2" slot"#,
            r#"mainActiveSkill="1" slot"#,
            1,
        )
        .replacen(r#"skillPart="1""#, r#"skillPart="1" enabled="false""#, 1);
    let disabled = adopt(&disabled, true)?;
    assert!(disabled.skill_sets[0].groups[0].gems[0].enabled);

    // A target on another group changes nothing.
    let legacy_main =
        SELECTION_BUILD.replacen(r#"mainSocketGroup="2""#, r#"mainSocketGroup="1""#, 1);
    assert_eq!(adopt(&legacy_main, true)?, adopt(&legacy_main, false)?);
    Ok(())
}

#[test]
fn calcs_target_turns_on_a_disabled_non_first_legacy_gem() -> Result<(), String> {
    // The legacy group has a disabled copy of GrantedExtra, which the merge does not enable.
    let xml = SELECTION_BUILD.replacen(
        r#"<Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>"#,
        r#"<Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>
      <Gem skillId="GrantedExtra" nameSpec="Granted Extra" level="14" enabled="false"/>"#,
        1,
    );
    let kept = adopt(&xml, false)?;
    let group = &kept.skill_sets[0].groups[0];
    assert_eq!(group.gems.len(), 3);
    assert_eq!(group.gems[2].skill_id.as_deref(), Some("GrantedExtra"));
    assert!(!group.gems[2].enabled);
    assert_eq!(group.main_active_skill, 2);

    let targeted = adopt(&xml, true)?;
    let group = &targeted.skill_sets[0].groups[0];
    assert_eq!(group.gems.len(), 3);
    assert!(group.gems[2].enabled);
    assert_eq!(group.gems[2].skill_part, Some(2));
    assert_eq!(group.main_active_skill, 3);
    Ok(())
}

#[test]
fn granted_gem_matches_by_gem_id_skill_id_or_name_like_upstream() -> Result<(), String> {
    // The legacy copy of GrantedExtra has the gem ID only, and the granted gem has both IDs.
    let mixed = SELECTION_BUILD
        .replacen(
            r#"<Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>"#,
            r#"<Gem gemId="Metadata/GrantedExtra" nameSpec="Granted Extra" level="14"/>"#,
            1,
        )
        .replacen(
            r#"<Gem skillId="GrantedExtra""#,
            r#"<Gem gemId="Metadata/GrantedExtra" skillId="GrantedExtra""#,
            1,
        );
    let adopted = adopt(&mixed, false)?;
    assert_eq!(adopted.skill_sets[0].groups[0].gems.len(), 2);

    // Without IDs on the granted gem, the name decides.
    let by_name = SELECTION_BUILD
        .replacen(
            r#"<Gem skillId="LegacyExtra" nameSpec="Legacy Extra""#,
            r#"<Gem skillId="LegacyExtra" nameSpec="Granted Extra""#,
            1,
        )
        .replacen(r#"<Gem skillId="GrantedExtra" "#, "<Gem ", 1);
    assert_eq!(
        adopt(&by_name, false)?.skill_sets[0].groups[0].gems.len(),
        2
    );

    // A different skill ID with the same gem ID absent is another gem.
    let other = SELECTION_BUILD.replacen(
        r#"nameSpec="Legacy Extra""#,
        r#"nameSpec="Granted Extra""#,
        1,
    );
    assert_eq!(adopt(&other, false)?.skill_sets[0].groups[0].gems.len(), 3);
    Ok(())
}
