//! Tauri commands that edit the active build, preview passive nodes, and export.
//!
//! Each edit returns the updated [`BuildView`], so one round trip refreshes the whole UI.

use pob_app::{AppError, AppState, GemPick, NodeDiffPreview};
use pob_core::Game;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking, view_of};

#[cfg(test)]
mod history_tests;
pub(crate) mod jewels;

#[cfg(test)]
mod imbued_tests;
#[cfg(test)]
mod jewels_tests;
pub(crate) mod sets;
#[cfg(test)]
mod sets_tests;
#[cfg(test)]
mod skill_part_tests;

/// A config value sent by the UI.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ConfigValuePayload {
    /// A boolean option.
    Bool {
        /// New value.
        value: bool,
    },
    /// A number option.
    Number {
        /// New value.
        value: f64,
    },
    /// A text option, such as the enemy boss tier or custom modifier lines.
    Text {
        /// New value.
        value: String,
    },
}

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
    fn edit<T>(
        &self,
        edit: impl FnOnce(&mut AppState) -> Result<T, AppError>,
    ) -> Result<BuildView, String> {
        let mut state = self.lock()?;
        edit(&mut state).map_err(|err| err.to_string())?;
        view_of(&state)?.ok_or_else(|| AppError::NoActiveBuild.to_string())
    }

    pub(crate) fn toggle_passive_node(&self, node_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_passive_node(node_id))
    }

    pub(crate) fn preview_node_toggle(&self, node_id: u32) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_node_toggle(node_id)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn allocate_passive_nodes(&self, node_ids: &[u32]) -> Result<BuildView, String> {
        self.edit(|state| state.allocate_passive_nodes(node_ids))
    }

    pub(crate) fn set_mastery_effect(
        &self,
        node_id: u32,
        effect_id: Option<u32>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_mastery_effect(node_id, effect_id))
    }

    pub(crate) fn preview_nodes_allocation(
        &self,
        node_ids: &[u32],
    ) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_nodes_allocation(node_ids)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn new_build(&self, game: Game) -> Result<BuildView, String> {
        self.edit(|state| state.new_build(game))
    }

    pub(crate) fn set_build_header(
        &self,
        level: u32,
        class_name: &str,
        ascendancy_name: Option<String>,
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
        level: u32,
        quality: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.add_gem(group_index, pick, level, quality))
    }

    pub(crate) fn remove_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.remove_gem(group_index, gem_index))
    }

    pub(crate) fn update_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        level: Option<u32>,
        quality: Option<u32>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_gem(group_index, gem_index, level, quality))
    }

    pub(crate) fn set_gem_skill_part(
        &self,
        group_index: usize,
        gem_index: usize,
        skill_part: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_gem_skill_part(group_index, gem_index, skill_part))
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

    pub(crate) fn set_config_input(
        &self,
        name: String,
        value: ConfigValuePayload,
    ) -> Result<BuildView, String> {
        self.edit(|state| match value {
            ConfigValuePayload::Bool { value } => state.set_config_bool(name, value),
            ConfigValuePayload::Number { value } => state.set_config_number(name, value),
            ConfigValuePayload::Text { value } => state.set_config_text(&name, &value),
        })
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
pub(crate) async fn toggle_passive_node(
    node_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.toggle_passive_node(node_id)).await
}

#[tauri::command]
pub(crate) async fn preview_node_toggle(
    node_id: u32,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| desktop.preview_node_toggle(node_id)).await
}

#[tauri::command]
pub(crate) async fn allocate_passive_nodes(
    node_ids: Vec<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.allocate_passive_nodes(&node_ids)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_mastery_effect(
    node_id: u32,
    effect_id: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_mastery_effect(node_id, effect_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_nodes_allocation(
    node_ids: Vec<u32>,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_nodes_allocation(&node_ids)
    })
    .await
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
    level: u32,
    class_name: String,
    ascendancy_name: Option<String>,
    bandit: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_build_header(level, &class_name, ascendancy_name, bandit)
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
    level: u32,
    quality: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        let pick = GemPick {
            name: &name_spec,
            gem_id: gem_id.as_deref(),
            skill_id: skill_id.as_deref(),
        };
        desktop.add_gem(group_index, &pick, level, quality)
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
pub(crate) async fn update_gem(
    group_index: usize,
    gem_index: usize,
    level: Option<u32>,
    quality: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_gem(group_index, gem_index, level, quality)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_gem_skill_part(
    group_index: usize,
    gem_index: usize,
    skill_part: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_gem_skill_part(group_index, gem_index, skill_part)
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
pub(crate) async fn set_config_input(
    name: String,
    value: ConfigValuePayload,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_config_input(name, value)).await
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
