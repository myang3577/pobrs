//! Tauri commands that update gem and skill group calculation controls, that reorder, paste,
//! and delete all skill groups, that set the Gem Options, and that preview the stat changes of a
//! skill group or gem edit.

use pob_app::{
    GemUpdate, MonsterLibrary, SkillChoicesUpdate, SkillEditPreview, SkillGroupPaste,
    SkillGroupUpdate, StatDelta,
};
use pob_core::build_xml::GemOptions;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// Makes the handler of the given commands and of the commands for gems and skill groups.
macro_rules! with_skill_commands {
    ($($command:tt)*) => {
        with_build_file_commands![
            $($command)*
            gems::list_gems,
            gems::list_monsters,
            gems::rank_gems,
            gems::get_gem_tooltip,
            gems::get_chosen_gem_level,
            gems::get_skill_group_gem_states,
            edit::skills::update_gem,
            edit::skills::update_main_skill_choices,
            edit::skills::update_calcs_skill_choices,
            edit::skills::set_monster_library,
            edit::skills::update_skill_group,
            edit::skills::move_skill_group,
            edit::skills::paste_skill_group,
            edit::skills::remove_all_skill_groups,
            edit::skills::set_gem_options,
            edit::skills::optimise_sockets,
            edit::skills::preview_skill_edit,
        ]
    };
}
pub(crate) use with_skill_commands;

impl DesktopState {
    pub(crate) fn update_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        patch: GemUpdate,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_gem(group_index, gem_index, patch))
    }

    pub(crate) fn update_main_skill_choices(
        &self,
        choices: &SkillChoicesUpdate,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_main_skill_choices(choices))
    }

    pub(crate) fn update_calcs_skill_choices(
        &self,
        group_index: usize,
        active_skill: Option<u32>,
        choices: &SkillChoicesUpdate,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_calcs_skill_choices(group_index, active_skill, choices))
    }

    pub(crate) fn set_monster_library(
        &self,
        library: MonsterLibrary,
        ids: Vec<String>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_monster_library(library, ids))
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

    pub(crate) fn paste_skill_group(&self, paste: SkillGroupPaste) -> Result<BuildView, String> {
        self.edit(|state| state.paste_skill_group(paste))
    }

    pub(crate) fn remove_all_skill_groups(&self) -> Result<BuildView, String> {
        self.edit(pob_app::AppState::remove_all_skill_groups)
    }

    pub(crate) fn optimise_sockets(&self, group_index: usize) -> Result<BuildView, String> {
        self.edit(|state| state.optimise_sockets(group_index))
    }

    pub(crate) fn set_gem_options(&self, options: GemOptions) -> Result<BuildView, String> {
        self.edit(|state| state.set_gem_options(options))
    }

    pub(crate) fn preview_skill_edit(
        &self,
        edit: SkillEditPreview,
    ) -> Result<Vec<StatDelta>, String> {
        let state = self.lock()?;
        state
            .preview_skill_edit(edit)
            .map_err(|err| err.to_string())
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
pub(crate) async fn update_main_skill_choices(
    choices: SkillChoicesUpdate,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_main_skill_choices(&choices)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_calcs_skill_choices(
    group_index: usize,
    active_skill: Option<u32>,
    choices: SkillChoicesUpdate,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_calcs_skill_choices(group_index, active_skill, &choices)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_monster_library(
    library: MonsterLibrary,
    ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_monster_library(library, ids)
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
pub(crate) async fn paste_skill_group(
    paste: SkillGroupPaste,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.paste_skill_group(paste)).await
}

#[tauri::command]
pub(crate) async fn remove_all_skill_groups(
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::remove_all_skill_groups).await
}

#[tauri::command]
pub(crate) async fn set_gem_options(
    options: GemOptions,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_gem_options(options)).await
}

#[tauri::command]
pub(crate) async fn optimise_sockets(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.optimise_sockets(group_index)).await
}

#[tauri::command]
pub(crate) async fn preview_skill_edit(
    edit: SkillEditPreview,
    state: State<'_, DesktopState>,
) -> Result<Vec<StatDelta>, String> {
    run_blocking(state, move |desktop| desktop.preview_skill_edit(edit)).await
}
