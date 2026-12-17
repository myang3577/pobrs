//! The main skill of the compared build: its socket group, active skill, and choices, with the
//! labels of upstream's bar (`Skill:`, `Stages:`, and `Mines:`).

use gpui::{Context, Entity, IntoElement, prelude::*, px};
use rubigo::NumberField;

use super::{bar, field, probe};
use crate::sidebar::main_skill::MainSkillControls;
use crate::tabs::compare::CompareTab;

/// Width of a count field (`.gem-number`).
const COUNT_WIDTH: f32 = 72.;

fn count(
    label: &'static str,
    field_entity: &Entity<NumberField>,
    cx: &Context<CompareTab>,
) -> impl IntoElement {
    field(
        label,
        gpui::div().w(px(COUNT_WIDTH)).child(field_entity.clone()),
        cx,
    )
}

/// The bar of the main skill of the compared build. A list with one option shows disabled, and
/// the active skill list shows when the group has more than one active skill.
pub(super) fn render(controls: &MainSkillControls, cx: &Context<CompareTab>) -> impl IntoElement {
    let choices = controls
        .target_build(cx)
        .and_then(|build| build.skill_choices.clone());
    let stages = choices.as_ref().is_some_and(|c| c.stages.is_some());
    let mines = choices.as_ref().is_some_and(|c| c.mines.is_some());
    let minion = choices.as_ref().is_some_and(|c| c.minion.is_some());
    bar(cx)
        .id("compare-skill-bar")
        .child(field(
            "Skill:",
            probe("compare-skill-bar-group", controls.group_select.clone()),
            cx,
        ))
        .when(controls.active_skill_count > 1, |bar| {
            bar.child(controls.active_skill_select.clone())
        })
        .when(controls.stat_set_count > 0, |bar| {
            bar.child(controls.stat_set_select.clone())
        })
        .when(controls.part_count > 1, |bar| {
            bar.child(controls.part_select.clone())
        })
        .when(stages, |bar| {
            bar.child(count("Stages:", &controls.stages_field, cx))
        })
        .when(mines, |bar| {
            bar.child(count("Mines:", &controls.mines_field, cx))
        })
        .when(minion, |bar| {
            bar.child(controls.minion_select.clone())
                .when(controls.minion_skill_count > 0, |bar| {
                    bar.child(controls.minion_skill_select.clone())
                })
                .when(
                    controls.minion_skill_count > 0 && controls.minion_stat_set_count > 0,
                    |bar| bar.child(controls.minion_stat_set_select.clone()),
                )
        })
}
