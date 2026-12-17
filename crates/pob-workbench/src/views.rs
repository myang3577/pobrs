//! Desktop build and calculation views.

mod build;
mod stats;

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
pub use session_view::SessionView;
pub use stats::{DeltaDirection, NonFiniteKind};

pub(crate) use build::build_view;
pub(crate) use items::cache::ItemViewCache;
pub use items::display::DisplayItemView;
use items::item_title;
pub(crate) use stats::split_stats;

/// Picks the entry with the active id. Falls back to the first entry, as upstream does.
fn active_by_id<T>(entries: &[T], active: u32, id: impl Fn(&T) -> u32) -> Option<&T> {
    entries
        .iter()
        .find(|entry| id(entry) == active)
        .or_else(|| entries.first())
}
