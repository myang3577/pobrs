//! Class, Ascendancy, and `PoE` 1 Bloodline drop-downs in the header.

use gpui::{Context, Entity, Subscription, Window, div, prelude::*, px};
use pob_core::Game;
use pob_workbench::BuildView;
use rubigo::{Select, SelectEntry, SelectEvent};

use super::game_metadata::{ascendancies_for_class, classes_for_game};
use crate::workbench::{AscendancyEntry, AscendancyKind};

/// A pending class change that requires user confirmation because allocated passive nodes would
/// disconnect from the new class start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingClassChange {
    /// Target character class name.
    pub class_name: String,
    /// Target ascendancy name, or `None` when cleared.
    pub ascendancy_name: Option<String>,
    /// Optional ascendancy passive node to allocate after switching class.
    pub node_id: Option<u32>,
}

/// Whether changing to `next_class` keeps all currently allocated passive nodes connected.
#[must_use]
pub fn keeps_nodes(build: &BuildView, next_class: &str) -> bool {
    build.class_name.as_deref() == Some(next_class)
        || build
            .session
            .connected_classes
            .iter()
            .any(|name| name == next_class)
}

/// Class, Ascendancy, and Bloodline select entities kept in sync with the active build.
pub(super) struct ClassSelects {
    class_select: Entity<Select>,
    class_values: Vec<String>,
    ascendancy_select: Entity<Select>,
    ascendancy_values: Vec<String>,
    bloodline_select: Entity<Select>,
    bloodline_values: Vec<u32>,
    _subscriptions: [Subscription; 3],
}

impl ClassSelects {
    pub(super) fn new<V: 'static>(
        cx: &mut Context<V>,
        on_class: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
        on_ascendancy: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
        on_bloodline: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
    ) -> Self {
        let class_select = cx.new(|cx| {
            Select::new("header-class", Vec::new(), cx)
                .aria_label("Character class")
                .compact()
        });
        let ascendancy_select = cx.new(|cx| {
            Select::new("header-ascendancy", Vec::new(), cx)
                .aria_label("Ascendancy")
                .compact()
        });
        let bloodline_select = cx.new(|cx| {
            Select::new("header-bloodline", Vec::new(), cx)
                .aria_label("Bloodline")
                .compact()
        });

        let subscriptions = [
            cx.subscribe(&class_select, move |this, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    on_class(this, index, cx);
                }
            }),
            cx.subscribe(&ascendancy_select, move |this, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    on_ascendancy(this, index, cx);
                }
            }),
            cx.subscribe(&bloodline_select, move |this, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    on_bloodline(this, index, cx);
                }
            }),
        ];

        Self {
            class_select,
            class_values: Vec::new(),
            ascendancy_select,
            ascendancy_values: Vec::new(),
            bloodline_select,
            bloodline_values: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn class_value(&self, index: usize) -> Option<String> {
        self.class_values.get(index).cloned()
    }

    pub(super) fn ascendancy_value(&self, index: usize) -> Option<&str> {
        self.ascendancy_values.get(index).map(String::as_str)
    }

    pub(super) fn bloodline_value(&self, index: usize) -> Option<u32> {
        self.bloodline_values.get(index).copied()
    }

    /// Synchronizes all three select controls from `build` and `ascendancies`.
    pub(super) fn sync(
        &mut self,
        build: &BuildView,
        ascendancies: &[AscendancyEntry],
        cx: &mut gpui::App,
    ) {
        let active_class = current_class_name(build);
        let mut classes: Vec<String> = classes_for_game(build.game)
            .iter()
            .map(|entry| entry.name.to_owned())
            .collect();
        classes.sort();
        if !active_class.is_empty() && !classes.iter().any(|name| name == &active_class) {
            classes.insert(0, active_class.clone());
        }
        let class_selected = classes.iter().position(|name| name == &active_class);
        if self.class_values != classes {
            let entries = classes
                .iter()
                .map(|name| SelectEntry::option(name.clone()))
                .collect();
            self.class_select
                .update(cx, |select, cx| select.set_entries(entries, cx));
            self.class_values = classes;
        }
        self.class_select
            .update(cx, |select, cx| select.set_selected(class_selected, cx));

        let mut asc_values: Vec<String> = vec![String::new()];
        let mut asc_labels: Vec<String> = vec!["None".to_owned()];
        if let Some(current) = build
            .ascend_class_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            let known = ascendancies_for_class(build.game, &active_class);
            if !known.contains(&current) {
                asc_values.push(current.to_owned());
                asc_labels.push(current.to_owned());
            }
        }
        for &name in ascendancies_for_class(build.game, &active_class) {
            asc_values.push(name.to_owned());
            asc_labels.push(name.to_owned());
        }
        let current_asc = build.ascend_class_name.as_deref().unwrap_or_default();
        let asc_selected = asc_values.iter().position(|val| val == current_asc);
        if self.ascendancy_values != asc_values {
            let entries = asc_labels.into_iter().map(SelectEntry::option).collect();
            self.ascendancy_select
                .update(cx, |select, cx| select.set_entries(entries, cx));
            self.ascendancy_values = asc_values;
        }
        self.ascendancy_select
            .update(cx, |select, cx| select.set_selected(asc_selected, cx));

        let mut blood_values = vec![0_u32];
        let mut blood_labels = vec!["None".to_owned()];
        for entry in ascendancies {
            if let AscendancyKind::Bloodline { id, legacy } = entry.kind
                && (!legacy || id == build.secondary_ascendancy)
            {
                blood_values.push(id);
                blood_labels.push(entry.name.clone());
            }
        }
        let blood_selected = blood_values
            .iter()
            .position(|&id| id == build.secondary_ascendancy)
            .or(Some(0));
        let blood_disabled = blood_values.len() <= 1;
        if self.bloodline_values != blood_values {
            let entries = blood_labels.into_iter().map(SelectEntry::option).collect();
            self.bloodline_select
                .update(cx, |select, cx| select.set_entries(entries, cx));
            self.bloodline_values = blood_values;
        }
        self.bloodline_select.update(cx, |select, cx| {
            select.set_selected(blood_selected, cx);
            select.set_disabled(blood_disabled, cx);
        });
    }

    pub(super) fn render(&self, game: Game, _window: &mut Window) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .w(px(85.))
                    .flex_shrink(1.0)
                    .min_w(px(64.))
                    .child(self.class_select.clone()),
            )
            .child(
                div()
                    .w(px(120.))
                    .flex_shrink(1.0)
                    .min_w(px(72.))
                    .child(self.ascendancy_select.clone()),
            )
            .when(game == Game::Poe1, |el| {
                el.child(
                    div()
                        .w(px(160.))
                        .flex_shrink(1.0)
                        .min_w(px(72.))
                        .child(self.bloodline_select.clone()),
                )
            })
    }
}

/// Returns the active class name of `build`, defaulting to the first class of its game.
#[must_use]
pub fn current_class_name(build: &BuildView) -> String {
    build.class_name.clone().unwrap_or_else(|| {
        classes_for_game(build.game)
            .first()
            .map_or_else(String::new, |entry| entry.name.to_owned())
    })
}
