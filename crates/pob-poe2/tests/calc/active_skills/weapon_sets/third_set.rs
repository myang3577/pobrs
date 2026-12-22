//! Third weapon set gating, reconciliation, passives, jewels, and Full DPS.

use crate::calculate_build;
use pob_core::build_xml::{BuildDocument, SkillWeaponSets};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcResult, GroupWeaponSets};
use serde_json::json;

use super::{SET_2_PASSIVE, attack, group, group_weapon_sets, hit_dps_factors, tree_node};
use crate::common::builders::{num, weapon_base};
use crate::common::standard_constants;

struct ThirdSetFixture {
    tree: PassiveTreeData,
    data: GameDataBundle,
    constants: Poe2Constants,
}

impl ThirdSetFixture {
    fn new() -> Result<Self, String> {
        let err = |e: serde_json::Error| e.to_string();
        let tree: PassiveTreeData = serde_json::from_value(json!({
            "mastery_effects": {}, "game": "poe2", "tree_version": "1_0", "upstream_commit": "t",
            "groups": [],
            "nodes": [
                tree_node(1, &[]),
                tree_node(SET_2_PASSIVE, &["+10 to Dexterity"]),
                tree_node(7, &["+15 to Intelligence"]),
                tree_node(8, &["Gain an additional Weapon Set\nSelect 1 free Weapon Mastery for each Weapon Set"])
            ],
            "classes": [{ "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
                          "base_str": 7, "base_dex": 7, "base_int": 15 }]
        }))
        .map_err(err)?;
        let data: GameDataBundle =
            serde_json::from_value(pob_fixtures::complete_game_data(json!({
                "game": "poe2", "upstream_commit": "t",
                "bases": [
                    weapon_base("Mace", "One Hand Mace", 10.0, 5.0, 1.0, None),
                    weapon_base("Bow", "Bow", 10.0, 5.0, 4.0, None),
                    weapon_base("Sword", "One Hand Sword", 10.0, 5.0, 2.0, None),
                    {
                        "implicit_mod_types": [], "name": "Ruby", "item_type": "Jewel",
                        "sub_type": "Ruby", "tags": ["jewel"], "req_level": 0,
                        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
                        "granted_skills_have_no_reservation": false
                    }
                ],
                "skills": [
                    attack("Any", &[]), attack("Smash", &["One Hand Mace"]),
                    attack("Shot", &["Bow"]), attack("Slash", &["One Hand Sword"]),
                    attack("Granted3", &[])
                ]
            })))
            .map_err(err)?;
        Ok(Self {
            tree,
            data,
            constants: standard_constants()?,
        })
    }

    fn weapon_sets(&self, doc: &BuildDocument) -> Result<Vec<GroupWeaponSets>, String> {
        group_weapon_sets(doc, (&self.tree, &self.data, &self.constants))
    }

    fn calculate(&self, doc: &BuildDocument) -> Result<CalcResult, String> {
        calculate_build(doc, &self.tree, &self.data, &self.constants).map_err(|e| e.to_string())
    }
}

fn third_set_doc(nodes: &str, main_group: u32, groups: &str) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="{main_group}"/>
        <Tree activeSpec="1"><Spec classId="7" nodes="{nodes}">
          <WeaponSet2 nodes="{SET_2_PASSIVE}"/><WeaponSet3 nodes="7"/>
        </Spec></Tree>
        <Items activeItemSet="1">
          <Item id="1">Rarity: NORMAL
Mace</Item>
          <Item id="2">Rarity: NORMAL
Bow</Item>
          <Item id="3">Rarity: RARE
Third Blade
Sword
Sockets: J
Grants Skill: Level 1 Granted3</Item>
          <Item id="4">Rarity: RARE
Set3 Jewel
Ruby
+25 to Strength</Item>
          <ItemSet id="1" weaponSet="1">
            <Slot name="Weapon 1" itemId="1"/>
            <Slot name="Weapon 1 Swap" itemId="2"/>
            <Slot name="Weapon 1 Set 3" itemId="3"/>
            <Slot name="Weapon 1 Set 3 Jewel Socket 1" itemId="4"/>
          </ItemSet>
        </Items>
        <Skills>{groups}</Skills></PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

