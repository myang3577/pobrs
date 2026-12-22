//! A local Idol unlock excludes its source. The passive-tree unlock also applies to the source.

use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::calculate_build;
use serde_json::json;

use super::charms_and_runes::{energy_shield_armor, plain_base, rune_data};
use crate::common::{builders::num, standard_constants};

#[test]
fn fox_unblocks_other_idols_on_the_item_and_needs_a_global_unlock_for_its_own_bonus()
-> Result<(), String> {
    let slot = |name, kind, normal: &[&str], bonded| {
        json!({
            "name": name,
            "slots": [{
                "slot": "armour", "kind": kind, "lines": normal, "bonded": [bonded],
                "can_socket_in_unique_items": true, "can_socket_in_jewellery": false,
                "can_socket_in_chakra_slots": false, "req_level": 1
            }]
        })
    };
    let runes = [
        slot(
            "Fox Idol",
            "Idol",
            &["Other Idols socketed in this item gain the benefits of their Bonded modifiers"],
            "+5% to Fire Resistance",
        ),
        slot("Hawk Idol", "Idol", &[], "+12% to Cold Resistance"),
        slot("Lesser Body Rune", "Rune", &[], "+20 to maximum Life"),
    ];
    let mut base = plain_base("Rusted Cuirass", "Body Armour", &["armour"]);
    base["armour"] = energy_shield_armor();
    let data =
        serde_json::from_value(rune_data(&json!([base]), &runes)).map_err(|err| err.to_string())?;
    let tree = serde_json::from_value(json!({
        "game": "poe2", "upstream_commit": "t", "tree_version": "0_5", "mastery_effects": {},
        "classes": [{"id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [], "base_str": 7, "base_dex": 7, "base_int": 15}],
        "groups": [],
        "nodes": [
            {"id": 1, "name": "Start", "kind": "normal", "stats": [], "in_edges": [], "out_edges": [2],
             "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
            {"id": 2, "name": "Bonded", "kind": "notable",
             "stats": ["Gain the benefits of Bonded modifiers on Runes and Idols"], "in_edges": [1], "out_edges": [],
             "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0}
        ]
    })).map_err(|err| err.to_string())?;
    let output = |nodes, fox| {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>
          <Tree activeSpec="1"><Spec classId="7" nodes="{nodes}"/></Tree>
          <Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Rusted Cuirass
Sockets: S S S
Rune: {fox}
Rune: Hawk Idol
Rune: Lesser Body Rune</Item>
          <ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet></Items></PathOfBuilding2>"#
        );
        let doc = BuildDocument::parse(&xml).map_err(|err| err.to_string())?;
        Ok::<_, String>(
            calculate_build(&doc, &tree, &data, &standard_constants()?)
                .map_err(|e| e.to_string())?
                .output,
        )
    };
    let control = output("", "None")?;
    let local = output("", "Fox Idol")?;
    let global = output("2", "Fox Idol")?;
    assert_eq!(
        num(&local, "ColdResist")?,
        num(&control, "ColdResist")? + 12.0
    );
    assert_eq!(num(&local, "FireResist")?, num(&control, "FireResist")?);
    assert_eq!(num(&local, "Life")?, num(&control, "Life")?);
    assert_eq!(
        num(&global, "FireResist")?,
        num(&local, "FireResist")? + 5.0
    );
    Ok(())
}
