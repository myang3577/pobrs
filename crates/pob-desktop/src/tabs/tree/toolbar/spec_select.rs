//! Passive tree spec selector dropdown and hover spec tooltip.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Pixels, Styled, Subscription, div,
    prelude::*, px,
};
use pob_build::TreeSpecTooltip;
use pob_session::BuildView;
use pob_session::views::set_views::TreeSpecSummary;
use rubigo::{Select, SelectEvent, Theme};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{clear_select_labels, sync_select_labels};
use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::stat_deltas::{format_thousands, gold, render_stat_diff_section};

/// Label of the final entry in passive tree spec dropdowns.
pub(crate) const MANAGE_TREES_LABEL: &str = "Manage trees…";

/// The widest that the select grows for a long tree name.
const SELECT_MAX_WIDTH: Pixels = px(200.);

/// Formats a tree spec label for the spec selector and compare selector.
#[must_use]
pub(crate) fn spec_list_text(spec: &TreeSpecSummary) -> String {
    match &spec.older_version {
        Some(ver) => format!("[{ver}] {}", spec.title),
        None => spec.title.clone(),
    }
}

/// Cache key for spec tooltips (`build_generation`, `build_revision`, `spec_id`).
type TooltipCacheKey = (u64, u64, u32);

/// Shared cache read by the `Select::option_tooltip` closure.
#[derive(Default)]
struct SpecTooltipCache {
    generation: u64,
    revision: u64,
    spec_ids: Vec<u32>,
    loaded: FxHashMap<TooltipCacheKey, TreeSpecTooltip>,
    in_flight: FxHashSet<TooltipCacheKey>,
}

/// State of the Tree Spec selector dropdown.
pub(crate) struct SpecSelectState {
    select: Entity<Select>,
    cache: Rc<RefCell<SpecTooltipCache>>,
    last_labels: Vec<String>,
    _subscription: Subscription,
}

impl SpecSelectState {
    /// Creates the spec selector bound to `session`.
    pub(crate) fn new<V: 'static>(
        session: &Entity<SessionController>,
        on_manage: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let cache = Rc::new(RefCell::new(SpecTooltipCache::default()));
        let tip_cache = Rc::clone(&cache);
        let tip_session = session.clone();
        let owner = cx.entity().downgrade();

        let select = cx.new(|cx| {
            Select::new("tree-spec-select", Vec::new(), cx)
                .aria_label("Tree")
                .fit_widest_option(SELECT_MAX_WIDTH)
                .closed_tooltip(true)
                .option_tooltip(move |entry_ix, _, cx| {
                    option_tooltip_for_spec(entry_ix, &tip_cache, &tip_session, &owner, cx)
                })
        });

        let select_session = session.clone();
        let select_cache = Rc::clone(&cache);
        let select_ref = select.clone();
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if on_spec_selected(*event, &select_cache, &select_session, &select_ref, cx) {
                on_manage(view, cx);
            }
        });

        Self {
            select,
            cache,
            last_labels: Vec::new(),
            _subscription: subscription,
        }
    }

    /// Synchronizes entries, active selection, and tooltip cache revision with `build`.
    pub(crate) fn sync(
        &mut self,
        build: Option<&BuildView>,
        generation: u64,
        revision: u64,
        cx: &mut App,
    ) {
        let mut cache = self.cache.borrow_mut();
        if cache.generation != generation || cache.revision != revision {
            cache.generation = generation;
            cache.revision = revision;
            cache.loaded.clear();
            cache.in_flight.clear();
        }
        let Some(build) = build else {
            cache.spec_ids.clear();
            drop(cache);
            clear_select_labels(&self.select, &mut self.last_labels, cx);
            return;
        };
        let ids: Vec<u32> = build.sets.tree_specs.iter().map(|s| s.id).collect();
        let mut labels: Vec<String> = build.sets.tree_specs.iter().map(spec_list_text).collect();
        labels.push(MANAGE_TREES_LABEL.to_owned());
        let selected = ids.iter().position(|&id| id == build.sets.active_spec);
        cache.spec_ids = ids;
        drop(cache);

        sync_select_labels(&self.select, &mut self.last_labels, labels, selected, cx);
    }

    /// The drop-down, when the build has more than one tree.
    pub(crate) fn select(&self) -> Option<Entity<Select>> {
        let has_choice = self.cache.borrow().spec_ids.len() > 1;
        has_choice.then(|| self.select.clone())
    }
}

fn option_tooltip_for_spec<V: 'static>(
    entry_ix: usize,
    cache: &Rc<RefCell<SpecTooltipCache>>,
    session: &Entity<SessionController>,
    owner: &gpui::WeakEntity<V>,
    cx: &mut App,
) -> Option<gpui::AnyElement> {
    let (key, existing, should_load) = {
        let mut guard = cache.borrow_mut();
        let spec_id = *guard.spec_ids.get(entry_ix)?;
        let key = (guard.generation, guard.revision, spec_id);
        if let Some(tip) = guard.loaded.get(&key) {
            (key, Some(tip.clone()), false)
        } else {
            let start = guard.in_flight.insert(key);
            (key, None, start)
        }
    };
    if let Some(tip) = existing {
        return Some(render_spec_tooltip(&tip, cx).into_any_element());
    }
    if should_load {
        spawn_spec_tooltip_load(key, Rc::clone(cache), session.clone(), owner.clone(), cx);
    }
    None
}

