//! Tests for the desktop commands that switch sets and weapon swap.

use pob_build::{LoadoutEdit, LoadoutSelection, SetKind};

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SETS_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" title=\"Leveling\" classId=\"1\" nodes=\"1\"/>\
    <Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"/><SkillSet id=\"2\" title=\"Alt\">\
    <Skill enabled=\"true\" slot=\"Weapon 1\"><Gem nameSpec=\"Cleave\" level=\"20\" \
    enabled=\"true\" count=\"1\"/></Skill></SkillSet></Skills>\
    <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nDoom Bite\nSteel Ring\n\
    +10 to Strength</Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"0\"/></ItemSet>\
    <ItemSet id=\"2\" title=\"Rings\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>\
    <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/><ConfigSet id=\"2\" title=\"Power\">\
    <Input name=\"usePowerCharges\" boolean=\"true\"/></ConfigSet></Config>\
    </PathOfBuilding>";

#[test]
fn view_lists_sets_with_title_fallbacks() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;
    let view = state.build_view()?.ok_or("missing view")?;
    let titles = |sets: &[crate::views::set_views::NamedSetSummary]| {
        sets.iter().map(|set| set.title.clone()).collect::<Vec<_>>()
    };
    let specs = view.sets.tree_specs.iter();
    // Upstream `TreeTab:GetSpecList` shows "Default" for each spec without a title.
    let spec_titles: Vec<_> = specs.map(|spec| spec.title.as_str()).collect();
    assert_eq!(spec_titles, ["Leveling", "Default"]);
    let item_titles: Vec<_> = view
        .sets
        .item_sets
        .iter()
        .map(|set| set.title.as_str())
        .collect();
    assert_eq!(item_titles, ["Default", "Rings"]);
    assert_eq!(view.sets.item_sets[0].slots, [] as [String; 0]);
    assert_eq!(
        view.sets.item_sets[1].slots,
        ["Ring 1: Doom Bite — Steel Ring"]
    );
    assert_eq!(titles(&view.sets.skill_sets), ["Default", "Alt"]);
    assert_eq!(titles(&view.sets.config_sets), ["Default", "Power"]);
    assert_eq!(view.sets.active_spec, 1);
    assert_eq!(view.sets.weapon_set, 1);
    assert_eq!(view.sets.weapon_set_count, 2);
    Ok(())
}

#[test]
fn switching_sets_changes_view_and_stats_and_can_be_undone() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;
    let base = state.build_view()?.ok_or("missing view")?;
    let strength = |view: &crate::BuildView| view.stats.get("Str").copied();

    let spec = state.set_active_spec(2)?;
    assert_eq!(spec.allocated_nodes, vec![1, 2]);
    assert_eq!(spec.sets.active_spec, 2);
    assert!(strength(&spec) > strength(&base));

    let items = state.set_active_item_set(2)?;
    assert_eq!(items.items.len(), 1);
    assert!(strength(&items) > strength(&spec));

    let skills = state.set_active_skill_set(2)?;
    assert_eq!(skills.skills.len(), 1);

    assert_eq!(state.active_config_set()?, Some(1));
    let config = state.set_active_config_set(2)?;
    assert_eq!(state.active_config_set()?, Some(2));
    assert!(
        config
            .config
            .iter()
            .any(|input| input.name == "usePowerCharges")
    );

    let swapped = state.set_weapon_set(2)?;
    assert_eq!(swapped.sets.weapon_set, 2);
    let undone = state.undo_build()?;
    assert_eq!(undone.sets.weapon_set, 1);
    assert_eq!(undone.sets.active_config_set, 2);
    Ok(())
}

#[test]
fn unknown_set_ids_are_errors() -> TestResult {
    let state = loaded_state()?;
    assert!(state.set_active_spec(9).is_err());
    assert!(state.set_active_item_set(9).is_err());
    assert!(state.set_active_skill_set(9).is_err());
    assert!(state.set_active_config_set(9).is_err());
    Ok(())
}

