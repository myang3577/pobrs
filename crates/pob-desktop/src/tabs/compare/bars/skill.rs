//! The main skill of the compared build: its socket group, active skill, and choices.

use gpui::{Context, IntoElement, prelude::*};

use super::{field, field_cell, fields, probe};
use crate::sidebar::main_skill::MainSkillControls;
use crate::tabs::compare::CompareTab;

/// The fields of the main skill of the compared build. A list with one option shows disabled, and
/// the active skill list shows when the group has more than one active skill.
pub(super) fn render(controls: &MainSkillControls, cx: &Context<CompareTab>) -> impl IntoElement {
    let choices = controls
        .target_build(cx)
        .and_then(|build| build.skill_choices.clone());
    let stages = choices.as_ref().is_some_and(|c| c.stages.is_some());
    let mines = choices.as_ref().is_some_and(|c| c.mines.is_some());
    let minion = choices.as_ref().is_some_and(|c| c.minion.is_some());
    let minion_skill = minion && controls.minion_skill_count > 0;
    let lists = [
        (
            controls.active_skill_count > 1,
            &controls.active_skill_select,
        ),
        (controls.stat_set_count > 0, &controls.stat_set_select),
        (controls.part_count > 1, &controls.part_select),
        (minion, &controls.minion_select),
        (minion_skill, &controls.minion_skill_select),
        (
            minion_skill && controls.minion_stat_set_count > 0,
            &controls.minion_stat_set_select,
        ),
    ];
    let counts = [
        (stages, "Stages", &controls.stages_field),
        (mines, "Mines", &controls.mines_field),
    ];
    fields()
        .child(field(
            "Main skill",
            probe("compare-skill-bar-group", controls.group_select.clone()),
            cx,
        ))
        .children(
            lists
                .into_iter()
                .filter(|(shown, _)| *shown)
                .map(|(_, select)| field_cell(select.clone())),
        )
        .children(
            counts
                .into_iter()
                .filter(|(shown, ..)| *shown)
                .map(|(_, label, count)| field(label, count.clone(), cx)),
        )
}
