//! Tests for the desktop commands that switch sets and weapon swap.

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SETS_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec title=\"Leveling\" classId=\"1\" nodes=\"1\"/>\
    <Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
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
    let titles = |sets: &[crate::build_view::set_views::NamedSetSummary]| {
        sets.iter().map(|set| set.title.clone()).collect::<Vec<_>>()
    };
    assert_eq!(titles(&view.sets.tree_specs), ["Leveling", "Tree 2"]);
    assert_eq!(titles(&view.sets.item_sets), ["Default", "Rings"]);
    assert_eq!(titles(&view.sets.skill_sets), ["Default", "Alt"]);
    assert_eq!(titles(&view.sets.config_sets), ["Default", "Power"]);
    assert_eq!(view.sets.active_spec, 1);
    assert!(!view.sets.use_second_weapon_set);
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

    let config = state.set_active_config_set(2)?;
    assert!(
        config
            .config
            .iter()
            .any(|input| input.name == "usePowerCharges")
    );

    let swapped = state.set_weapon_swap(true)?;
    assert!(swapped.sets.use_second_weapon_set);
    let undone = state.undo_build()?;
    assert!(!undone.sets.use_second_weapon_set);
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
