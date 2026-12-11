//! Tests for the socket groups of the skills that items grant.

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_core::mod_db::{Mod, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::{apply_adopted_group_target, with_item_groups, with_usable_item_levels};
use crate::calc::setup::Env;

const BUILD: &str = r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/><Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="7"/>
        <Gem skillId="SupportA" nameSpec="Support A" level="1"/></Skill>
      <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Skull Call">
        <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="0"/></Skill>
      <Skill enabled="true"><Gem skillId="Other" nameSpec="Other" level="14"/></Skill>
    </SkillSet></Skills></PathOfBuilding2>"#;

/// Parses `xml` with an item that grants the sigil at `level`.
fn parse_with_level(xml: &str, level: u32) -> Result<BuildDocument, String> {
    let items = format!(
        r#"<Items activeItemSet="1"><Item id="10">Rarity: NORMAL
Chiming Staff
Grants Skill: Level {level} Sigil</Item>
        <ItemSet id="1"><Slot name="Weapon 1 Swap" itemId="10"/></ItemSet></Items></PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml.replace("</PathOfBuilding2>", &items)).map_err(|e| e.to_string())
}

fn parse(xml: &str) -> Result<BuildDocument, String> {
    parse_with_level(xml, 14)
}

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

fn sigil_gem() -> serde_json::Value {
    serde_json::json!({
        "id": "SkillGemSigil", "name": "Sigil", "granted_effect_id": "SigilOfPowerPlayer",
        "secondary_granted_effect_id": null, "additional_granted_effect_ids": [],
        "tags": [], "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_support": false
    })
}

/// Game data with one skill that defines levels 1 to `highest`.
fn data(highest: u32) -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [sigil_gem()], "bases": [],
        "skills": [skill_entry("SigilOfPowerPlayer", "Sigil", highest)]
    })))
    .map_err(|e| e.to_string())
}

#[test]
fn plain_group_with_the_granted_skill_takes_the_item_slot() -> Result<(), String> {
    let doc = parse(BUILD)?;
    let adopted = with_item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.doc.skill_sets[0].groups;
    assert_eq!(groups[0].slot.as_deref(), Some("Weapon 1 Swap"));
    assert_eq!(groups[0].source.as_deref(), Some("Item:10:"));
    assert_eq!(groups[0].gems.len(), 2);
    assert_eq!(groups[0].gems[0].quality, Some(0));
    assert_eq!(groups.len(), 2);
    assert!(groups[1].slot.is_none());
    assert_eq!(adopted.map_group_index(0), Some((0, false)));
    assert_eq!(adopted.map_group_index(1), Some((0, true)));
    assert_eq!(adopted.map_group_index(2), Some((1, false)));
    Ok(())
}

#[test]
fn granted_group_adopts_only_the_first_matching_plain_group() -> Result<(), String> {
    let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1">
        <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Staff">
            <Gem skillId="SigilOfPowerPlayer" level="14"/>
        </Skill>
        <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
            <Gem skillId="SupportA" level="1"/></Skill>
        <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
            <Gem skillId="SupportB" level="1"/></Skill>
    </SkillSet></Skills></PathOfBuilding2>"#;
    let doc = parse(xml)?;
    let adopted = with_item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(adopted.map_group_index(0), Some((0, true)));
    assert_eq!(adopted.map_group_index(1), Some((0, false)));
    assert_eq!(adopted.map_group_index(2), Some((1, false)));
    assert_eq!(groups[0].gems[1].skill_id.as_deref(), Some("SupportA"));
    assert_eq!(groups[1].gems[1].skill_id.as_deref(), Some("SupportB"));

    let mut rows = [0, 1]
        .map(|index| FullDpsSkillRow::new(index, "Sigil", "Sigil", 1.0))
        .to_vec();
    adopted.align_full_dps_rows(&mut rows);
    let indices: Vec<_> = rows.iter().map(|row| row.group_index).collect();
    assert_eq!(indices, [1, 2]);
    Ok(())
}

