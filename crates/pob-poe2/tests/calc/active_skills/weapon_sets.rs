//! The weapon set of each skill group.

use pob_core::build_xml::{BuildDocument, SkillWeaponSets};
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{
    CalcOutput, FixedWeaponSets, GroupWeaponSets, Poe2GameData, calculate_build, calculate_request,
    skill_group_weapon_sets,
};
use serde_json::{Value, json};

use super::skill_data;
use crate::common::builders::{num, weapon_base};
use crate::common::{skill_def, standard_constants};

/// Passive that weapon set 2 allocates.
const SET_2_PASSIVE: u32 = 6;

/// A mace in weapon set 1 and a bow with four times its attack rate in weapon set 2.
const MACE_AND_BOW: &str =
    r#"<Slot name="Weapon 1" itemId="1"/><Slot name="Weapon 1 Swap" itemId="2"/>"#;
const MACE: &str = r#"<Slot name="Weapon 1" itemId="1"/>"#;

struct Fixture {
    doc: BuildDocument,
    tree: PassiveTreeData,
    data: GameDataBundle,
    constants: Poe2Constants,
}

fn tree_node(id: u32, stats: &[&str]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id,
        "name": format!("N{id}"), "kind": "normal", "stats": stats,
        "in_edges": [], "out_edges": [], "grant_passive_points": 0
    })
}

impl Fixture {
    /// A build with `groups` as its `<Skill>` elements.
    fn new(slots: &str, main_group: u32, groups: &str) -> Result<Self, String> {
        let err = |e: serde_json::Error| e.to_string();
        let tree = json!({
            "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
            "groups": [], "nodes": [tree_node(1, &[]), tree_node(SET_2_PASSIVE, &["+10 to Dexterity"])],
            "classes": [{ "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
                          "base_str": 7, "base_dex": 7, "base_int": 15 }]
        });
        let data = pob_fixtures::complete_game_data(json!({
            "game": "poe2", "upstream_commit": "t",
            "bases": [
                weapon_base("Mace", "One Hand Mace", 10.0, 5.0, 1.0, None),
                weapon_base("Bow", "Bow", 10.0, 5.0, 4.0, None)
            ],
            "skills": [
                attack("Any", &[]), attack("Smash", &["One Hand Mace"]),
                attack("Shot", &["Bow"]), attack("Slash", &["One Hand Sword"]),
                attack("Granted1", &[]), attack("Granted2", &[]),
                buff("Banner", &[]),
                buff("Guard", &[skill_data("reservesInAllWeaponSets", &json!(true))])
            ]
        }));
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="{main_group}"/>
            <Tree activeSpec="1"><Spec classId="7" nodes="{SET_2_PASSIVE}"><WeaponSet2 nodes="{SET_2_PASSIVE}"/></Spec></Tree>
            <Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Mace</Item><Item id="2">Rarity: NORMAL
Bow</Item>{slots}</Items>
            <Skills>{groups}</Skills>
            <Config activeConfigSet="1"><ConfigSet id="1">{SPIRIT}</ConfigSet></Config></PathOfBuilding2>"#
        );
        Ok(Self {
            doc: BuildDocument::parse(&xml).map_err(|e| e.to_string())?,
            tree: serde_json::from_value(tree).map_err(err)?,
            data: serde_json::from_value(data).map_err(err)?,
            constants: standard_constants()?,
        })
    }

    fn calculate(&self) -> CalcOutput {
        calculate_build(&self.doc, &self.tree, &self.data, &self.constants).output
    }

    fn weapon_sets(&self) -> Vec<GroupWeaponSets> {
        let game = Poe2GameData {
            tree: &self.tree,
            data: &self.data,
            constants: &self.constants,
            conquest_source: None,
        };
        skill_group_weapon_sets(&self.doc, game)
    }
}

const SPIRIT: &str = r#"<CustomModifierBlock title="Mods">+100 to Spirit</CustomModifierBlock>"#;

