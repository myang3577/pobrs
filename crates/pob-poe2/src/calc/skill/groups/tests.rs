//! Tests for the socket groups of the skills that items grant.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount};
use pob_core::mod_db::{Mod, ModStore, ModType};
use pob_data_gen::game_data::{GameDataBundle, SkillOrigin};

use super::{with_item_groups, with_usable_item_levels};
use crate::calc::setup::Env;

pub(super) fn item_groups(doc: &BuildDocument, data: &GameDataBundle) -> Option<BuildDocument> {
    with_item_groups(doc, data, |_| false)
}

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

pub(super) fn parse(xml: &str) -> Result<BuildDocument, String> {
    parse_with_level(xml, 14)
}

pub(super) fn skill_entry(id: &str, name: &str, highest: u32) -> serde_json::Value {
    let levels: Vec<_> = (1..=highest)
        .map(|level| {
            serde_json::json!({ "stat_interpolation": [], "level": level, "level_requirement": 1,
                "cost": {}, "reservation": {} })
        })
        .collect();
    serde_json::json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": false, "origin": "item",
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

pub(super) fn sigil_gem() -> serde_json::Value {
    serde_json::json!({
        "id": "SkillGemSigil", "name": "Sigil", "granted_effect_id": "SigilOfPowerPlayer",
        "secondary_granted_effect_id": null, "additional_granted_effect_ids": [],
        "tags": [], "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_support": false
    })
}

/// Game data with one skill that defines levels 1 to `highest`.
pub(super) fn data(highest: u32) -> Result<GameDataBundle, String> {
    data_with_skills(&[skill_entry("SigilOfPowerPlayer", "Sigil", highest)])
}

/// Game data with the sigil gem and `skills`.
fn data_with_skills(skills: &[serde_json::Value]) -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [sigil_gem()], "bases": [],
        "skills": skills
    })))
    .map_err(|e| e.to_string())
}

#[test]
fn plain_group_with_the_granted_skill_takes_the_item_slot() -> Result<(), String> {
    let doc = parse(BUILD)?;
    let adopted = item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.skill_sets[0].groups;
    assert_eq!(groups[0].slot.as_deref(), Some("Weapon 1 Swap"));
    assert_eq!(groups[0].source.as_deref(), Some("Item:10:Chiming Staff"));
    assert_eq!(groups[0].gems.len(), 2);
    assert_eq!(groups[0].gems[0].quality, Some(0));
    assert_eq!(groups.len(), 2);
    assert!(groups[1].slot.is_none());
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
    let adopted = item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    let groups = &adopted.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].gems[1].skill_id.as_deref(), Some("SupportA"));
    assert_eq!(groups[1].gems[1].skill_id.as_deref(), Some("SupportB"));
    Ok(())
}

