//! Tauri commands that edit the active build, preview passive nodes, and export.
//!
//! Each edit returns the updated [`BuildView`], so one round trip refreshes the whole UI.

use pob_app::{AppError, AppState, GemPick};
use pob_core::Game;
use serde::Serialize;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

pub(crate) mod config;
#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod history_tests;

#[cfg(test)]
mod imbued_tests;
pub(crate) mod items;
pub(crate) mod party;
pub(crate) mod passive;
#[cfg(test)]
mod passive_tests;
pub(crate) mod sets;
pub(crate) mod skills;
#[cfg(test)]
mod skills_tests;
pub(crate) mod tree_choices;
pub(crate) mod tree_specs;

pub use config::ConfigValuePayload;

/// The active build in both export formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportedBuild {
    /// `PoB` build XML.
    pub xml: String,
    /// `PoB` share code of the XML.
    pub share_code: String,
}

impl DesktopState {
    /// Applies an edit, then returns the view of the edited build.
    ///
    /// The edit stays when the calculation of the view fails, because the build is still valid.
    pub(crate) fn edit<T>(
        &self,
        edit: impl FnOnce(&mut AppState) -> Result<T, AppError>,
    ) -> Result<BuildView, String> {
        let mut state = self.lock()?;
        edit(&mut state).map_err(|err| err.to_string())?;
        self.view_of(&state)?
            .ok_or_else(|| AppError::NoActiveBuild.to_string())
    }

    pub(crate) fn new_build(&self, game: Game) -> Result<BuildView, String> {
        self.edit(|state| {
            state.new_build(game)?;
            self.remember_last_build(state);
            Ok(())
        })
    }

    pub(crate) fn set_build_header(
        &self,
        level: Option<u32>,
        class_name: &str,
        ascendancy_name: Option<&str>,
        bandit: Option<String>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_build_header(level, class_name, ascendancy_name, bandit))
    }

    pub(crate) fn set_character_choices(
        &self,
        bandit: Option<&str>,
        pantheon_major: Option<&str>,
        pantheon_minor: Option<&str>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_character_choices(bandit, pantheon_major, pantheon_minor))
    }

    pub(crate) fn set_main_socket_group(
        &self,
        main_socket_group: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_main_socket_group(main_socket_group))
    }

    pub(crate) fn equip_custom_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.equip_custom_item(slot, raw_text))
    }

    pub(crate) fn update_item_text(&self, slot: &str, raw_text: &str) -> Result<BuildView, String> {
        self.edit(|state| state.update_item_text(slot, raw_text))
    }

    pub(crate) fn unequip_slot(&self, slot: &str) -> Result<BuildView, String> {
        self.edit(|state| state.unequip_slot(slot))
    }

    pub(crate) fn toggle_flask(&self, slot: &str) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_flask(slot))
    }

    pub(crate) fn add_skill_group(
        &self,
        label: Option<String>,
        slot: Option<String>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.add_skill_group(label, slot))
    }

    pub(crate) fn remove_skill_group(&self, group_index: usize) -> Result<BuildView, String> {
        self.edit(|state| state.remove_skill_group(group_index))
    }

    pub(crate) fn add_gem(
        &self,
        group_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.add_gem(group_index, pick))
    }

    pub(crate) fn replace_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.replace_gem(group_index, gem_index, pick))
    }

    pub(crate) fn remove_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.remove_gem(group_index, gem_index))
    }

    pub(crate) fn set_skill_group_full_dps(
        &self,
        group_index: usize,
        include_in_full_dps: bool,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_skill_group_full_dps(group_index, include_in_full_dps))
    }

    pub(crate) fn set_imbued_support(
        &self,
        group_index: usize,
        imbued_support: Option<String>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_imbued_support(group_index, imbued_support))
    }

    pub(crate) fn toggle_skill_group(&self, group_index: usize) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_skill_group(group_index))
    }

    pub(crate) fn toggle_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_gem(group_index, gem_index))
    }

    pub(crate) fn update_notes(&self, notes: String) -> Result<BuildView, String> {
        self.edit(|state| state.update_notes(notes))
    }

    pub(crate) fn undo_build(&self) -> Result<BuildView, String> {
        self.edit(AppState::undo)
    }

    pub(crate) fn redo_build(&self) -> Result<BuildView, String> {
        self.edit(AppState::redo)
    }

    pub(crate) fn export_build(&self) -> Result<ExportedBuild, String> {
        let xml = self
            .lock()?
            .export_build_xml()
            .map_err(|err| err.to_string())?;
        let share_code = pob_core::codec::encode_share_code(&xml)
            .map_err(|err| AppError::ShareCode(err).to_string())?;
        Ok(ExportedBuild { xml, share_code })
    }
}

