use serde_json::json;

use super::*;

pub(in crate::extract) fn test_ring_base(
    id: &str,
    name: &str,
    req_level: u32,
    implicit: Option<&str>,
) -> Result<BaseItemDef, String> {
    serde_json::from_value(serde_json::json!({
        "name": name,
        "base_id": id,
        "item_type": "Ring",
        "sub_type": null,
        "socket_limit": null,
        "tags": ["default", "ring"],
        "implicit": implicit,
        "implicit_mod_types": if implicit.is_some() { vec![vec!["life"]] } else { vec![] },
        "req_level": req_level,
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "hidden": false,
        "granted_skills_have_no_reservation": false,
        "weapon": null,
        "armour": null,
        "flask": null,
        "charm": null,
        "tincture": null
    }))
    .map_err(|err| err.to_string())
}

#[test]
fn reports_field_missing_and_extra_differences() -> Result<(), String> {
    let up_a = test_ring_base(
        "Metadata/Items/Rings/Ring1",
        "Iron Ring",
        0,
        Some("+10 to Life"),
    )?;
    let up_b = test_ring_base(
        "Metadata/Items/Rings/Ring2",
        "Coral Ring",
        0,
        Some("+20 to Life"),
    )?;
    let ext_a = test_ring_base(
        "Metadata/Items/Rings/Ring1",
        "Iron Ring",
        0,
        Some("+12 to Life"),
    )?;
    let ext_c = test_ring_base(
        "Metadata/Items/Rings/Ring3",
        "Ruby Ring",
        0,
        Some("+30% Fire"),
    )?;

    let diffs = compare_bases(Game::Poe2, &[ext_a, ext_c], &[up_a, up_b])?;
    assert_eq!(diffs.len(), 3);
    assert_eq!(
        diffs["poe2/bases/Metadata/Items/Rings/Ring1"].fields["implicit"],
        [json!("+12 to Life"), json!("+10 to Life")]
    );
    assert_eq!(
        diffs["poe2/bases/Metadata/Items/Rings/Ring2"].kind,
        "missing_in_extracted"
    );
    assert_eq!(
        diffs["poe2/bases/Metadata/Items/Rings/Ring3"].kind,
        "extra_in_extracted"
    );
    Ok(())
}

#[test]
fn a_poe1_rename_keeps_its_metadata_id() -> Result<(), String> {
    let id = "Metadata/Items/Amulets/Amulet3";
    let upstream = test_ring_base(id, "Amber Amulet", 10, None)?;
    let extracted = test_ring_base(id, "Renamed Amber Amulet", 10, None)?;

    let diffs = compare_bases(Game::Poe1, &[extracted], &[upstream])?;
    assert_eq!(diffs.len(), 1);
    let diff = &diffs[&format!("poe1/bases/{id}")];
    assert_eq!(
        diff.fields,
        FieldDiffs::from([(
            "name".to_owned(),
            [json!("Renamed Amber Amulet"), json!("Amber Amulet")]
        ),])
    );
    Ok(())
}

#[test]
fn a_shared_poe1_metadata_id_uses_names_to_match_aliases() -> Result<(), String> {
    let id = "Metadata/Items/Rings/Ring14";
    let ring = test_ring_base(id, "Two-Stone Ring", 10, None)?;
    let alias = test_ring_base(id, "Two-Stone Ring (Fire/Cold)", 10, None)?;
    let changed = test_ring_base(id, "Two-Stone Ring (Fire/Cold)", 12, None)?;

    let diffs = compare_bases(Game::Poe1, &[changed, ring.clone()], &[ring, alias])?;
    assert_eq!(diffs.len(), 1);
    let diff = &diffs[&format!("poe1/bases/{id} [Two-Stone Ring (Fire/Cold)]")];
    assert_eq!(
        diff.fields,
        FieldDiffs::from([("req_level".to_owned(), [json!(12), json!(10)])])
    );
    Ok(())
}
