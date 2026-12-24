//! The commands of the Compare tab.

use pob_build::{
    CancelToken, ComparePowerCategories, ComparedItem, ComparedItemPlace, ItemChange,
    LoadoutSelection, WorkProgress,
};

use super::{ComparedEdit, saved_label};
use crate::edit::config::ConfigValue;
use crate::tests::{POE1_XML, loaded_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `POE1_XML` with only the class start, a second config set, and another ring.
pub(super) fn compared_xml() -> String {
    POE1_XML
        .replace("nodes=\"1,2\"", "nodes=\"1\"")
        .replace(
            "Doom Bite\nSteel Ring\n\
        +10 to Strength",
            "Doom Loop\nSteel Ring\n+20 to Strength",
        )
        .replace(
            "<Config>",
            "<Config activeConfigSet=\"1\"><ConfigSet id=\"2\" title=\"Boss\">\
             <Input name=\"enemyLevel\" number=\"84\"/></ConfigSet><ConfigSet id=\"1\">",
        )
        .replace("</Config>", "</ConfigSet></Config>")
}

#[test]
fn an_added_build_shows_with_its_view_and_its_diff() -> TestResult {
    let state = loaded_state()?;
    let empty = state.compare_view()?;
    assert_eq!((empty.rows.len(), empty.active), (0, None));
    assert!(empty.build.is_none() && empty.diff.is_none());
    let view = state.add_compared_build(&compared_xml(), "Other")?;
    assert_eq!(
        (view.rows[0].label.as_str(), view.active),
        ("Other", Some(0))
    );
    let build = view.build.ok_or("no compared build")?;
    assert!(build.evaluated);
    assert_eq!(build.allocated_nodes, [1]);
    let diff = view.diff.ok_or("no diff")?;
    assert_eq!(diff.tree.removed_nodes, [2]);
    let removed = state.compare_change(|session| session.remove_compared_build(0))?;
    assert_eq!((removed.rows.len(), removed.active), (0, None));
    Ok(())
}

#[test]
fn edits_of_a_compared_build_leave_the_active_build_as_it_is() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let sets = ComparedEdit::Sets {
        selection: LoadoutSelection {
            config_set: Some(2),
            ..LoadoutSelection::default()
        },
    };
    let view = state.edit_compared_build(0, sets)?;
    assert_eq!(
        view.build.map(|build| build.sets.active_config_set),
        Some(2)
    );
    let config = ComparedEdit::Config {
        name: "usePowerCharges".to_owned(),
        value: ConfigValue::Bool { value: true },
    };
    let view = state.edit_compared_build(0, config)?;
    let diff = view.diff.ok_or("no diff")?;
    let convert = ComparedEdit::ConvertTreeSpec {
        version: "3_30".to_owned(),
        keep_original: true,
    };
    let converted = state
        .edit_compared_build(0, convert)?
        .build
        .ok_or("no build")?;
    assert_eq!(
        (converted.sets.tree_specs.len(), converted.sets.active_spec),
        (2, 2)
    );
    assert!(diff.config.iter().any(|row| row.key == "enemyLevel"));
    assert_eq!(state.build_view()?, before);
    assert!(
        state
            .edit_compared_build(
                3,
                ComparedEdit::RemoveConfig {
                    name: "a".to_owned()
                }
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn copies_change_the_active_build() -> TestResult {
    let state = loaded_state()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let place = ComparedItemPlace::Slot("Ring 1".to_owned());
    let view = state.edit(|session| session.copy_compared_item(0, &place, true))?;
    assert_eq!(view.all_items.len(), 2);
    let view = state.edit(|session| session.copy_compared_spec(0, true))?;
    assert_eq!((view.sets.tree_specs.len(), view.sets.active_spec), (2, 2));
    assert_eq!(view.allocated_nodes, [1]);
    Ok(())
}

#[test]
fn the_calcs_and_the_power_report_of_a_compared_build_calculate() -> TestResult {
    let state = loaded_state()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let calcs = state.inspect_compared_calcs(0, &pob_build::CalcsSkillTarget::default(), None)?;
    assert_ne!(calcs.sections.len(), 0);
    let categories = ComparePowerCategories {
        tree: true,
        items: true,
        skill_gems: true,
        support_gems: true,
        config: true,
    };
    let progress = WorkProgress::new();
    let report =
        state.compare_power_report(0, "Str", categories, &CancelToken::new(), &progress)?;
    assert_eq!(progress.percent(), 100);
    let rows: Vec<_> = report
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.impact, row.item_id))
        .collect();
    assert_eq!(rows, [("Doom Loop, Steel Ring, Ring 1", 10.0, Some(1))]);
    Ok(())
}

#[test]
fn tree_edits_change_the_compared_build_without_the_active_build() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let toggled = state
        .edit_compared_build(
            0,
            ComparedEdit::ToggleNode {
                node_id: 2,
                weapon_set: 0,
            },
        )?
        .build
        .ok_or("no compared build")?;
    assert_eq!(toggled.allocated_nodes, [1, 2]);
    let allocated = state
        .edit_compared_build(
            0,
            ComparedEdit::AllocateNodes {
                node_ids: vec![3],
                weapon_set: 0,
            },
        )?
        .build
        .ok_or("no compared build")?;
    assert_eq!(allocated.allocated_nodes, [1, 2, 3]);
    assert_eq!(state.build_view()?, before);
    Ok(())
}

