//! Tests for the stat changes of skill group and gem edit previews.

use super::SkillEditPreview;
use crate::build_state::gems::edits_tests::calc_state;
use crate::{BuildError, PreviewStatDelta};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const GROUPS: &str = r#"<Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1">
  <Gem nameSpec="Firebolt" skillId="Firebolt" level="1" quality="0" enabled="true"/>
</Skill>
<Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1">
  <Gem nameSpec="BigBolt" skillId="BigBolt" level="1" quality="0" enabled="true"/>
</Skill>"#;

pub(in crate::build_state::gems) fn delta_of(
    deltas: &[PreviewStatDelta],
    stat: &str,
) -> Result<f64, String> {
    deltas
        .iter()
        .find(|delta| delta.stat == stat)
        .map(|delta| delta.delta)
        .ok_or_else(|| format!("missing {stat} delta: {deltas:?}"))
}

#[test]
fn reports_the_stat_changes_without_changing_the_build() -> TestResult {
    let state = calc_state(GROUPS)?;
    let before = state.active_build_ref()?.clone();
    let group = state.preview_skill_edit(SkillEditPreview::ToggleGroup { group_index: 1 })?;
    assert!((delta_of(&group, "FullDPS")? + 250.0).abs() < 1e-6);
    let gem = state.preview_skill_edit(SkillEditPreview::ToggleGem {
        group_index: 0,
        gem_index: 0,
    })?;
    assert!((delta_of(&gem, "TotalDPS")? + 100.0).abs() < 1e-6);
    // The skill has no quality stats.
    let quality = SkillEditPreview::GemQuality {
        group_index: 0,
        gem_index: 0,
    };
    assert_eq!(state.preview_skill_edit(quality)?, []);
    let replace = SkillEditPreview::ChooseGem {
        group_index: 0,
        gem_index: 0,
        gem_id: "Gems/BigBolt".to_owned(),
    };
    assert!((delta_of(&state.preview_skill_edit(replace)?, "TotalDPS")? - 150.0).abs() < 1e-6);
    // A second active gem in the main group does not change its main skill.
    let add = SkillEditPreview::ChooseGem {
        group_index: 0,
        gem_index: 1,
        gem_id: "Gems/BigBolt".to_owned(),
    };
    assert!(delta_of(&state.preview_skill_edit(add)?, "TotalDPS").is_err());
    assert_eq!(state.active_build_ref()?, &before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn rejects_an_unknown_gem() -> TestResult {
    let state = calc_state(GROUPS)?;
    let unknown = SkillEditPreview::ChooseGem {
        group_index: 0,
        gem_index: 0,
        gem_id: "Gems/Unknown".to_owned(),
    };
    assert!(matches!(
        state.preview_skill_edit(unknown),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn rejects_a_missing_group_or_gem() -> TestResult {
    let state = calc_state(GROUPS)?;
    let missing = [
        SkillEditPreview::ToggleGroup { group_index: 2 },
        SkillEditPreview::ToggleGem {
            group_index: 0,
            gem_index: 1,
        },
        SkillEditPreview::ChooseGem {
            group_index: 0,
            gem_index: 2,
            gem_id: "Gems/BigBolt".to_owned(),
        },
    ];
    for edit in missing {
        assert!(matches!(
            state.preview_skill_edit(edit),
            Err(BuildError::NotFound(_))
        ));
    }
    Ok(())
}