fn spawn_spec_tooltip_load<V: 'static>(
    key: (u64, u64, u32),
    cache: Rc<RefCell<SpecTooltipCache>>,
    session: Entity<SessionController>,
    owner: gpui::WeakEntity<V>,
    cx: &mut App,
) {
    cx.defer(move |cx| {
        let task = session
            .read(cx)
            .query(move |session| session.tree_spec_tooltip(key.2), cx);
        cx.spawn(async move |cx| {
            let res = task.await;
            cx.update(|cx| {
                let mut guard = cache.borrow_mut();
                guard.in_flight.remove(&key);
                if let Ok(tip) = res {
                    guard.loaded.insert(key, tip);
                }
                let _ = owner.update(cx, |_, cx| cx.notify());
            });
        })
        .detach();
    });
}

fn on_spec_selected(
    event: SelectEvent,
    cache: &Rc<RefCell<SpecTooltipCache>>,
    session: &Entity<SessionController>,
    select: &Entity<Select>,
    cx: &mut App,
) -> bool {
    let SelectEvent::Change(index) = event else {
        return false;
    };
    let (spec_id, active_ix, is_manage) = {
        let guard = cache.borrow();
        let active = session.read(cx).build().map(|build| build.sets.active_spec);
        let active_ix = active.and_then(|id| guard.spec_ids.iter().position(|&s| s == id));
        (
            guard.spec_ids.get(index).copied(),
            active_ix,
            index == guard.spec_ids.len(),
        )
    };
    if is_manage {
        select.update(cx, |s, cx| s.set_selected(active_ix, cx));
        return true;
    }
    let Some(spec_id) = spec_id else {
        return false;
    };
    let active = session.read(cx).build().map(|build| build.sets.active_spec);
    if active != Some(spec_id) {
        session.update(cx, |session, cx| {
            session.run_edit(move |session| session.set_active_spec(spec_id), cx);
        });
    }
    false
}

/// Renders a [`TreeSpecTooltip`] in the exact format of the spec dropdown tooltip.
pub(crate) fn render_spec_tooltip(tooltip: &TreeSpecTooltip, cx: &App) -> impl IntoElement {
    let theme = Theme::get(cx);
    let row = &tooltip.row;
    let ascendancy = row.ascendancy_name.as_deref().unwrap_or("None");

    let mut content = crate::widgets::tooltip_box(cx)
        .child(div().child(format!("Class: {}", row.class_name)))
        .child(div().child(format!("Ascendancy: {ascendancy}")))
        .child(div().child(format!("Points used: {}", row.points_used)))
        .when(tooltip.jewel_sockets > 0, |el| {
            el.child(div().child(format!("Jewel sockets: {}", tooltip.jewel_sockets)))
        });

    if let Some(switch) = &tooltip.switch {
        if let Some(diffs) = render_stat_diff_section(
            "Switching to this tree will give you",
            &switch.deltas,
            theme,
        ) {
            content = content.child(diffs);
        }
        if let Some(refund) = switch.refund {
            content = content.child(render_spec_refund(refund));
        }
    }

    content.child(
        div()
            .mt(px(3.5))
            .text_color(theme.colors.text_muted)
            .child(format!("Game Version: {}", row.version)),
    )
}

fn render_spec_refund(refund: pob_build::SpecRefund) -> impl IntoElement {
    let gold_text = format!("{} Gold", format_thousands(refund.gold));
    let mut refund_block = div()
        .mt(px(3.5))
        .pt(px(3.5))
        .border_t_1()
        .border_color(colors::border())
        .child(
            div()
                .flex()
                .gap(px(3.))
                .child(div().text_color(gold()).child(gold_text))
                .child("required to switch to this tree."),
        );
    if refund.passive_nodes > 0 {
        let noun = if refund.passive_nodes == 1 {
            "Passive node"
        } else {
            "Passive nodes"
        };
        refund_block = refund_block.child(
            div()
                .pl(px(20.))
                .child(format!("{} {noun} to be refunded.", refund.passive_nodes)),
        );
    }
    if refund.ascendancy_nodes > 0 {
        let noun = if refund.ascendancy_nodes == 1 {
            "Ascendancy node"
        } else {
            "Ascendancy nodes"
        };
        refund_block = refund_block.child(div().pl(px(20.)).child(format!(
            "{} {noun} to be refunded.",
            refund.ascendancy_nodes
        )));
    }
    refund_block
}

#[cfg(test)]
mod tests {
    use pob_session::views::set_views::TreeSpecSummary;

    use super::spec_list_text;

    #[test]
    fn prefixes_older_tree_version_in_spec_label() {
        let current = TreeSpecSummary {
            id: 1,
            title: "Mapping".to_owned(),
            older_version: None,
        };
        let older = TreeSpecSummary {
            id: 2,
            title: "Old".to_owned(),
            older_version: Some("3.29".to_owned()),
        };
        assert_eq!(spec_list_text(&current), "Mapping");
        assert_eq!(spec_list_text(&older), "[3.29] Old");
    }
}
