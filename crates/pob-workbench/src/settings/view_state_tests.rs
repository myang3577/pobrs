//! Tests for applying a view state change to the cached view of a build.

use pob_core::CalcMode;

use super::view_state::{CalcsSkillView, ViewStateChange};
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn applied_calcs_changes_match_the_view_after_the_workbench_change() -> TestResult {
    let state = loaded_state()?;
    let mut cached = state.build_view()?.ok_or("missing build view")?.view_state;
    let changes = [
        ViewStateChange::CalcsSkill(CalcsSkillView {
            skill_number: 1,
            buff_mode: CalcMode::Combat,
            show_minion: true,
            skill_select_collapsed: false,
        }),
        ViewStateChange::CalcsSection {
            id: "SkillSelect".to_owned(),
            subsection: "ViewSkillDetails".to_owned(),
            collapsed: true,
        },
        ViewStateChange::CalcsSection {
            id: "HitDamage".to_owned(),
            subsection: "SkillHitDamage".to_owned(),
            collapsed: true,
        },
        ViewStateChange::TreeSearch {
            search: "life".to_owned(),
        },
    ];
    for change in changes {
        cached.apply(&change);
        state.set_view_state(change)?;
    }
    let saved = state.build_view()?.ok_or("missing build view")?.view_state;
    assert_eq!(cached.calcs, saved.calcs);
    assert_eq!(cached.tree_view, saved.tree_view);
    assert_eq!(cached.calcs.buff_mode, CalcMode::Combat);
    assert!(cached.calcs.skill_select_collapsed);
    Ok(())
}