#[test]
fn adopted_group_replaces_the_merged_granted_group_as_main_group() -> Result<(), String> {
    let doc = parse(BUILD)?;
    assert_eq!(doc.meta.main_socket_group, 2);
    let adopted = item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(adopted.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn removed_granted_group_shifts_a_later_main_group() -> Result<(), String> {
    let xml = BUILD
        .replace("mainSocketGroup=\"2\"", "mainSocketGroup=\"3\"")
        .replace("</SkillSet>", "<Skill enabled=\"true\"/></SkillSet>");
    let doc = parse(&xml)?;
    let adopted = item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(adopted.skill_sets[0].groups.len(), 3);
    assert_eq!(adopted.meta.main_socket_group, 2);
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
    let adopted = item_groups(&doc, &data(20)?).ok_or("no group adopted")?;
    assert_eq!(
        adopted.skill_sets[0].groups[0].slot.as_deref(),
        Some("Weapon 1 Swap")
    );
    Ok(())
}

#[test]
fn granted_level_above_the_skill_levels_matches_the_normalized_level() -> Result<(), String> {
    let xml = BUILD.replace("level=\"14\" quality=\"0\"", "level=\"21\" quality=\"0\"");
    let doc = parse_with_level(&xml, 21)?;
    assert!(item_groups(&doc, &data(14)?).is_some());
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
    let groups = item_groups(&doc, &data(20)?);
    assert!(
        groups.is_none_or(
            |groups| groups.skill_sets[0].groups.len() == doc.skill_sets[0].groups.len()
        )
    );
    Ok(())
}

#[test]
fn gem_of_the_user_is_not_the_skill_of_the_item() -> Result<(), String> {
    let mut bundle = data(20)?;
    bundle.skills[0].origin = SkillOrigin::Gem;
    let xml = BUILD.replacen(
        "level=\"14\" quality=\"7\"",
        "level=\"14\" quality=\"20\"",
        1,
    );
    let saved = parse(&xml)?;
    let granted = item_groups(&saved, &bundle);
    // The granted group of the build stays, and so does the group of the gem.
    let count = saved.skill_sets[0].groups.len();
    assert!(granted.is_none_or(|groups| groups.skill_sets[0].groups.len() == count));

    let doc = build_with_item(
        "Grants Skill: Level 14 Sigil",
        r#"<Skill><Gem skillId="SigilOfPowerPlayer" level="14" quality="20"/></Skill>"#,
    )?;
    let granted = item_groups(&doc, &bundle).ok_or("no group")?;
    let groups = &granted.skill_sets[0].groups;
    let qualities: Vec<_> = groups.iter().map(|group| group.gems[0].quality).collect();
    assert_eq!(qualities, [Some(20), Some(0)]);
    assert!(groups[0].source.is_none());
    Ok(())
}

pub(super) fn multi_skill_data() -> Result<GameDataBundle, String> {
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

fn adopt(xml: &str) -> Result<BuildDocument, String> {
    Ok(item_groups(&parse(xml)?, &multi_skill_data()?).ok_or("no group adopted")?)
}

#[test]
fn default_adoption_keeps_the_legacy_group_selection() -> Result<(), String> {
    let adopted = adopt(SELECTION_BUILD)?;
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
    let disabled = adopt(&disabled)?;
    let group = &disabled.skill_sets[0].groups[0];
    assert!(!group.gems[1].enabled);
    assert_eq!(group.main_active_skill, 2);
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
    let adopted = adopt(&mixed)?;
    assert_eq!(adopted.skill_sets[0].groups[0].gems.len(), 2);

    // Without IDs on the granted gem, the name decides.
    let by_name = SELECTION_BUILD
        .replacen(
            r#"<Gem skillId="LegacyExtra" nameSpec="Legacy Extra""#,
            r#"<Gem skillId="LegacyExtra" nameSpec="Granted Extra""#,
            1,
        )
        .replacen(r#"<Gem skillId="GrantedExtra" "#, "<Gem ", 1);
    assert_eq!(adopt(&by_name)?.skill_sets[0].groups[0].gems.len(), 2);

    // A different skill ID with the same gem ID absent is another gem.
    let other = SELECTION_BUILD.replacen(
        r#"nameSpec="Legacy Extra""#,
        r#"nameSpec="Granted Extra""#,
        1,
    );
    assert_eq!(adopt(&other)?.skill_sets[0].groups[0].gems.len(), 3);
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
    let granted = item_groups(&doc, &data(20)?).ok_or("no group")?;
    let groups = &granted.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].slot.as_deref(), Some("Weapon 1"));
    let gem = &groups[1].gems[0];
    assert_eq!(gem.skill_id.as_deref(), Some("SigilOfPowerPlayer"));
    assert_eq!((gem.level, gem.quality), (Some(7), Some(0)));
    Ok(())
}

#[test]
fn main_group_is_one_of_the_saved_groups() -> Result<(), String> {
    // The main group 2 is after the one saved group. Upstream selects the last saved group, not
    // the group that the item adds (`CalcSetup.lua:1083`).
    let doc = build_with_item("Grants Skill: Level 7 Sigil", PLAIN)?;
    let granted = item_groups(&doc, &data(20)?).ok_or("no group")?;
    assert_eq!(granted.skill_sets[0].groups.len(), 2);
    assert_eq!(granted.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn group_of_an_item_that_no_longer_grants_the_skill_is_removed() -> Result<(), String> {
    let stale = r#"<Skill enabled="true" slot="Weapon 1" source="Item:3:Rattling Sceptre">
        <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="7"/></Skill>"#;
    let doc = build_with_item("", &format!("{stale}{PLAIN}"))?;
    let granted = item_groups(&doc, &data(20)?).ok_or("no change")?;
    assert_eq!(granted.skill_sets[0].groups.len(), 1);
    assert_eq!(granted.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn the_number_of_a_removed_main_group_stays() -> Result<(), String> {
    let stale = r#"<Skill enabled="true" slot="Weapon 1" source="Item:3:Rattling Sceptre">
        <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="7"/></Skill>"#;
    let groups = [stale, PLAIN, stale, PLAIN, PLAIN].concat();
    let mut doc = build_with_item("", &groups)?;
    doc.meta.main_socket_group = 3;
    let granted = item_groups(&doc, &data(20)?).ok_or("no change")?;
    // Upstream follows only a kept main group, so number 3 now selects the last plain group
    // (`CalcSetup.lua:2134-2150`).
    assert_eq!(granted.skill_sets[0].groups.len(), 3);
    assert_eq!(granted.meta.main_socket_group, 3);
    Ok(())
}

#[test]
fn a_merge_before_a_stale_main_group_keeps_its_number() -> Result<(), String> {
    let legacy = r#"<Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="7"/></Skill>"#;
    let granted = r#"<Skill enabled="true" slot="Weapon 1" source="Item:3:Rattling Sceptre">
        <Gem skillId="SigilOfPowerPlayer" level="7"/></Skill>"#;
    let stale = r#"<Skill enabled="true" slot="Weapon 1" source="Item:9:Withered Wand">
        <Gem skillId="WeaponGrantedChaosboltPlayer" level="18"/></Skill>"#;
    let groups = [legacy, granted, stale].concat();
    let mut doc = build_with_item("Grants Skill: Level 7 Sigil", &groups)?;
    doc.meta.main_socket_group = 3;
    let resolved = item_groups(&doc, &data(20)?).ok_or("no change")?;
    // The plain group adopts the item group and the stale main group goes. Upstream sets the
    // number only for a kept main group, so it stays 3 (`CalcSetup.lua:2134-2150`).
    assert_eq!(resolved.skill_sets[0].groups.len(), 1);
    assert_eq!(resolved.meta.main_socket_group, 3);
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
    let granted = item_groups(&doc, &bundle).ok_or("no group")?;
    let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
    let parser = crate::mod_parser::ModParser::empty();
    let mut env = Env::new(&constants, &parser);
    env.level = 80;
    let level = |env: &Env<'_>| {
        with_usable_item_levels(&granted, env, &bundle)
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
    variant["game_id"] = "SkillGemSigil".into();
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

/// `SkillsTab:FindSkillGem` gives "Ambiguous gem name" for two socketable gems sharing a name,
/// and skips item-granted and passive-granted gems (`SkillsTab.lua:1266`).
#[test]
fn a_name_of_two_gems_has_no_gem_but_item_and_passive_copies_do_not_count() -> Result<(), String> {
    let gem_of = |name: &str, effect: &str| {
        let mut gem = sigil_gem();
        gem["id"] = format!("SkillGem{effect}").into();
        gem["name"] = name.into();
        gem["granted_effect_id"] = effect.into();
        gem
    };
    let mut socketable = skill_entry("SigilOfPowerPlayer", "Sigil", 1);
    socketable["origin"] = serde_json::json!("gem");
    let mut support_skill = skill_entry("SupportSigilPlayer", "Sigil", 1);
    support_skill["origin"] = serde_json::json!("gem");
    let mut unique = skill_entry("UniqueSigilPlayer", "Sigil", 1);
    unique["skill_types"] = serde_json::json!(["InbuiltTrigger"]);
    let mut passive = skill_entry("PassiveSigilPlayer", "Sigil", 1);
    passive["origin"] = serde_json::json!("passive");
    let skills = [socketable, support_skill, unique, passive];
    let name_of = |gems: serde_json::Value| -> Result<Option<String>, String> {
        let data: GameDataBundle =
            serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
                "game": "poe2", "upstream_commit": "t", "gems": gems, "bases": [],
                "skills": skills
            })))
            .map_err(|e| e.to_string())?;
        let gem = GemSpec {
            name_spec: "sigil".to_owned(),
            ..GemSpec::default()
        };
        let def = crate::calc::skill::gem_def(&data, &gem);
        Ok(def.map(|def| def.granted_effect_id.clone()))
    };
    let unique_copy = gem_of("Sigil", "UniqueSigilPlayer");
    let passive_copy = gem_of("Sigil", "PassiveSigilPlayer");
    let found = name_of(serde_json::json!([sigil_gem(), unique_copy, passive_copy]))?;
    assert_eq!(found.as_deref(), Some("SigilOfPowerPlayer"));
    assert_eq!(name_of(serde_json::json!([unique_copy]))?, None);
    assert_eq!(name_of(serde_json::json!([passive_copy]))?, None);
    let support = gem_of("Sigil", "SupportSigilPlayer");
    assert_eq!(name_of(serde_json::json!([sigil_gem(), support]))?, None);
    Ok(())
}

#[test]
fn a_gem_with_an_unknown_game_id_has_no_item_skill() -> Result<(), String> {
    let mut socketable = skill_entry("SigilOfPowerPlayer", "Sigil", 20);
    socketable["origin"] = serde_json::json!("gem");
    let data = data_with_skills(&[socketable, skill_entry("ItemSkillPlayer", "Item Skill", 1)])?;
    let xml = r#"<PathOfBuilding2><Build level="80"/><Skills activeSkillSet="1"><SkillSet id="1">
        <Skill enabled="true">
          <Gem gemId="Metadata/Items/Gem/SkillGemItemSkill" skillId="ItemSkillPlayer"/>
          <Gem gemId="Metadata/Items/Gem/SkillGemSigil" skillId="SigilOfPowerPlayer"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let known = crate::calc::skill::with_known_gems(&parse(xml)?, &data).ok_or("no change")?;
    let ids: Vec<_> = known.skill_sets[0].groups[0]
        .gems
        .iter()
        .map(|gem| gem.skill_id.as_deref())
        .collect();
    // Upstream reads only the game ID. A gem grants the sigil, so that game ID is the one of a
    // variant of a known gem (`SkillsTab.lua:310-331`).
    assert_eq!(ids, [None, Some("SigilOfPowerPlayer")]);
    Ok(())
}

/// A saved gem gets a level that its skill has (`calcLib.validateGemLevel`): a one-level support
/// at level 3 reads as level 1, a skill with levels 1 to 20 at level 25 as 20, and level 0 as 1.
#[test]
fn saved_gems_get_a_level_that_their_skill_has() -> Result<(), String> {
    let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1"><Skill enabled="true">
        <Gem skillId="SigilOfPowerPlayer" level="25"/><Gem skillId="SupportA" level="3"/>
        <Gem skillId="SigilOfPowerPlayer" level="0"/><Gem skillId="SigilOfPowerPlayer" level="14"/>
        <Gem skillId="Unknown" level="7"/>
    </Skill></SkillSet></Skills></PathOfBuilding2>"#;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let data = data_with_skills(&[
        skill_entry("SigilOfPowerPlayer", "Sigil", 20),
        skill_entry("SupportA", "Support A", 1),
    ])?;
    let valid = crate::calc::skill::with_valid_gem_levels(&doc, &data).ok_or("no change")?;
    let levels: Vec<Option<u32>> = valid.skill_sets[0].groups[0]
        .gems
        .iter()
        .map(|gem| gem.level)
        .collect();
    assert_eq!(levels, [Some(20), Some(1), Some(1), Some(14), Some(7)]);
    assert!(crate::calc::skill::with_valid_gem_levels(&valid, &data).is_none());
    Ok(())
}

/// Upstream `TestSkills_spec.lua`: "starts a granted army at its free count". A new group of a
/// skill with several reservations starts with the minions that reserve no Spirit, up to the
/// number that the skill asks for.
#[test]
fn a_new_granted_army_group_starts_at_its_free_minion_count() -> Result<(), String> {
    let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1"/></Skills></PathOfBuilding2>"#;
    let count = |types: &[&str], desired: f64| -> Result<_, String> {
        let mut army = skill_entry("SigilOfPowerPlayer", "Sigil", 20);
        army["skill_types"] = serde_json::json!(types);
        army["stat_sets"][0]["constant_stats"] = serde_json::json!([
            { "key": "skill_desired_initial_amount", "value": desired },
            { "key": "first_X_minions_have_0_base_spirit_reservation", "value": 2.0 }
        ]);
        let granted = item_groups(&parse(xml)?, &data_with_skills(&[army])?);
        let groups = granted.ok_or("no group granted")?.skill_sets[0]
            .groups
            .clone();
        Ok(groups[0].group_count.map(SkillCount::get))
    };
    assert_eq!(count(&["MultipleReservation"], 3.0)?, Some(2.0));
    assert_eq!(count(&["MultipleReservation"], 1.0)?, Some(1.0));
    assert_eq!(count(&[], 3.0)?, None);
    Ok(())
}
