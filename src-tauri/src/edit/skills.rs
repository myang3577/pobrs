//! Tauri commands that update gem and skill group calculation controls.

use pob_app::{GemUpdate, SkillGroupUpdate};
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
