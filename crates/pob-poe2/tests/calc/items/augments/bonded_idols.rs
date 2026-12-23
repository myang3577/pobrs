//! A local Idol unlock excludes its source. The passive-tree unlock also applies to the source.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use serde_json::json;

use super::bonded_tree;
use super::charms_and_runes::{energy_shield_armor, plain_base, rune_data};
use crate::common::{builders::num, standard_constants};

#[test]
fn fox_unblocks_other_idols_on_the_item_and_needs_a_global_unlock_for_its_own_bonus()
-> Result<(), String> {
    let slot = |name, kind, normal: &[&str], bonded| {
        json!({
            "name": name,
            "base_id": "",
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
    let tree = bonded_tree()?;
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
