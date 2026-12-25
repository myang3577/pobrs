//! The skills that items grant by name (`TestItemParse_spec.lua`, `TestImportReimport_spec.lua`).

use pob_poe2::calc::with_granted_groups;

use super::{Build, Group, real_data};

/// The skill IDs of each socket group of a build with a mace that has `line`.
fn skills_of_groups(line: &str, groups: &[Group]) -> Result<Vec<Vec<String>>, String> {
    let item: &'static str =
        Box::leak(format!("Rarity: RARE\nTest Mace\nWooden Club\n{line}").into_boxed_str());
    let doc = Build::new(groups).items(&[("Weapon 1", item)]).document()?;
    let granted = with_granted_groups(&doc, &real_data()?.game()).map_err(|e| e.to_string())?;
    let skills = |group: &pob_core::build_xml::SkillGroup| {
        let ids = group.gems.iter().filter_map(|gem| gem.skill_id.clone());
        ids.collect()
    };
    let doc = granted.unwrap_or(doc);
    Ok(doc.skill_sets[0].groups.iter().map(skills).collect())
}

#[test]
fn granted_skill_with_the_name_of_a_support_is_the_skill_of_the_item() -> Result<(), String> {
    for (name, id) in [
        (
            "Accelerated Growth",
            "TriggeredAcceleratedGrowthOnDrenchPlayer",
        ),
        ("Bone Shrapnel", "TriggeredBoneShrapnelOnPinPlayer"),
        ("Crater", "TriggeredCraterFromEnduranceChargePlayer"),
        (
            "Elemental Discharge",
            "TriggeredElementalDischargeOnConsumeIgnitePlayer",
        ),
        ("Unleash", "UnleashPlayer"),
    ] {
        let groups = skills_of_groups(&format!("Grants Skill: Level 18 {name}"), &[])?;
        assert!(
            groups.iter().any(|skills| skills == &[id.to_owned()]),
            "{name}: {groups:?}"
        );
    }
    Ok(())
}

#[test]
fn crater_support_in_another_group_stays_a_support() -> Result<(), String> {
    let slam = Group::new(&[("Leap Slam", 12), ("Crater", 1)]);
    let groups = skills_of_groups("Grants Skill: Level 18 Crater", &[slam])?;
    assert_eq!(groups[0][1], "SupportCraterPlayer");
    assert!(
        groups.contains(&vec!["TriggeredCraterFromEnduranceChargePlayer".to_owned()]),
        "{groups:?}"
    );
    Ok(())
}