#[test]
fn a_saved_build_shows_its_file_name() {
    assert_eq!(saved_label("Folder/Witch build.xml"), "Witch build");
    assert_eq!(saved_label("Top"), "Top");
}

#[test]
fn the_bandit_of_a_compared_build_changes_without_the_active_build() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let choices = ComparedEdit::CharacterChoices {
        bandit: Some("Alira".to_owned()),
        pantheon_major: None,
        pantheon_minor: Some("Shakari".to_owned()),
    };
    let build = state
        .edit_compared_build(0, choices)?
        .build
        .ok_or("no compared build")?;
    assert_eq!(build.bandit.as_deref(), Some("Alira"));
    assert_eq!(build.pantheon_minor.as_deref(), Some("Shakari"));
    assert_eq!(state.build_view()?, before);
    Ok(())
}

#[test]
fn the_same_build_has_no_calcs_differences() -> TestResult {
    let state = loaded_state()?;
    state.add_compared_build(POE1_XML, "Same")?;
    let target = pob_build::CalcsSkillTarget::default();
    assert_eq!(
        state.compare_calcs_differences(0, &target, &target)?,
        [] as [String; 0]
    );
    assert!(
        state
            .compare_calcs_differences(1, &target, &target)
            .is_err()
    );
    Ok(())
}

#[test]
fn node_previews_of_a_compared_build_calculate_on_that_build() -> TestResult {
    let state = loaded_state()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    // The active build has node 2; the compared build does not, so it allocates it.
    let (main, alone) = state.preview_compared_nodes(0, 2, None, true, 0)?;
    assert!(main.allocated);
    assert!(main.deltas.iter().any(|delta| delta.stat == "Str"));
    assert!(alone.is_some_and(|alone| alone.allocated));
    assert!(state.preview_compared_nodes(1, 2, None, false, 0).is_err());
    Ok(())
}

#[test]
fn item_comparisons_of_a_compared_build_calculate_on_that_build() -> TestResult {
    let state = loaded_state()?;
    state.add_compared_build(&compared_xml(), "Other")?;
    let comparisons = state.compare_compared_build_item(0, &ComparedItem::Id(1), None)?;
    let ring = comparisons
        .iter()
        .find(|comparison| comparison.slot == "Ring 1")
        .ok_or("no Ring 1 comparison")?;
    // The compared build wears the ring, so the change takes it off.
    assert_eq!(ring.change, ItemChange::Remove);
    let strength = ring.deltas.iter().find(|delta| delta.stat == "Str");
    assert_eq!(strength.map(|delta| delta.delta), Some(-20.0));
    Ok(())
}

#[test]
fn the_view_of_a_build_can_be_the_pinned_build_later() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("no build")?;
    let after = state.edit(|session| session.set_build_header(Some(60), None))?;
    let view = state.compare_view_with_pin(&before.document)?;
    assert!(view.rows[0].is_pinned);
    let pinned = view.build.ok_or("no pinned build")?;
    assert_eq!(pinned.stats, before.stats);
    assert_ne!(pinned.level, after.level);
    Ok(())
}
