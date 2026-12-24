//! The tools of a tree page: the groups that float over the canvas, the frame of the panel at its
//! right, and the state of the tree set select, the compared tree set, the reset, the tree
//! version, the `PoE` 2 allocation mode, and the node power.

pub(crate) mod alloc_mode;
pub(crate) mod float;
pub(crate) mod panel;
pub(crate) mod power;
pub(crate) mod power_controls;
pub(crate) mod power_stats;
pub(crate) mod reset;
pub(crate) mod spec_compare;
pub(crate) mod spec_select;
pub(crate) mod version;

use gpui::{App, Context, Entity, prelude::*};
use rubigo::{Select, SelectEntry};

/// A select without entries. Its owner sets the entries when a build shows.
fn empty_select<V: 'static>(
    id: &'static str,
    aria_label: &'static str,
    cx: &mut Context<V>,
) -> Entity<Select> {
    cx.new(|cx| Select::new(id, Vec::new(), cx).aria_label(aria_label))
}

/// Clears `select` entries when `last_labels` is non-empty.
fn clear_select_labels(select: &Entity<Select>, last_labels: &mut Vec<String>, cx: &mut App) {
    if !last_labels.is_empty() {
        last_labels.clear();
        select.update(cx, |s, cx| s.set_entries(Vec::new(), cx));
    }
}

/// Updates `select` entries only when `labels` changed, and synchronizes `selected`.
fn sync_select_labels(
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