fn attack(id: &str, weapon_types: &[&str]) -> Value {
    let types = ["Attack", "Melee"];
    let mut skill = skill_def(id, Some(1.0), &types, &["attack", "melee"], &json!([]));
    skill["weapon_types"] = json!(weapon_types);
    skill
}

/// A buff that reserves 30 Spirit.
fn buff(id: &str, base_mods: &[Value]) -> Value {
    let types = ["Buff", "HasReservation", "Persistent"];
    let mut skill = skill_def(id, Some(1.0), &types, &[], &json!([]));
    skill["levels"][0]["reservation"] = json!({ "spiritReservationFlat": 30.0 });
    skill["stat_sets"][0]["base_mods"] = json!(base_mods);
    skill
}

fn item_set(second: bool, slots: &str) -> String {
    format!(r#"<ItemSet id="1" useSecondWeaponSet="{second}">{slots}</ItemSet>"#)
}

/// A group with the skill `id` that counts in Full DPS.
fn group(id: &str, attributes: &str) -> String {
    format!(
        r#"<Skill enabled="true" includeInFullDPS="true" {attributes}><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/></Skill>"#
    )
}

const SET_1: &str = r#"set1="true" set2="false""#;
const SET_2: &str = r#"set1="false" set2="true""#;
const BOTH: &str = r#"set1="true" set2="true""#;

fn calculate(second: bool, main_group: u32, groups: &[String]) -> Result<CalcOutput, String> {
    let set = item_set(second, MACE_AND_BOW);
    Ok(Fixture::new(&set, main_group, &groups.concat())?.calculate())
}

/// Hit DPS of the skills in Full DPS, as a factor of the one of the first skill.
fn hit_dps_factors(out: &CalcOutput) -> Vec<f64> {
    let rows = &out.full_dps_skills;
    rows.iter()
        .map(|row| (row.hit_dps / rows[0].hit_dps * 1e6).round() / 1e6)
        .collect()
}

#[test]
fn each_group_attacks_with_the_weapons_of_its_set() -> Result<(), String> {
    let groups = [group("Any", SET_1), group("Any", SET_2), group("Any", BOTH)];
    let first = calculate(false, 1, &groups)?;
    assert_eq!(hit_dps_factors(&first), [1.0, 4.0, 1.0]);
    let swapped = calculate(true, 1, &groups)?;
    assert_eq!(hit_dps_factors(&swapped), [1.0, 4.0, 4.0]);
    Ok(())
}

#[test]
fn main_group_selects_the_weapons_and_passives_of_its_set() -> Result<(), String> {
    let groups = [group("Any", SET_1), group("Any", SET_2), group("Any", BOTH)];
    let first = calculate(false, 1, &groups)?;
    let second = calculate(false, 2, &groups)?;
    assert_eq!(num(&second, "Speed")?, 4.0 * num(&first, "Speed")?);
    assert_eq!(num(&second, "Dex")?, num(&first, "Dex")? + 10.0);
    // A group of both sets keeps the set of the items.
    assert_eq!(hit_dps_factors(&second), [1.0, 4.0, 1.0]);
    let both = calculate(true, 3, &groups)?;
    assert_eq!(num(&both, "Speed")?, num(&second, "Speed")?);
    assert_eq!(num(&both, "Dex")?, num(&second, "Dex")?);
    Ok(())
}

#[test]
fn group_uses_the_only_set_that_can_use_its_skill() -> Result<(), String> {
    for sets in ["", BOTH, SET_1, SET_2] {
        let groups = [group("Smash", sets), group("Shot", sets)];
        for second in [false, true] {
            let out = calculate(second, 1, &groups)?;
            assert_eq!(hit_dps_factors(&out), [1.0, 4.0], "{sets} {second}");
            let shot = calculate(second, 2, &groups)?;
            assert_eq!(num(&shot, "Speed")?, 4.0, "{sets} {second}");
        }
    }
    Ok(())
}

#[test]
fn skill_that_no_set_can_use_deals_no_damage() -> Result<(), String> {
    let out = calculate(false, 1, &[group("Smash", ""), group("Slash", SET_2)])?;
    assert_eq!(hit_dps_factors(&out), [1.0, 0.0]);
    Ok(())
}

#[test]
fn skill_reserves_spirit_only_in_its_weapon_set() -> Result<(), String> {
    let reserved = |skill: &str, sets: &str| -> Result<f64, String> {
        let groups = [group("Smash", SET_1), group(skill, sets)];
        num(&calculate(false, 1, &groups)?, "SpiritReserved")
    };
    assert_eq!(reserved("Banner", SET_1)?, 30.0);
    assert_eq!(reserved("Banner", BOTH)?, 30.0);
    assert_eq!(reserved("Banner", SET_2)?, 0.0);
    // `reservesInAllWeaponSets` reserves in both sets, whatever the group chooses.
    assert_eq!(reserved("Guard", SET_2)?, 30.0);
    let groups = [group("Shot", SET_2), group("Guard", SET_1)];
    assert_eq!(num(&calculate(false, 1, &groups)?, "SpiritReserved")?, 30.0);
    Ok(())
}

fn status(
    sets: SkillWeaponSets,
    valid: [bool; 3],
    fixed: Option<FixedWeaponSets>,
) -> GroupWeaponSets {
    GroupWeaponSets {
        sets,
        count: 2,
        valid,
        fixed,
    }
}

#[test]
fn weapon_sets_of_a_group_show_which_set_can_use_its_skill() -> Result<(), String> {
    use FixedWeaponSets::{DefaultAttack, Item, ReservesInAllSets};
    let all_sets = SkillWeaponSets::ALL;
    let set1 = SkillWeaponSets::only(1);
    let set2 = SkillWeaponSets::only(2);
    let groups = [
        group("Any", ""),
        group("Any", SET_2),
        group("Any", r#"set1="false" set2="false""#),
        group("Smash", SET_2),
        group("Shot", ""),
        group("Slash", SET_1),
        group("Guard", SET_1),
        group("Granted1", r#"source="Item:1:Mace" slot="Weapon 1""#),
        group("Granted2", r#"source="Item:2:Bow" slot="Weapon 1 Swap""#),
        group("Any", r#"source="Default Attack" slot="Weapon 1 Swap""#),
        // The slot of a skill that no item grants does not fix the set.
        group("Any", r#"slot="Weapon 1 Swap""#),
    ];
    let set = item_set(false, MACE_AND_BOW);
    let actual = Fixture::new(&set, 1, &groups.concat())?.weapon_sets();
    let all = [true, true, true];
    assert_eq!(actual[0], status(all_sets, all, None));
    assert_eq!(actual[1], status(set2, all, None));
    assert_eq!(actual[2], status(all_sets, all, None));
    assert_eq!(actual[3], status(set1, [true, false, true], None));
    // `Shot` starts with all three sets enabled; with 2 sets available, set 3 is untouched.
    assert_eq!(
        actual[4],
        status(
            SkillWeaponSets::from_flags(false, true, true),
            [false, true, true],
            None,
        )
    );
    // `Slash` was saved with `set1="true" set2="false"` (`set3=false`); with neither available set
    // valid, both available sets are enabled and set 3 stays false.
    assert_eq!(
        actual[5],
        status(
            SkillWeaponSets::from_flags(true, true, false),
            [false, false, true],
            None,
        )
    );
    assert_eq!(actual[6], status(all_sets, all, Some(ReservesInAllSets)));
    assert_eq!(
        actual[9],
        status(set2, [false, true, false], Some(DefaultAttack))
    );
    assert_eq!(actual[10], status(all_sets, all, None));
    let granted = [
        (7, set1, [true, false, false]),
        (8, set2, [false, true, false]),
    ];
    for (index, sets, valid) in granted {
        assert_eq!(actual[index], status(sets, valid, Some(Item)));
    }
    Ok(())
}

#[test]
fn unarmed_skill_uses_an_empty_weapon_set() -> Result<(), String> {
    let mut fixture = Fixture::new(
        &item_set(false, MACE),
        1,
        &[group("Smash", ""), group("Shot", "")].concat(),
    )?;
    let shot = fixture.data.skills.iter_mut().find(|s| s.id == "Shot");
    shot.ok_or("no skill")?.weapon_types = vec!["None".to_owned()];
    let sets = fixture.weapon_sets()[1].sets;
    assert!(!sets.set1 && sets.set2);
    let rows = fixture.calculate().full_dps_skills;
    assert!(rows.iter().all(|row| row.hit_dps > 0.0), "{rows:?}");
    Ok(())
}

/// Upstream chooses the weapon sets of the groups with their main choices, and then calculates
/// the skill of the Calcs tab with these sets (`CalcsTab.lua:509-516`).
#[test]
fn calcs_tab_skill_uses_the_weapon_set_of_the_main_skill_of_its_group() -> Result<(), String> {
    let calculate = |main: u32, calcs: u32| -> Result<CalcOutput, String> {
        let group = format!(
            r#"<Skill enabled="true" mainActiveSkill="{main}" mainActiveSkillCalcs="{calcs}">
            <Gem nameSpec="Any" skillId="Any" level="1" enabled="true"/>
            <Gem nameSpec="Shot" skillId="Shot" level="1" enabled="true"/></Skill>"#
        );
        let fixture = Fixture::new(&item_set(false, MACE_AND_BOW), 1, &group)?;
        let game = Poe2GameData {
            tree: &fixture.tree,
            data: &fixture.data,
            constants: &fixture.constants,
            conquest_source: None,
        };
        let request = CalcRequest {
            purpose: CalcPurpose::Calcs,
            calcs_group: Some(0),
            ..CalcRequest::default()
        };
        Ok(calculate_request(&fixture.doc, &game, &request).output)
    };
    // The bow of set 2 is the only weapon that the main skill Shot can use.
    let shot = calculate(2, 2)?;
    assert_eq!(num(&shot, "Speed")?, 4.0);
    assert_eq!(num(&shot, "Dex")?, 17.0);
    // The main skill Any can use both sets, so the group keeps the mace of set 1, which Shot
    // cannot use.
    let any = calculate(1, 2)?;
    assert_eq!(any.number("Speed"), None);
    assert_eq!(num(&any, "Dex")?, 7.0);
    Ok(())
}

fn third_set_data() -> Result<(PassiveTreeData, GameDataBundle, Poe2Constants), String> {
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
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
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
    Ok((tree, data, standard_constants()?))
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
    let (tree, data, constants) = third_set_data()?;
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        conquest_source: None,
    };
    let groups = [
        group("Smash", ""),
        group("Shot", ""),
        group("Slash", ""),
        group("Any", r#"set1="false" set2="false" set3="true""#),
    ]
    .concat();

    // Without node 8 ("Gain an additional Weapon Set"), only 2 weapon sets are active.
    let without = third_set_doc("1,6,7", 1, &groups)?;
    assert_eq!(skill_group_weapon_sets(&without, game)[0].count, 2);
    let res_without = calculate_build(&without, &tree, &data, &constants);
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
    let sets_with = skill_group_weapon_sets(&with_slash_main, game);
    assert_eq!(sets_with[2].count, 3);
    assert_eq!(sets_with[2].sets, SkillWeaponSets::only(3));
    assert_eq!(sets_with[2].valid, [false, false, true]);
    assert_eq!(sets_with[3].sets, SkillWeaponSets::only(3));
    let res_set3 = calculate_build(&with_slash_main, &tree, &data, &constants);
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
    let res_full = calculate_build(
        &third_set_doc("1,6,7,8", 1, &full_groups)?,
        &tree,
        &data,
        &constants,
    );
    assert_eq!(res_full.weapon_set, 1);
    assert_eq!(hit_dps_factors(&res_full.output), [1.0, 4.0, 2.0]);
    Ok(())
}