/// Port of upstream `TestSkills_spec.lua` third weapon set cases: gating on
/// `"Gain an additional Weapon Set"` (including multiline passive node text like `Manifold
/// Master`), set 3 passives, set 3 socketed jewels, skill reconciliation, and 3-set Full DPS.
#[test]
fn third_weapon_set_gating_passives_jewels_and_full_dps() -> Result<(), String> {
    let fixture = ThirdSetFixture::new()?;
    let groups = [
        group("Smash", ""),
        group("Shot", ""),
        group("Slash", ""),
        group("Any", r#"set1="false" set2="false" set3="true""#),
    ]
    .concat();

    // Without node 8 ("Gain an additional Weapon Set"), only 2 weapon sets are active.
    let without = third_set_doc("1,6,7", 1, &groups)?;
    assert_eq!(fixture.weapon_sets(&without)?[0].count, 2);
    let res_without = fixture.calculate(&without)?;
    assert_eq!(res_without.weapon_set, 1);
    assert_ne!(res_without.output.flag("AdditionalWeaponSet"), Some(true));
    assert!(
        res_without
            .output
            .full_dps_skills
            .iter()
            .find(|row| row.skill_name == "Slash")
            .is_none_or(|row| row.hit_dps == 0.0)
    );

    // With node 8 allocated, set 3 unlocks: Slash reconciles to Set 3 and activates set 3
    // passives (+15 Int) and set 3 socketed jewel (+25 Str). Loading with set 1 active must
    // not widen a group restricted to set 3.
    let with_slash_main = third_set_doc("1,6,7,8", 3, &groups)?;
    let sets_with = fixture.weapon_sets(&with_slash_main)?;
    assert_eq!(sets_with[2].count, 3);
    assert_eq!(sets_with[2].sets, SkillWeaponSets::only(3));
    assert_eq!(sets_with[2].valid, [false, false, true]);
    assert_eq!(sets_with[3].sets, SkillWeaponSets::only(3));
    let res_set3 = fixture.calculate(&with_slash_main)?;
    assert_eq!(res_set3.weapon_set, 3);
    assert_eq!(res_set3.output.flag("AdditionalWeaponSet"), Some(true));
    assert_eq!(num(&res_set3.output, "Speed")?, 2.0);
    assert_eq!(num(&res_set3.output, "Int")?, 30.0);
    assert_eq!(
        num(&res_set3.output, "Str")?,
        num(&res_without.output, "Str")? + 25.0
    );

    // Full DPS with set 1 active evaluates set 1, set 2, and set 3 skills in their own sets.
    let full_groups = [group("Smash", ""), group("Shot", ""), group("Slash", "")].concat();
    let res_full = fixture.calculate(&third_set_doc("1,6,7,8", 1, &full_groups)?)?;
    assert_eq!(res_full.weapon_set, 1);
    assert_eq!(hit_dps_factors(&res_full.output), [1.0, 4.0, 2.0]);
    Ok(())
}

#[test]
fn set3_only_main_group_without_additional_weapon_set_never_equips_set3_gear() -> Result<(), String>
{
    let fixture = ThirdSetFixture::new()?;
    let set3_only = |skill: &str, enabled: bool| {
        format!(
            r#"<Skill enabled="{enabled}" set1="false" set2="false" set3="true">
               <Gem nameSpec="{skill}" skillId="{skill}" level="1" enabled="true"/></Skill>"#
        )
    };
    // Enabled main group restricted to Set 3 reconciles to Set 1 when only 2 sets are available.
    let enabled_doc = third_set_doc("1,6,7", 1, &set3_only("Slash", true))?;
    let enabled_sets = fixture.weapon_sets(&enabled_doc)?;
    assert_eq!(enabled_sets[0].count, 2);
    assert_eq!(enabled_sets[0].sets, SkillWeaponSets::ALL);
    let enabled_res = fixture.calculate(&enabled_doc)?;
    assert_eq!(enabled_res.weapon_set, 1);
    assert_eq!(enabled_res.output.number("TotalDPS"), None);
    assert_eq!(num(&enabled_res.output, "Str")?, 7.0);
    assert_eq!(num(&enabled_res.output, "Int")?, 15.0);

    // Enabled main group usable in Set 1 also reconciles to Set 1 instead of using Set 3 gear.
    let any_doc = third_set_doc("1,6,7", 1, &set3_only("Any", true))?;
    assert_eq!(fixture.weapon_sets(&any_doc)?[0].sets, SkillWeaponSets::ALL);
    let any_res = fixture.calculate(&any_doc)?;
    assert_eq!(any_res.weapon_set, 1);
    assert_eq!(num(&any_res.output, "Speed")?, 1.0);
    assert_eq!(num(&any_res.output, "Str")?, 7.0);
    assert_eq!(num(&any_res.output, "Int")?, 15.0);

    // Disabled main group keeps its stored Set 3 choice, but Set 3 gear and jewels stay unequipped.
    let disabled_doc = third_set_doc("1,6,7", 1, &set3_only("Slash", false))?;
    let disabled_sets = fixture.weapon_sets(&disabled_doc)?;
    assert_eq!(disabled_sets[0].count, 2);
    assert_eq!(disabled_sets[0].sets, SkillWeaponSets::only(3));
    let disabled_res = fixture.calculate(&disabled_doc)?;
    assert_eq!(disabled_res.weapon_set, 3);
    assert_eq!(disabled_res.output.number("TotalDPS"), None);
    assert_eq!(num(&disabled_res.output, "Str")?, 7.0);
    Ok(())
}

/// The client `base_number_of_weapon_sets` unlocks the slots of set 3 without the passive that
/// gives an additional weapon set.
#[test]
fn three_base_weapon_sets_equip_set3_gear() -> Result<(), String> {
    let doc = third_set_doc("1,6,7", 1, &group("Slash", ""))?;
    let mut fixture = ThirdSetFixture::new()?;
    assert_eq!(fixture.calculate(&doc)?.weapon_set, 1);

    fixture.constants.character.base_number_of_weapon_sets = 3;
    let result = fixture.calculate(&doc)?;
    assert_eq!(result.weapon_set, 3);
    assert_eq!(num(&result.output, "Speed")?, 2.0);
    // The jewel in the set 3 weapon counts too.
    assert_eq!(num(&result.output, "Str")?, 32.0);
    Ok(())
}
