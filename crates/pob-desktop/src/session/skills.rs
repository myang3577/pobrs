//! Serialized skill, gem, gem-option, monster-library, and planner-note edit commands for
//! [`SessionController`].

use gpui::Context;
use pob_build::{
    GemPick, GemUpdate, MonsterLibrary, PlannerNoteTarget, SkillGroupPaste, SkillGroupUpdate,
};
use pob_core::build_xml::GemOptions;

use super::{EditOutcome, SessionController};

/// Owned gem pick for async `add_gem` / `replace_gem` edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedGemPick {
    /// Gem display name.
    pub name: String,
    /// Optional gem ID.
    pub gem_id: Option<String>,
    /// Optional granted skill ID.
    pub skill_id: Option<String>,
}

impl OwnedGemPick {
    /// Borrows this pick as a [`GemPick`].
    #[must_use]
    pub fn as_pick(&self) -> GemPick<'_> {
        GemPick {
            name: &self.name,
            gem_id: self.gem_id.as_deref(),
            skill_id: self.skill_id.as_deref(),
        }
    }
}

impl SessionController {
    /// Adds a new socket group and notifies `on_done` when complete.
    pub fn add_skill_group(
        &mut self,
        label: Option<String>,
        slot: Option<String>,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            move |session| session.add_skill_group(label, slot),
            on_done,
            cx,
        );
    }

    /// Removes the socket group at `group_index`.
    pub fn remove_skill_group(
        &mut self,
        group_index: usize,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            move |session| session.remove_skill_group(group_index),
            on_done,
            cx,
        );
    }

    /// Removes all removable socket groups in the active skill set.
    pub fn remove_all_skill_groups(
        &mut self,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            pob_session::BuildSession::remove_all_skill_groups,
            on_done,
            cx,
        );
    }

    /// Reorders a socket group from `from_index` to `to_index`.
    pub fn move_skill_group(
        &mut self,
        from_index: usize,
        to_index: usize,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            move |session| session.move_skill_group(from_index, to_index),
            on_done,
            cx,
        );
    }

    /// Pastes a socket group at the end of the active skill set.
    pub fn paste_skill_group(
        &mut self,
        paste: SkillGroupPaste,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(move |session| session.paste_skill_group(paste), on_done, cx);
    }

    /// Toggles the enabled state of `group_index`.
    pub fn toggle_skill_group(&mut self, group_index: usize, cx: &mut Context<Self>) {
        self.run_edit(move |session| session.toggle_skill_group(group_index), cx);
    }

    /// Sets whether `group_index` is included in Full DPS.
    pub fn set_skill_group_full_dps(
        &mut self,
        group_index: usize,
        include: bool,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.set_skill_group_full_dps(group_index, include),
            cx,
        );
    }

    /// Updates a socket group and invokes `on_done` with the outcome.
    pub fn update_skill_group_then(
        &mut self,
        group_index: usize,
        patch: SkillGroupUpdate,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            move |session| session.update_skill_group(group_index, patch),
            on_done,
            cx,
        );
    }

    /// Sets or clears the `PoE` 1 imbued support on `group_index`.
    pub fn set_imbued_support(
        &mut self,
        group_index: usize,
        imbued_support: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.set_imbued_support(group_index, imbued_support),
            cx,
        );
    }

    /// Rebuilds the equipped item's sockets to match the groups assigned to `group_index`.
    pub fn optimize_sockets(&mut self, group_index: usize, cx: &mut Context<Self>) {
        self.run_edit(move |session| session.optimize_sockets(group_index), cx);
    }

    /// Appends a gem to `group_index`.
    pub fn add_gem(&mut self, group_index: usize, pick: OwnedGemPick, cx: &mut Context<Self>) {
        self.run_edit(
            move |session| session.add_gem(group_index, &pick.as_pick()),
            cx,
        );
    }

    /// Replaces the gem at `(group_index, gem_index)`.
    pub fn replace_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        pick: OwnedGemPick,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.replace_gem(group_index, gem_index, &pick.as_pick()),
            cx,
        );
    }

    /// Removes the gem at `(group_index, gem_index)`.
    pub fn remove_gem(&mut self, group_index: usize, gem_index: usize, cx: &mut Context<Self>) {
        self.run_edit(
            move |session| session.remove_gem(group_index, gem_index),
            cx,
        );
    }

    /// Toggles the enabled state of the gem at `(group_index, gem_index)`.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize, cx: &mut Context<Self>) {
        self.run_edit(
            move |session| session.toggle_gem(group_index, gem_index),
            cx,
        );
    }

    /// Applies `patch` to the gem at `(group_index, gem_index)`.
    pub fn update_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        patch: GemUpdate,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.update_gem(group_index, gem_index, patch),
            cx,
        );
    }

    /// Updates the build's Gem Options.
    pub fn set_gem_options(&mut self, options: GemOptions, cx: &mut Context<Self>) {
        self.run_edit(move |session| session.set_gem_options(options), cx);
    }

    /// Saves the build's Specter or Beast library list in one undoable edit.
    pub fn set_monster_library(
        &mut self,
        library: MonsterLibrary,
        ids: Vec<String>,
        on_done: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            move |session| session.set_monster_library(library, ids),
            on_done,
            cx,
        );
    }

    /// Updates a `PoE` 2 `BuildPlanner` note on a gem or item slot.
    pub fn set_build_planner_note(
        &mut self,
        target: PlannerNoteTarget,
        note: String,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.set_build_planner_note(&target, note),
            cx,
        );
    }
}
