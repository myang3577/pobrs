//! Custom equipment grants and skill groups of builds saved before equipment skill variants.

use pob_core::build_xml::BuildDocument;

use super::equipment_grants_tests::{build, data, ids};
use super::tests::item_groups;

#[test]
fn custom_grants_outside_equipment_implicits_stay_item_skills() -> Result<(), String> {
    let data = data()?;
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding2><Build level="80"/><Skills><SkillSet id="1"/></Skills>
        <Items activeItemSet="1">
        <Item id="1">Rarity: Rare
Custom
Iron Ring
Implicits: 0
Grants Skill: Raise Shield</Item>
        <ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet>
        </Items></PathOfBuilding2>"#,
    )
    .map_err(|err| err.to_string())?;
    let doc = item_groups(&doc, &data).ok_or("expected item groups")?;
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(ids(groups), ["ShieldBlockPlayer"]);
    assert_eq!(
        groups[0].source.as_deref(),
        Some("Item:1:Custom, Iron Ring")
    );
    Ok(())
}

#[test]
fn custom_equipment_grant_replaces_the_base_grant() -> Result<(), String> {
    let data = data()?;
    for (base, grant, expected, level) in [
        ("Soaring Targe", "Raise Shield", "ShieldBlockPlayer", 1),
        ("Soaring Targe", "Level 5 Parry", "ParryPlayer", 5),
        (
            "Basket Trap",
            "Level 5 Shrapnel Trap",
            "ShrapnelTrapThrowPlayer",
            5,
        ),
    ] {
        let item = format!("{base}\nImplicits: 0\nGrants Skill: {grant}");
        let (main, off) = if base == "Basket Trap" {
            (item.as_str(), "")
        } else {
            ("", item.as_str())
        };
        let doc = build(main, off, "")?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        let groups = &doc.skill_sets[0].groups;
        assert_eq!(ids(groups), [expected], "{grant}");
        assert_eq!(groups[0].gems[0].level, Some(level), "{grant}");
        assert!(
            groups[0]
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("Item:")),
            "{grant}"
        );
    }
    Ok(())
}

#[test]
fn saved_targe_raise_shield_becomes_the_default_attack_with_its_settings() -> Result<(), String> {
    let data = data()?;
    let groups = r#"<Skill enabled="true" label="Saved shield" source="Item:2:Soaring Targe" slot="Weapon 2">
        <Gem skillId="ShieldBlockPlayer" level="20"/><Gem nameSpec="Minion Pact I" level="1"/>
        </Skill>"#;
    let doc = build(
        "",
        "Soaring Targe\nImplicits: 1\nGrants Skill: Raise Shield",
        groups,
    )?;
    let doc = item_groups(&doc, &data).ok_or("expected migrated group")?;
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 1);
    let group = &groups[0];
    assert_eq!(group.source.as_deref(), Some("Default Attack"));
    assert_eq!(group.slot.as_deref(), Some("Weapon 2"));
    assert_eq!(group.label.as_deref(), Some("Saved shield"));
    assert_eq!(ids(groups), ["ShieldBlockPlayer"]);
    assert_eq!(group.gems[1].name_spec, "Minion Pact I");
    Ok(())
}

#[test]
fn saved_off_hand_supports_move_to_the_equipment_skill() -> Result<(), String> {
    let data = data()?;
    let support = r#"<Skill enabled="true" slot="Weapon 2"><Gem nameSpec="Minion Pact I" level="1"/></Skill>"#;
    for (off, implicit, skill, slot) in [
        ("Soaring Targe", "Parry", "ParryPlayer", "Weapon 2"),
        (
            "Splintered Tower Shield",
            "Raise Shield",
            "ShieldBlockPlayer",
            "Weapon 2",
        ),
        ("Shortsword", "Parry", "ParrySwordPlayer", "Weapon 1"),
    ] {
        let doc = build(
            "Shortsword\nImplicits: 1\nGrants Skill: Parry",
            &format!("{off}\nImplicits: 1\nGrants Skill: {implicit}"),
            support,
        )?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        // Upstream checks the build after it saves and loads it again.
        let doc = item_groups(&doc, &data).unwrap_or(doc);
        let mut found = false;
        for group in &doc.skill_sets[0].groups {
            if group.gems[0].skill_id.as_deref() == Some(skill) {
                assert_eq!(group.slot.as_deref(), Some(slot), "{off}");
                assert_eq!(group.gems.len(), 2, "{off}");
                assert_eq!(group.gems[1].name_spec, "Minion Pact I", "{off}");
                found = true;
            } else if group.source.as_deref() == Some("Default Attack") {
                assert_eq!(group.gems.len(), 1, "{off}");
            } else {
                assert_eq!(group.slot, None, "{off}");
            }
        }
        assert!(found, "{off}");
    }
    Ok(())
}
