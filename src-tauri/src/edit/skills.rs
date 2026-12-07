//! Tauri commands that update gem and skill group calculation controls, and that reorder,
//! duplicate, and paste skill groups.

use pob_app::{GemUpdate, SkillGroupPaste, SkillGroupUpdate};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn update_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        patch: GemUpdate,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_gem(group_index, gem_index, patch))
    }

    pub(crate) fn update_skill_group(
        &self,
        group_index: usize,
        patch: SkillGroupUpdate,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_skill_group(group_index, patch))
    }

    pub(crate) fn move_skill_group(
        &self,
        from_index: usize,
        to_index: usize,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.move_skill_group(from_index, to_index))
    }

    pub(crate) fn duplicate_skill_group(&self, group_index: usize) -> Result<BuildView, String> {
        self.edit(|state| state.duplicate_skill_group(group_index))
    }

    pub(crate) fn paste_skill_group(&self, paste: SkillGroupPaste) -> Result<BuildView, String> {
        self.edit(|state| state.paste_skill_group(paste))
    }
}

#[tauri::command]
pub(crate) async fn update_gem(
    group_index: usize,
    gem_index: usize,
    patch: GemUpdate,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_gem(group_index, gem_index, patch)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_skill_group(
    group_index: usize,
    patch: SkillGroupUpdate,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_skill_group(group_index, patch)
    })
    .await
}

#[tauri::command]
pub(crate) async fn move_skill_group(
    from_index: usize,
    to_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.move_skill_group(from_index, to_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn duplicate_skill_group(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.duplicate_skill_group(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn paste_skill_group(
    paste: SkillGroupPaste,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.paste_skill_group(paste)).await
}
