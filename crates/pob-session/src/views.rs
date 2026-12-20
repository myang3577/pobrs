//! Desktop build and calculation views.

mod build;
mod delta;

/// Calculation and sidebar stat views.
pub mod breakdown;
/// Calcs tab layout, search, skill selection, and breakdown pictures.
pub mod calcs_tab;
/// Compare tab view models.
pub mod compare;
/// Configuration catalog and editor view models.
pub mod config_tab;
/// Configuration view types.
pub mod config_views;
/// Item pool and display item views and edits.
pub mod items;
/// Socketed jewel views.
pub mod jewel_views;
/// Passive node overrides.
pub mod override_views;
/// Party views.
pub mod party_view;
pub(crate) mod session_view;
/// Set and loadout views.
pub mod set_views;
/// Gem and socket group views.
pub mod skill_views;
/// Passive tree node, choice, and cluster jewel views.
pub mod tree;

pub use build::{BuildPlannerView, BuildView};
pub use delta::DeltaDirection;
pub use session_view::SessionView;

pub(crate) use build::build_view;
pub(crate) use items::cache::ItemViewCache;
pub use items::display::DisplayItemView;
use items::item_title;

/// The 0-based index of the 1-based position `position` in a list of `len` entries, such as
/// `main_socket_group` or `main_active_skill`. A position out of range selects the first or the
/// last entry, as upstream does. `0` when the list is empty.
#[must_use]
pub fn one_based_index(position: u32, len: usize) -> usize {
    usize::try_from(position).unwrap_or(1).clamp(1, len.max(1)) - 1
}

/// Picks the entry with the active id. Falls back to the first entry, as upstream does.
pub(crate) fn active_by_id<T>(entries: &[T], active: u32, id: impl Fn(&T) -> u32) -> Option<&T> {
    entries
        .iter()
        .find(|entry| id(entry) == active)
        .or_else(|| entries.first())
}
