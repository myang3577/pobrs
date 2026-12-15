//! Tauri commands that switch and manage tree specs, item sets, skill sets, and config sets, and
//! the commands of the compared builds of the Compare tab.

pub(crate) mod compare;

use pob_app::{LoadoutEdit, LoadoutSelection, SetKind};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn set_active_spec(&self, spec_index: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_spec(spec_index))
    }

    pub(crate) fn set_active_item_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_item_set(set_id))
    }

    pub(crate) fn set_weapon_set(&self, weapon_set: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_weapon_set(weapon_set))
    }

    pub(crate) fn set_active_skill_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_skill_set(set_id))
    }

    pub(crate) fn set_active_config_set(&self, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_active_config_set(set_id))
    }

    /// Selects the sets of a loadout in one undoable edit.
    pub(crate) fn switch_loadout(&self, selection: LoadoutSelection) -> Result<BuildView, String> {
        self.edit(|state| state.switch_loadout(selection))
    }

    /// Creates, renames, copies, customizes, deletes, or reorders a loadout in one undoable edit.
    pub(crate) fn edit_loadout(&self, edit: LoadoutEdit) -> Result<BuildView, String> {
        self.edit(|state| state.edit_loadout(edit))
    }

    pub(crate) fn create_set(
        &self,
        kind: SetKind,
        title: Option<String>,
        activate: bool,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.create_set(kind, title, activate))
    }

    pub(crate) fn duplicate_set(
        &self,
        kind: SetKind,
        set_id: u32,
        title: Option<String>,
        activate: bool,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.duplicate_set(kind, set_id, title, activate))
    }

    pub(crate) fn rename_set(
        &self,
        kind: SetKind,
        set_id: u32,
        title: String,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.rename_set(kind, set_id, title))
    }

    pub(crate) fn move_set(&self, kind: SetKind, from: u32, to: u32) -> Result<BuildView, String> {
        self.edit(|state| state.move_set(kind, from, to))
    }

    pub(crate) fn delete_set(&self, kind: SetKind, set_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.delete_set(kind, set_id))
    }

    pub(crate) fn convert_tree_spec(
        &self,
        version: &str,
        keep_original: bool,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.convert_tree_spec(version, keep_original))
    }

    pub(crate) fn convert_all_tree_specs(&self, version: &str) -> Result<BuildView, String> {
        self.edit(|state| state.convert_all_tree_specs(version))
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
pub(crate) async fn set_weapon_set(
    weapon_set: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_weapon_set(weapon_set)).await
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

#[tauri::command]
pub(crate) async fn switch_loadout(
    selection: LoadoutSelection,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.switch_loadout(selection)).await
}

#[tauri::command]
pub(crate) async fn edit_loadout(
    edit: LoadoutEdit,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.edit_loadout(edit)).await
}

#[tauri::command]
pub(crate) async fn create_set(
    kind: SetKind,
    title: Option<String>,
    activate: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.create_set(kind, title, activate)
    })
    .await
}

#[tauri::command]
pub(crate) async fn duplicate_set(
    kind: SetKind,
    set_id: u32,
    title: Option<String>,
    activate: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.duplicate_set(kind, set_id, title, activate)
    })
    .await
}

#[tauri::command]
pub(crate) async fn rename_set(
    kind: SetKind,
    set_id: u32,
    title: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.rename_set(kind, set_id, title)
    })
    .await
}

#[tauri::command]
pub(crate) async fn move_set(
    kind: SetKind,
    from: u32,
    to: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.move_set(kind, from, to)).await
}

#[tauri::command]
pub(crate) async fn delete_set(
    kind: SetKind,
    set_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.delete_set(kind, set_id)).await
}

/// Converts the active tree spec to another tree version.
#[tauri::command]
pub(crate) async fn convert_tree_spec(
    version: String,
    keep_original: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.convert_tree_spec(&version, keep_original)
    })
    .await
}

/// Converts every tree spec of another tree version to `version`.
#[tauri::command]
pub(crate) async fn convert_all_tree_specs(
    version: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.convert_all_tree_specs(&version)
    })
    .await
}

#[cfg(test)]
mod tests;
