//! Set manager dialogs for passive trees, item sets (including shared item sets), skill sets,
//! and config sets.

mod core;
mod list;
pub mod manager;
mod menu;
mod prompt;
pub mod shared_items;
pub mod tree_specs;
pub mod tree_url;

use pob_build::SetKind;
use pob_session::BuildView;

pub(crate) use list::render_inline_error as render_error_box;
pub use manager::{SetManagerEvent, SetManagerModal};
pub use shared_items::ItemSetManagerModal;
pub use tree_specs::TreeSpecManagerModal;
pub use tree_url::{ExportTreeDialog, ImportTreeDialog, TreeUrlEvent};

use crate::widgets::sets::set_title;

/// Source list of a dragged set row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetSource {
    Build,
    Shared,
}

/// Drag payload for reordering sets or dragging item sets between the build and shared lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetDrag {
    pub(crate) source: SetSource,
    pub(crate) id: u32,
}

/// One display row inside a set manager list.
#[derive(Debug, Clone)]
pub(crate) struct SetListRow {
    pub(crate) id: u32,
    pub(crate) label: String,
    pub(crate) tooltip: Option<String>,
    pub(crate) current: bool,
}

/// Display metadata for a [`SetKind`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct SetMeta {
    pub(crate) plural_title: &'static str,
    pub(crate) singular_name: &'static str,
    pub(crate) list_label: &'static str,
    pub(crate) activate_on_create: bool,
}

impl SetMeta {
    #[must_use]
    pub(crate) const fn of(kind: SetKind) -> Self {
        match kind {
            SetKind::ConfigSet => Self {
                plural_title: "Config Sets",
                singular_name: "Config Set",
                list_label: "Config sets",
                activate_on_create: true,
            },
            SetKind::ItemSet => Self {
                plural_title: "Gear Sets",
                singular_name: "Gear Set",
                list_label: "Gear sets",
                activate_on_create: true,
            },
            SetKind::SkillSet => Self {
                plural_title: "Skill Sets",
                singular_name: "Skill Set",
                list_label: "Skill sets",
                activate_on_create: true,
            },
            SetKind::TreeSpec => Self {
                plural_title: "Passive Trees",
                singular_name: "Tree",
                list_label: "Passive trees",
                activate_on_create: false,
            },
        }
    }

    #[must_use]
    pub(crate) fn modal_title(self) -> String {
        format!("Manage {}", self.plural_title)
    }

    #[must_use]
    pub(crate) fn new_prompt_title(self, kind: SetKind) -> String {
        match kind {
            SetKind::TreeSpec => "New Tree".to_owned(),
            _ => format!("Create {}", self.singular_name),
        }
    }

    #[must_use]
    pub(crate) fn new_prompt_label(self, kind: SetKind) -> String {
        match kind {
            SetKind::TreeSpec => "Enter name for this passive tree:".to_owned(),
            _ => format!("Enter name for new {}:", self.singular_name.to_lowercase()),
        }
    }

    #[must_use]
    pub(crate) fn new_initial_value(self) -> String {
        format!("New {}", self.singular_name)
    }

    #[must_use]
    pub(crate) fn existing_prompt_label(self, kind: SetKind) -> String {
        match kind {
            SetKind::TreeSpec => "Enter name for this passive tree:".to_owned(),
            _ => format!("Enter name for this {}:", self.singular_name.to_lowercase()),
        }
    }

    #[must_use]
    pub(crate) fn copy_prompt_title(self) -> String {
        format!("Copy {}", self.singular_name)
    }

    #[must_use]
    pub(crate) fn rename_prompt_title(self) -> String {
        format!("Rename {}", self.singular_name)
    }

    #[must_use]
    pub(crate) fn delete_prompt_title(self) -> String {
        format!("Delete {}", self.singular_name)
    }

    #[must_use]
    pub(crate) const fn delete_detail(kind: SetKind) -> Option<&'static str> {
        match kind {
            SetKind::ItemSet => Some("This will not delete any items used by the set."),
            _ => None,
        }
    }
}

/// Computes a 1-based drop position from `target_id` in `row_ids`, appending to the end when
/// dropped onto the empty listbox background.
#[must_use]
pub(crate) fn drop_position(row_ids: &[u32], target_id: Option<u32>, row_count: usize) -> usize {
    target_id
        .and_then(|target| row_ids.iter().position(|&id| id == target))
        .map_or(row_count + 1, |ix| ix + 1)
}

/// Summary tuple `(id, title, optional slot tooltip)` for sets of `kind` in `build`.
#[must_use]
pub(crate) fn sets_in_build(
    build: &BuildView,
    kind: SetKind,
) -> (Vec<(u32, String, Option<String>)>, u32) {
    match kind {
        SetKind::TreeSpec => (
            build
                .sets
                .tree_specs
                .iter()
                .map(|spec| (spec.id, spec.title.clone(), None))
                .collect(),
            build.sets.active_spec,
        ),
        SetKind::ItemSet => (
            build
                .sets
                .item_sets
                .iter()
                .map(|set| {
                    let tip = (!set.slots.is_empty()).then(|| set.slots.join("\n"));
                    (set.id, set.title.clone(), tip)
                })
                .collect(),
            build.sets.active_item_set,
        ),
        SetKind::SkillSet => (
            build
                .sets
                .skill_sets
                .iter()
                .map(|set| (set.id, set.title.clone(), None))
                .collect(),
            build.sets.active_skill_set,
        ),
        SetKind::ConfigSet => (
            build
                .sets
                .config_sets
                .iter()
                .map(|set| (set.id, set.title.clone(), None))
                .collect(),
            build.sets.active_config_set,
        ),
    }
}

/// Builds default [`SetListRow`] entries for `kind` in `build`.
#[must_use]
pub(crate) fn default_set_rows(build: &BuildView, kind: SetKind) -> Vec<SetListRow> {
    let (items, active) = sets_in_build(build, kind);
    items
        .into_iter()
        .map(|(id, title, tooltip)| SetListRow {
            id,
            label: set_title(&title).to_owned(),
            tooltip,
            current: id == active,
        })
        .collect()
}