#[test]
fn desktop_set_crud_creates_duplicates_renames_deletes_and_undoes() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;

    let created = state.create_set(SetKind::ItemSet, Some("Endgame".to_owned()), true)?;
    assert_eq!(created.sets.item_sets.len(), 3);
    assert_eq!(created.sets.active_item_set, 3);
    assert_eq!(created.sets.item_sets[2].title, "Endgame");

    let copied = state.duplicate_set(SetKind::SkillSet, 2, None, true)?;
    assert_eq!(copied.sets.skill_sets.len(), 3);
    assert_eq!(copied.sets.active_skill_set, 3);
    assert_eq!(copied.sets.skill_sets[2].title, "Alt (Copy)");
    assert_eq!(copied.skills.len(), 1);

    let renamed = state.rename_set(SetKind::TreeSpec, 2, "Late Game".to_owned())?;
    assert_eq!(renamed.sets.tree_specs[1].title, "Late Game");

    let deleted = state.delete_set(SetKind::SkillSet, 3)?;
    assert_eq!(deleted.sets.skill_sets.len(), 2);
    assert_eq!(deleted.sets.active_skill_set, 2);

    // Deleting down to one set succeeds; deleting the last remaining set fails.
    let one_left = state.delete_set(SetKind::ConfigSet, 2)?;
    assert_eq!(one_left.sets.config_sets.len(), 1);
    assert!(state.delete_set(SetKind::ConfigSet, 1).is_err());

    let undone = state.undo_build()?;
    assert_eq!(undone.sets.config_sets.len(), 2);
    let redone = state.redo_build()?;
    assert_eq!(redone.sets.config_sets.len(), 1);
    Ok(())
}

#[test]
fn switch_loadout_changes_all_sets_in_one_undo_step() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;
    let before = state.build_view()?.ok_or("missing view")?;
    assert!(!before.session.can_undo);

    let switched = state.switch_loadout(LoadoutSelection {
        tree_spec: Some(2),
        item_set: Some(2),
        skill_set: Some(2),
        config_set: Some(2),
    })?;
    assert_eq!(switched.sets.active_spec, 2);
    assert_eq!(switched.sets.active_item_set, 2);
    assert_eq!(switched.sets.active_skill_set, 2);
    assert_eq!(switched.sets.active_config_set, 2);
    assert_eq!(switched.allocated_nodes, vec![1, 2]);
    assert_eq!(switched.skills.len(), 1);
    assert!(switched.session.can_undo);

    let undone = state.undo_build()?;
    assert_eq!(undone.sets.active_spec, 1);
    assert_eq!(undone.sets.active_item_set, 1);
    assert_eq!(undone.sets.active_skill_set, 1);
    assert_eq!(undone.sets.active_config_set, 1);
    assert!(!undone.session.can_undo);
    Ok(())
}

#[test]
fn switch_loadout_with_an_unknown_set_leaves_the_build_unchanged() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;
    let error = state.switch_loadout(LoadoutSelection {
        tree_spec: Some(2),
        item_set: Some(2),
        skill_set: None,
        config_set: Some(9),
    });
    assert!(error.is_err_and(|message| message.to_string().contains("config set")));

    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.sets.active_spec, 1);
    assert_eq!(view.sets.active_item_set, 1);
    assert_eq!(view.sets.active_config_set, 1);
    assert!(!view.session.can_undo);
    Ok(())
}

#[test]
fn desktop_edit_loadout_manages_loadouts_and_reports_spec_info() -> TestResult {
    let state = loaded_state()?;
    let created = state.edit_loadout(LoadoutEdit::New {
        name: "Bossing".to_owned(),
    })?;
    let names: Vec<_> = created
        .sets
        .loadouts
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(names, ["Default", "Bossing"]);
    assert!(!created.sets.loadouts[1].tagged);
    assert_eq!(created.sets.active_spec, 2);

    let renamed = state.edit_loadout(LoadoutEdit::Rename {
        loadout_name: "Bossing".to_owned(),
        new_name: "Ubers".to_owned(),
    })?;
    assert_eq!(renamed.sets.loadouts[1].name, "Ubers");

    let deleted = state.edit_loadout(LoadoutEdit::Delete {
        loadout_name: "Ubers".to_owned(),
    })?;
    assert_eq!(deleted.sets.loadouts.len(), 1);
    assert_eq!(deleted.sets.active_spec, 1);
    Ok(())
}

#[test]
fn view_lists_the_tree_versions_and_convert_returns_the_converted_spec() -> TestResult {
    let state = loaded_state()?;
    state.import_build(SETS_XML)?;
    let view = state.build_view()?.ok_or("missing view")?;
    let versions = view.sets.tree_versions.ok_or("no tree versions")?;
    let options: Vec<_> = versions.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(options, ["3.30"]);
    assert_eq!(
        (versions.active.as_str(), versions.target.as_str()),
        ("3_30", "3_30")
    );

    let copied = state.convert_tree_spec("3_30", true)?;
    assert_eq!(
        (copied.sets.tree_specs.len(), copied.sets.active_spec),
        (3, 2)
    );
    assert_eq!(copied.tree_version.as_deref(), Some("3_30"));
    let all = state.convert_all_tree_specs("3_30")?;
    assert_eq!(all.sets.tree_specs.len(), 3);
    assert!(state.convert_tree_spec("3_25", false).is_err());
    Ok(())
}
