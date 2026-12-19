//! Custom equipment grants and skill groups of builds saved before equipment skill variants.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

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

/// The default Parry group that the build has before it loads the saved item group.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DefaultParry {
    Absent,
    Plain,
    Customized,
}

struct SavedParry {
    base: &'static str,
    slot: &'static str,
    /// The item has a custom `Grants Skill: Level 5 Parry` line instead of its base implicit.
    custom_grant: bool,
    skill: &'static str,
    default_parry: DefaultParry,
}

impl SavedParry {
    /// The equipment of the build: a Shortsword pair is dual-wielded.
    fn items(&self) -> (String, String) {
        let grant = if self.custom_grant {
            "Implicits: 0\nGrants Skill: Level 5 Parry"
        } else {
            "Implicits: 1\nGrants Skill: Parry"
        };
        let item = format!("{}\n{grant}", self.base);
        match (self.slot, self.base) {
            ("Weapon 1", _) => (item, String::new()),
            (_, "Shortsword") => ("Shortsword".to_owned(), item),
            _ => (String::new(), item),
        }
    }

    fn source(&self) -> String {
        let id = if self.slot == "Weapon 1" { 1 } else { 2 };
        format!("Item:{id}:{}", self.base)
    }

    /// The group that builds saved before weapon variants, whose name lookup picked the
    /// two-handed Parry for every Parry grant.
    fn saved_group(&self) -> String {
        let level = if self.custom_grant { 5 } else { 20 };
        format!(
            r#"<Skill enabled="true" label="Saved Parry" source="{}" slot="{}">
            <Gem skillId="ParrySwordTwoHandPlayer" level="{level}"/><Gem nameSpec="Minion Pact I" level="1"/>
            </Skill>"#,
            self.source(),
            self.slot,
        )
    }
}

fn is_parry(group: &SkillGroup) -> bool {
    group.gems[0]
        .skill_id
        .as_deref()
        .is_some_and(|id| id.starts_with("Parry"))
}

/// Loads the saved group of `case`. A build with the default Parry gets it first, as older
/// dual-wield builds already had the pair's default Parry alongside the item grant.
fn load_saved_parry(case: &SavedParry, data: &GameDataBundle) -> Result<BuildDocument, String> {
    let (main, off) = case.items();
    let saved = case.saved_group();
    if case.default_parry == DefaultParry::Absent {
        let doc = build(&main, &off, &saved)?;
        return item_groups(&doc, data).ok_or_else(|| "expected migrated group".to_owned());
    }
    let mut doc = item_groups(&build(&main, &off, "")?, data).ok_or("expected default groups")?;
    let groups = &mut doc.skill_sets[0].groups;
    let default = groups
        .iter_mut()
        .find(|group| is_parry(group))
        .ok_or("missing default Parry")?;
    assert_eq!(default.source.as_deref(), Some("Default Attack"));
    if case.default_parry == DefaultParry::Customized {
        default.label = Some("Default Parry".to_owned());
    }
    let mut saved = build(&main, &off, &saved)?;
    groups.append(&mut saved.skill_sets[0].groups);
    item_groups(&doc, data).ok_or_else(|| "expected migrated group".to_owned())
}

#[test]
fn saved_item_parry_groups_become_one_parry_group_with_their_supports() -> Result<(), String> {
    let data = data()?;
    let case = |base, slot, skill, default_parry| SavedParry {
        base,
        slot,
        custom_grant: false,
        skill,
        default_parry,
    };
    for case in [
        case(
            "Soaring Targe",
            "Weapon 2",
            "ParryPlayer",
            DefaultParry::Absent,
        ),
        case(
            "Parrying Dagger",
            "Weapon 2",
            "ParryDaggerPlayer",
            DefaultParry::Absent,
        ),
        case(
            "Balanced Longsword",
            "Weapon 1",
            "ParrySwordTwoHandPlayer",
            DefaultParry::Absent,
        ),
        case(
            "Shortsword",
            "Weapon 2",
            "ParrySwordPlayer",
            DefaultParry::Absent,
        ),
        case(
            "Shortsword",
            "Weapon 2",
            "ParrySwordPlayer",
            DefaultParry::Plain,
        ),
        case(
            "Shortsword",
            "Weapon 2",
            "ParrySwordPlayer",
            DefaultParry::Customized,
        ),
        SavedParry {
            custom_grant: true,
            ..case(
                "Soaring Targe",
                "Weapon 2",
                "ParryPlayer",
                DefaultParry::Absent,
            )
        },
    ] {
        let doc = load_saved_parry(&case, &data)?;
        let parry: Vec<_> = doc.skill_sets[0]
            .groups
            .iter()
            .filter(|group| is_parry(group))
            .collect();
        let name = case.base;
        assert_eq!(parry.len(), 1, "{name}");
        let group = parry[0];
        // A customized default group keeps its settings and takes the saved supports.
        let label = if case.default_parry == DefaultParry::Customized {
            "Default Parry"
        } else {
            "Saved Parry"
        };
        assert_eq!(group.label.as_deref(), Some(label), "{name}");
        let source = if case.custom_grant {
            case.source()
        } else {
            "Default Attack".to_owned()
        };
        assert_eq!(group.source.as_deref(), Some(source.as_str()), "{name}");
        let slot = if name == "Shortsword" {
            "Weapon 1"
        } else {
            case.slot
        };
        assert_eq!(group.slot.as_deref(), Some(slot), "{name}");
        assert_eq!(ids(std::slice::from_ref(group)), [case.skill], "{name}");
        assert_eq!(group.gems.len(), 2, "{name}");
        assert_eq!(group.gems[1].name_spec, "Minion Pact I", "{name}");
        if case.custom_grant {
            assert_eq!(group.gems[0].level, Some(5), "{name}");
        }
    }
    Ok(())
}

#[test]
fn the_first_matching_group_becomes_the_default_attack_group() -> Result<(), String> {
    let data = data()?;
    // The plain group comes before the saved item group, so upstream gives the default Parry the
    // plain group and removes the item group in the same pass (`CalcSetup.lua:1956-1978`).
    let groups = r#"<Skill enabled="true" label="Plain Parry"><Gem skillId="ParryPlayer" level="20"/></Skill>
        <Skill enabled="true" label="Saved Parry" source="Item:2:Soaring Targe" slot="Weapon 2">
        <Gem skillId="ParryPlayer" level="20"/></Skill>"#;
    let doc = build(
        "",
        "Soaring Targe\nImplicits: 1\nGrants Skill: Parry",
        groups,
    )?;
    let doc = item_groups(&doc, &data).ok_or("expected migrated group")?;
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].label.as_deref(), Some("Plain Parry"));
    assert_eq!(groups[0].source.as_deref(), Some("Default Attack"));
    assert_eq!(groups[0].slot.as_deref(), Some("Weapon 2"));
    assert_eq!(ids(groups), ["ParryPlayer"]);
    Ok(())
}
