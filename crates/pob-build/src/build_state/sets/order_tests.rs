//! Tests for the reorder of item sets, skill sets, and config sets.

use crate::edit_tests::{doc, state_with};
use crate::export::build_to_xml;
use crate::{BuildError, BuildState, SetKind};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const THREE_SETS_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Skills activeSkillSet="2">
    <SkillSet id="1" title="A"/><SkillSet id="2" title="B"/><SkillSet id="7" title="C"/>
  </Skills>
  <Items activeItemSet="2">
    <ItemSet id="1" title="A"/><ItemSet id="2" title="B"/><ItemSet id="7" title="C"/>
  </Items>
  <Config activeConfigSet="2">
    <ConfigSet id="1" title="A"/><ConfigSet id="2" title="B"/><ConfigSet id="7" title="C"/>
  </Config>
</PathOfBuilding>"#;

/// The set IDs of `kind` in order, and the active set ID.
fn order(state: &BuildState, kind: SetKind) -> Result<(Vec<u32>, u32), BuildError> {
    let build = doc(state)?;
    Ok(match kind {
        SetKind::ItemSet => (
            build.item_sets.iter().map(|set| set.id).collect(),
            build.active_item_set,
        ),
        SetKind::SkillSet => (
            build.skill_sets.iter().map(|set| set.id).collect(),
            build.active_skill_set,
        ),
        SetKind::ConfigSet => (
            build.config_sets.iter().map(|set| set.id).collect(),
            build.active_config_set,
        ),
        SetKind::TreeSpec => (Vec::new(), build.active_spec),
    })
}

#[test]
fn moves_id_sets_and_keeps_the_active_set_and_ids() -> TestResult {
    for kind in [SetKind::ItemSet, SetKind::SkillSet, SetKind::ConfigSet] {
        let mut state = state_with(THREE_SETS_XML)?;
        state.move_set(kind, 1, 3)?;
        assert_eq!(order(&state, kind)?, (vec![2, 7, 1], 2), "{kind:?}");
        state.move_set(kind, 3, 2)?;
        assert_eq!(order(&state, kind)?, (vec![2, 1, 7], 2), "{kind:?}");
        state.undo()?;
        assert_eq!(order(&state, kind)?, (vec![2, 7, 1], 2), "{kind:?}");
        for (from, to) in [(0, 1), (1, 4)] {
            assert!(
                matches!(state.move_set(kind, from, to), Err(BuildError::NotFound(_))),
                "{kind:?} {from} to {to}"
            );
        }
    }
    Ok(())
}

#[test]
fn the_saved_file_keeps_the_new_set_order() -> TestResult {
    let mut state = state_with(THREE_SETS_XML)?;
    state.move_set(SetKind::SkillSet, 3, 1)?;
    let xml = build_to_xml(doc(&state)?, None);
    let first = xml.find(r#"<SkillSet id="7""#).ok_or("no set 7")?;
    let second = xml.find(r#"<SkillSet id="1""#).ok_or("no set 1")?;
    assert!(first < second, "{xml}");
    Ok(())
}
