//! Tauri commands that update gem and skill group calculation controls, and that reorder,
//! duplicate, and paste skill groups.

use pob_app::{GemUpdate, MonsterLibrary, SkillChoicesUpdate, SkillGroupPaste, SkillGroupUpdate};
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
            edit::skills::update_gem,
            edit::skills::update_main_skill_choices,
            edit::skills::update_calcs_skill_choices,
            edit::skills::set_monster_library,
            edit::skills::update_skill_group,
            edit::skills::move_skill_group,
            edit::skills::duplicate_skill_group,
            edit::skills::paste_skill_group,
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
