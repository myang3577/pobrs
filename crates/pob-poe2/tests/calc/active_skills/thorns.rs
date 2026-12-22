//! The Thorns skill, which deals the thorns damage of the player.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{Poe2GameData, with_granted_groups};
use serde_json::json;

use super::spell;
use crate::common::builders::{num, weapon_base};
use crate::common::{
    BOW_ITEMS, build_inputs, eval_build, map_entry, skill_def, standard_constants,
};

const THORNS: u64 = 32;

#[test]
fn thorns_deal_thorns_damage_once_per_second() -> Result<(), String> {
    // The skill has no cast time, so one use takes one second.
    let mut thorns = skill_def("ThornsPlayer", None, &["Damage"], &["thorns"], &json!([]));
    thorns["name"] = json!("Thorns");
    let mut buff = skill_def("Plating", Some(1.0), &["Buff"], &[], &json!([]));
    let tag = json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Plating" }]);
    let set = &mut buff["stat_sets"][0];
    for (stat, name, kind, value) in [
        ("min", "PhysicalMin", "BASE", 10.0),
        ("max", "PhysicalMax", "BASE", 20.0),
        ("increased", "Damage", "INC", 100.0),
    ] {
        let mut entry = map_entry(name, kind, None, THORNS);
        entry["mods"][0]["tags"] = tag.clone();
        set["stat_map"][stat] = entry;
        set["constant_stats"]
            .as_array_mut()
            .ok_or("no stats")?
            .push(json!({ "key": stat, "value": value }));
    }
    let groups = r#"<Skill enabled="true"><Gem nameSpec="SpellTest" skillId="SpellTest" level="1" enabled="true"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Plating" skillId="Plating" level="1" enabled="true" enableGlobal1="true"/></Skill>
        <Skill enabled="true" source="Thorns" includeInFullDPS="true"><Gem nameSpec="Thorns" skillId="ThornsPlayer" level="1" enabled="true"/></Skill>"#;
    let out = eval_build(
        &json!([spell("SpellTest", &[], &[]), buff, thorns]),
        &json!([]),
        "",
        groups,
        r#"<Input name="enemyArmour" number="0"/>"#,
    )?;
    let rows: Vec<(&str, f64)> = out
        .full_dps_skills
        .iter()
        .map(|row| (row.skill_name.as_str(), row.hit_dps))
        .collect();
    // 15 average damage and 100% increased thorns damage.
    assert_eq!(rows, [("Thorns", 30.0)]);
    // The damage of the spell does not change.
    assert_eq!(out.number("PhysicalMinBase"), Some(0.0));
    Ok(())
}

/// A build with a bow, a spell group, and a saved Thorns group, but no thorns damage. `main` is
/// the number of the main group. Reduced from `pobbin_FxGea2RhOoqd` after the item with thorns
/// damage is unequipped.
fn build_without_thorns(main: u32) -> Result<(BuildDocument, Poe2Data), String> {
    let attack = |id: &str| skill_def(id, Some(1.0), &["Attack"], &["attack"], &json!([]));
    let mut thorns = skill_def("ThornsPlayer", None, &["Damage"], &["thorns"], &json!([]));
    thorns["name"] = json!("Thorns");
    let skills = json!([
        attack("MeleeUnarmedPlayer"),
        attack("MeleeBowPlayer"),
        spell("SpellTest", &[], &[]),
        thorns
    ]);
    let bases = json!([weapon_base("Short Bow", "Bow", 100.0, 5.0, 1.0, None)]);
    let groups = r#"<Skill enabled="true"><Gem nameSpec="SpellTest" skillId="SpellTest" level="1" enabled="true"/></Skill>
        <Skill enabled="true" source="Thorns"><Gem nameSpec="Thorns" skillId="ThornsPlayer" level="1" enabled="true"/></Skill>"#;
    let data = json!({ "gems": [], "bases": bases, "skills": skills });
    let (mut doc, tree, data) = build_inputs(&data, "", BOW_ITEMS, groups, "")?;
    doc.meta.main_socket_group = main;
    Ok((doc, (tree, data, standard_constants()?)))
}

type Poe2Data = (PassiveTreeData, GameDataBundle, Poe2Constants);

/// The sources of the groups of `doc` after upstream gives it its granted groups, and the number
/// of its main group.
fn synced_groups(
    doc: &BuildDocument,
    (tree, data, constants): &Poe2Data,
) -> Result<(Vec<String>, u32), String> {
    let parser = pob_poe2::mod_parser::ModParser::from_tree(
        data,
        tree,
        pob_fixtures::cached_poe2_constants(),
    );
    let game = Poe2GameData {
        tree,
        data,
        constants,
        parser: &parser,
        conquest_source: None,
    };
    let synced = with_granted_groups(doc, &game)
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| doc.clone());
    let sources = synced.skill_sets[0]
        .groups
        .iter()
        .map(|group| group.source.clone().unwrap_or_default())
        .collect();
    Ok((sources, synced.meta.main_socket_group))
}

#[test]
fn a_thorns_group_without_thorns_damage_leaves_the_build() -> Result<(), String> {
    // Upstream wipes the Thorns group and removes it, because no skill has it
    // (`CalcSetup.lua:2108-2116`, `:2132-2152`).
    let (doc, game) = build_without_thorns(1)?;
    let (sources, main) = synced_groups(&doc, &game)?;
    assert_eq!(sources, ["", "Default Attack"]);
    assert_eq!(main, 1);
    Ok(())
}

#[test]
fn a_removed_main_thorns_group_keeps_its_number() -> Result<(), String> {
    // The removed main group keeps its number, which then selects the default attack of the bow
    // (`CalcSetup.lua:2149-2159`). For `pobbin_FxGea2RhOoqd`, upstream gives the bow attack
    // `CombinedDPS` 8,811.8, not the 1,338.8 of the unarmed attack.
    let (doc, game) = build_without_thorns(2)?;
    let (sources, main) = synced_groups(&doc, &game)?;
    assert_eq!(sources, ["", "Default Attack"]);
    assert_eq!(main, 2);
    let (tree, data, constants) = &game;
    let out = calculate_build(&doc, tree, data, constants)
        .map_err(|e| e.to_string())?
        .output;
    // The default attack has a gem level. The unarmed attack has none.
    assert!(out.number("GemLevel").is_some());
    assert!(num(&out, "Speed")? > 0.0);
    Ok(())
}