#[test]
fn adopted_group_replaces_the_merged_granted_group_as_main_group() -> Result<(), String> {
    let doc = parse(BUILD)?;
    assert_eq!(doc.meta.main_socket_group, 2);
    let adopted = with_item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(adopted.doc.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn removed_granted_group_shifts_a_later_main_group() -> Result<(), String> {
    let xml = BUILD
        .replace("mainSocketGroup=\"2\"", "mainSocketGroup=\"3\"")
        .replace("</SkillSet>", "<Skill enabled=\"true\"/></SkillSet>");
    let doc = parse(&xml)?;
    let adopted = with_item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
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
    let doc = parse(&xml)?;
    let adopted = with_item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(
        adopted.doc.skill_sets[0].groups[0].slot.as_deref(),
        Some("Weapon 1 Swap")
    );
    Ok(())
}

#[test]
fn granted_level_above_the_skill_levels_matches_the_normalized_level() -> Result<(), String> {
    let xml = BUILD.replace("level=\"14\" quality=\"0\"", "level=\"21\" quality=\"0\"");
    let doc = parse_with_level(&xml, 21)?;
    assert!(with_item_groups(&doc, &data(14)?).is_some());
    Ok(())
}

#[test]
fn groups_with_another_level_are_not_adopted() -> Result<(), String> {
    let xml = BUILD.replacen(
        "level=\"14\" quality=\"7\"",
        "level=\"13\" quality=\"7\"",
        1,
    );
    let doc = parse(&xml)?;
    let groups = with_item_groups(&doc, &data(20)?);
    let merged = groups.is_some_and(|groups| groups.map_group_index(1) != Some((1, false)));
    assert!(!merged);
    Ok(())
}

fn multi_skill_data() -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [sigil_gem()], "bases": [],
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
    let mut doc = parse(xml)?;
    if target {
        apply_adopted_group_target(&mut doc, &bundle);
    }
    Ok(with_item_groups(&doc, &bundle)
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

/// A build whose item in the slot `Weapon 1` has `line`, with the socket groups `groups`.
fn build_with_item(line: &str, groups: &str) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/>
        <Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills>
        <Items activeItemSet="1"><Item id="3">Rarity: NORMAL
Rattling Sceptre
{line}</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="3"/></ItemSet></Items>
        </PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

const PLAIN: &str = r#"<Skill enabled="true"><Gem skillId="Other" nameSpec="Other"/></Skill>"#;

#[test]
fn item_adds_a_group_for_the_skill_that_it_grants() -> Result<(), String> {
    let doc = build_with_item("Grants Skill: Level 7 Sigil", PLAIN)?;
    let granted = with_item_groups(&doc, &data(20)?).ok_or("no group")?;
    let groups = &granted.doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].slot.as_deref(), Some("Weapon 1"));
    let gem = &groups[1].gems[0];
    assert_eq!(gem.skill_id.as_deref(), Some("SigilOfPowerPlayer"));
    assert_eq!((gem.level, gem.quality), (Some(7), Some(0)));
    assert_eq!(granted.map_group_index(0), Some((0, false)));

    // The rows of the new group do not belong to a group of the build.
    let mut rows = vec![FullDpsSkillRow::new(1, "Sigil", "Sigil", 1.0)];
    granted.align_full_dps_rows(&mut rows);
    assert_eq!(rows, [] as [FullDpsSkillRow; 0]);
    Ok(())
}

#[test]
fn group_of_an_item_that_no_longer_grants_the_skill_is_removed() -> Result<(), String> {
    let stale = r#"<Skill enabled="true" slot="Weapon 1" source="Item:3:Rattling Sceptre">
        <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="7"/></Skill>"#;
    let doc = build_with_item("", &format!("{stale}{PLAIN}"))?;
    let granted = with_item_groups(&doc, &data(20)?).ok_or("no change")?;
    assert_eq!(granted.doc.skill_sets[0].groups.len(), 1);
    assert_eq!(granted.map_group_index(0), None);
    assert_eq!(granted.map_group_index(1), Some((0, false)));
    assert_eq!(granted.doc.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn item_skill_has_a_level_that_the_attributes_allow() -> Result<(), String> {
    let mut bundle = data(20)?;
    bundle.gems[0].req_int = 100;
    for level in &mut bundle.skills[0].levels {
        level.level_requirement = level.level * 2;
    }
    let doc = build_with_item("Grants Skill: Level 15 Sigil", PLAIN)?;
    let granted = with_item_groups(&doc, &bundle).ok_or("no group")?;
    let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
    let mut env = Env::new(&constants);
    env.level = 80;
    let level = |env: &Env<'_>| {
        with_usable_item_levels(&granted.doc, env, &bundle)
            .map_or(Some(15), |doc| doc.skill_sets[0].groups[1].gems[0].level)
    };
    // Level 10 of the skill needs level 20 and 38 Intelligence.
    env.db.add_mod(Mod::number("Int", ModType::Base, 38.0));
    assert_eq!(level(&env), Some(10));
    env.level = 8;
    assert_eq!(level(&env), Some(4));
    env.level = 80;
    env.db.add_mod(Mod::number("Int", ModType::Base, 100.0));
    assert_eq!(level(&env), Some(15));
    Ok(())
}

#[test]
fn gems_of_different_variants_can_have_the_same_game_id() -> Result<(), String> {
    let mut variant = sigil_gem();
    variant["id"] = "SkillGemSigilVariant".into();
    variant["name"] = "Siege Sigil".into();
    variant["granted_effect_id"] = "SiegeSigilPlayer".into();
    let data: GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
            "game": "poe2", "upstream_commit": "t", "gems": [sigil_gem(), variant], "bases": [],
            "skills": [skill_entry("SigilOfPowerPlayer", "Sigil", 1),
                skill_entry("SiegeSigilPlayer", "Siege Sigil", 1)]
        })))
        .map_err(|e| e.to_string())?;
    let gem = GemSpec {
        gem_id: Some("SkillGemSigil".to_owned()),
        skill_id: Some("SiegeSigilPlayer".to_owned()),
        ..GemSpec::default()
    };
    let name = crate::calc::skill::gem_def(&data, &gem).map(|def| def.name.as_str());
    assert_eq!(name, Some("Siege Sigil"));
    Ok(())
}
