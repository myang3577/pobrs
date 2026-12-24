//! The build whose main skill the controls show and change, and the names of the controls.

use std::sync::Arc;

use gpui::{App, Entity};
use pob_build::{SkillChoicesUpdate, SkillGroupUpdate};
use pob_data_gen::item_art::ItemArtManifest;
use pob_session::BuildView;
use pob_session::edit::sets::compare::ComparedEdit;

use crate::assets::item_art::item_art_manifest;
use crate::session::SessionController;
use crate::tabs::compare::ComparedBuilds;

/// The build whose main skill the controls show and change.
#[derive(Clone)]
pub(crate) enum MainSkillTarget {
    /// The active build: the sidebar.
    Active(Entity<SessionController>),
    /// The build that the Compare tab shows.
    Compared(Entity<ComparedBuilds>),
}

impl MainSkillTarget {
    /// The build of the target.
    pub(super) fn build<'a>(&self, cx: &'a App) -> Option<&'a BuildView> {
        match self {
            Self::Active(session) => session.read(cx).build(),
            Self::Compared(model) => model.read(cx).compared(),
        }
    }

    /// The art manifest of the game of the target.
    pub(super) fn art(&self, cx: &App) -> Option<Arc<ItemArtManifest>> {
        let session = match self {
            Self::Active(session) => session,
            Self::Compared(model) => model.read(cx).session(),
        };
        item_art_manifest(session.read(cx).build_session(), self.build(cx)?.game)
    }

    /// Selects the 1-based main socket group.
    pub(super) fn set_main_socket_group(&self, group: u32, cx: &mut App) {
        match self {
            Self::Active(session) => session.update(cx, |s, cx| s.set_main_socket_group(group, cx)),
            Self::Compared(model) => model.update(cx, |model, cx| {
                model.edit(ComparedEdit::MainSocketGroup { group }, cx);
            }),
        }
    }

    /// Selects the 1-based active skill of the group at `group_index`.
    pub(super) fn set_main_active_skill(&self, group_index: usize, active: u32, cx: &mut App) {
        match self {
            Self::Active(session) => {
                let patch = SkillGroupUpdate {
                    main_active_skill: Some(active),
                    ..SkillGroupUpdate::default()
                };
                session.update(cx, |s, cx| s.update_skill_group(group_index, patch, cx));
            }
            Self::Compared(model) => model.update(cx, |model, cx| {
                let edit = ComparedEdit::MainActiveSkill {
                    group_index,
                    active_skill: active,
                };
                model.edit(edit, cx);
            }),
        }
    }

    /// Changes the choices of the main skill.
    pub(super) fn update_choices(&self, choices: SkillChoicesUpdate, cx: &mut App) {
        match self {
            Self::Active(session) => {
                session.update(cx, |session, cx| {
                    session.update_main_skill_choices(choices, cx);
                });
            }
            Self::Compared(model) => model.update(cx, |model, cx| {
                model.edit(ComparedEdit::MainSkill { choices }, cx);
            }),
        }
    }
}

/// The element IDs, the accessible names, and the list widths of the controls.
#[derive(Clone, Copy)]
pub(crate) struct MainSkillNames {
    /// Start of the element IDs, for example `sidebar`.
    pub(crate) id: &'static str,
    /// Accessible name of the socket group list, for example `Main skill`.
    pub(crate) group: &'static str,
    /// Accessible name of the active skill list, for example `Main active skill`.
    pub(crate) active_skill: &'static str,
    /// Start of the accessible names of the skill choices, for example `Main skill`.
    pub(crate) choices: &'static str,
    /// Most width of a list that fits its widest option, as a native drop-down. `None` lets the
    /// caller size the lists.
    pub(crate) fit_lists: Option<f32>,
}

impl MainSkillNames {
    /// The names of the sidebar controls.
    pub(crate) const SIDEBAR: Self = Self {
        id: "sidebar",
        group: "Main skill",
        active_skill: "Main active skill",
        choices: "Main skill",
        fit_lists: None,
    };

    /// The names of the controls of the compared build in the Compare tab.
    pub(crate) const COMPARED: Self = Self {
        id: "compare",
        group: "Compared main skill",
        active_skill: "Compared main active skill",
        choices: "Compared skill",
        fit_lists: Some(crate::tabs::compare::bars::LIST_MAX_WIDTH),
    };
}
