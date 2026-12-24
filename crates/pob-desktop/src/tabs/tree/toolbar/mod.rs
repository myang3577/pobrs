//! The tools of a tree page: the points, the `PoE` 2 allocation mode, the update of an older tree,
//! the tree set select, the compared tree set, the reset, the node power, and the frame of the
//! panel at the right of the canvas.

pub(crate) mod alloc_mode;
pub(crate) mod panel;
pub(crate) mod points;
pub(crate) mod power;
pub(crate) mod power_controls;
pub(crate) mod power_stats;
pub(crate) mod reset;
mod segments;
pub(crate) mod spec_compare;
pub(crate) mod spec_select;
mod version;

use gpui::{App, Context, Entity, Pixels, prelude::*, px};
use rubigo::{Select, SelectEntry};

/// The widest that a toolbar set or loadout select grows for a long name.
pub(crate) const SELECT_MAX_WIDTH: Pixels = px(200.);

/// A select without entries. Its owner sets the entries when a build shows.
pub(crate) fn empty_select<V: 'static>(
    id: &'static str,
    aria_label: &'static str,
    cx: &mut Context<V>,
) -> Entity<Select> {
    cx.new(|cx| Select::new(id, Vec::new(), cx).aria_label(aria_label))
}

/// Clears `select` entries when `last_labels` is non-empty.
pub(crate) fn clear_select_labels(
    select: &Entity<Select>,
    last_labels: &mut Vec<String>,
    cx: &mut App,
) {
    if !last_labels.is_empty() {
        last_labels.clear();
        select.update(cx, |s, cx| s.set_entries(Vec::new(), cx));
    }
}

/// Updates `select` entries only when `labels` changed, and synchronizes `selected`.
pub(crate) fn sync_select_labels(
    select: &Entity<Select>,
    last_labels: &mut Vec<String>,
    labels: Vec<String>,
    selected: Option<usize>,
    cx: &mut App,
) {
    if *last_labels != labels {
        let entries = labels.iter().cloned().map(SelectEntry::option).collect();
        select.update(cx, |s, cx| s.set_entries(entries, cx));
        *last_labels = labels;
    }
    select.update(cx, |s, cx| s.set_selected(selected, cx));
}
