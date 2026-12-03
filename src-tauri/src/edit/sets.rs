//! Tauri commands that switch the active tree spec, item set, skill set, and config set.

use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn set_active_spec(&self, spec_index: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_spec(spec_index))
    }

    pub(crate) fn set_active_item_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_item_set(set_id))
    }

    pub(crate) fn set_weapon_swap(&self, use_second_weapon_set: bool) -> Result<BuildView, String> {
        self.edit(|state| state.set_weapon_swap(use_second_weapon_set))
    }

    pub(crate) fn set_active_skill_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_skill_set(set_id))
    }

    pub(crate) fn set_active_config_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_config_set(set_id))
    }
}

#[tauri::command]
pub(crate) async fn set_active_spec(
    spec_index: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_active_spec(spec_index)).await
}

#[tauri::command]
pub(crate) async fn set_active_item_set(
    set_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_active_item_set(set_id)).await
}

#[tauri::command]
pub(crate) async fn set_weapon_swap(
    use_second_weapon_set: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_weapon_swap(use_second_weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_active_skill_set(
    set_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_active_skill_set(set_id)).await
}

#[tauri::command]
pub(crate) async fn set_active_config_set(
    set_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_active_config_set(set_id)).await
}