#[tauri::command]
pub(crate) async fn new_build(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.new_build(game)).await
}

#[tauri::command]
pub(crate) async fn set_build_header(
    level: Option<u32>,
    class_name: String,
    ascendancy_name: Option<String>,
    bandit: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_build_header(level, &class_name, ascendancy_name.as_deref(), bandit)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_character_choices(
    bandit: Option<String>,
    pantheon_major: Option<String>,
    pantheon_minor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_character_choices(
            bandit.as_deref(),
            pantheon_major.as_deref(),
            pantheon_minor.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_main_socket_group(
    main_socket_group: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_main_socket_group(main_socket_group)
    })
    .await
}

#[tauri::command]
pub(crate) async fn equip_custom_item(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.equip_custom_item(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_item_text(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_item_text(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn unequip_slot(
    slot: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.unequip_slot(&slot)).await
}

#[tauri::command]
pub(crate) async fn toggle_flask(
    slot: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.toggle_flask(&slot)).await
}

#[tauri::command]
pub(crate) async fn add_skill_group(
    label: Option<String>,
    slot: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_skill_group(label, slot)).await
}

#[tauri::command]
pub(crate) async fn remove_skill_group(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.remove_skill_group(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_gem(
    group_index: usize,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_gem(
            group_index,
            &gem_pick(&name_spec, gem_id.as_deref(), skill_id.as_deref()),
        )
    })
    .await
}

/// The gem that a gem combobox picked, by its name and ids.
const fn gem_pick<'a>(
    name_spec: &'a str,
    gem_id: Option<&'a str>,
    skill_id: Option<&'a str>,
) -> GemPick<'a> {
    GemPick {
        name: name_spec,
        gem_id,
        skill_id,
    }
}

#[tauri::command]
pub(crate) async fn replace_gem(
    group_index: usize,
    gem_index: usize,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        let pick = gem_pick(&name_spec, gem_id.as_deref(), skill_id.as_deref());
        desktop.replace_gem(group_index, gem_index, &pick)
    })
    .await
}

#[tauri::command]
pub(crate) async fn remove_gem(
    group_index: usize,
    gem_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.remove_gem(group_index, gem_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_skill_group_full_dps(
    group_index: usize,
    include_in_full_dps: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_skill_group_full_dps(group_index, include_in_full_dps)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_imbued_support(
    group_index: usize,
    imbued_support: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_imbued_support(group_index, imbued_support)
    })
    .await
}

#[tauri::command]
pub(crate) async fn toggle_skill_group(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_skill_group(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn toggle_gem(
    group_index: usize,
    gem_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_gem(group_index, gem_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_notes(
    notes: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.update_notes(notes)).await
}

#[tauri::command]
pub(crate) async fn undo_build(state: State<'_, DesktopState>) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::undo_build).await
}

#[tauri::command]
pub(crate) async fn redo_build(state: State<'_, DesktopState>) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::redo_build).await
}

#[tauri::command]
pub(crate) async fn export_build(state: State<'_, DesktopState>) -> Result<ExportedBuild, String> {
    run_blocking(state, DesktopState::export_build).await
}
