//! Class, Ascendancy, and `PoE` 1 Bloodline drop-downs in the header, and the class changes that
//! they request.

use gpui::{Context, Entity, Subscription, Window, div, prelude::*, px};
use pob_build::{ClassChange, ClassPick};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{Select, SelectEntry, SelectEvent};

use super::{HeaderEvent, HeaderView};
use crate::session::BloodlineEntry;

#[cfg(test)]
mod tests;

/// A pending class change that requires user confirmation because allocated passive nodes would
/// disconnect from the new class start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingClassChange {
    /// Target class and ascendancy.
    pub class: ClassPick,
    /// Display name of the target class, for the confirmation dialog.
    pub class_name: String,
    /// Optional ascendancy passive node to allocate after switching class.
    pub node_id: Option<u32>,
}

/// Whether changing to class `next_class` keeps all currently allocated passive nodes connected.
#[must_use]
pub fn keeps_nodes(build: &BuildView, next_class: u32) -> bool {
    build
        .class
        .is_some_and(|class| class.class_id == next_class)
        || build.session.connected_classes.contains(&next_class)
}

/// Class, Ascendancy, and Bloodline select entities kept in sync with the active build.
pub(super) struct ClassSelects {
    class_select: Entity<Select>,
    /// Class IDs and names of the class entries.
    class_values: Vec<(u32, String)>,
    ascendancy_select: Entity<Select>,
    /// Ascendancy IDs and names of the ascendancy entries, `0` for none.
    ascendancy_values: Vec<(u32, String)>,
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

    /// Class ID and name of entry `index`.
    pub(super) fn class_value(&self, index: usize) -> Option<(u32, String)> {
        self.class_values.get(index).cloned()
    }

    /// Ascendancy ID of entry `index`, `0` for none.
    pub(super) fn ascendancy_value(&self, index: usize) -> Option<u32> {
        self.ascendancy_values.get(index).map(|(id, _)| *id)
    }

    pub(super) fn bloodline_value(&self, index: usize) -> Option<u32> {
        self.bloodline_values.get(index).copied()
    }

    /// Synchronizes all three select controls from `build` and `bloodlines`.
    pub(super) fn sync(
        &mut self,
        build: &BuildView,
        bloodlines: &[BloodlineEntry],
        cx: &mut gpui::App,
    ) {
        let classes: Vec<(u32, String)> = build
            .classes
            .iter()
            .map(|class| (class.id, class.name.clone()))
            .collect();
        let class_selected = build
            .class
            .and_then(|pick| classes.iter().position(|(id, _)| *id == pick.class_id));
        sync_select(&self.class_select, &mut self.class_values, classes, cx);
        self.class_select
            .update(cx, |select, cx| select.set_selected(class_selected, cx));

        let class = build
            .class
            .and_then(|pick| build.classes.iter().find(|class| class.id == pick.class_id));
        let ascendancies: Vec<(u32, String)> = std::iter::once((0, "None".to_owned()))
            .chain(class.into_iter().flat_map(|class| {
                class
                    .ascendancies
                    .iter()
                    .map(|asc| (asc.id, asc.name.clone()))
            }))
            .collect();
        let asc_selected = build.class.and_then(|pick| {
            ascendancies
                .iter()
                .position(|(id, _)| *id == pick.ascend_class_id)
        });
        sync_select(
            &self.ascendancy_select,
            &mut self.ascendancy_values,
            ascendancies,
            cx,
        );
        self.ascendancy_select
            .update(cx, |select, cx| select.set_selected(asc_selected, cx));

        let mut blood_values = vec![0_u32];
        let mut blood_labels = vec!["None".to_owned()];
        for entry in bloodlines {
            if !entry.legacy || entry.id == build.secondary_ascendancy {
                blood_values.push(entry.id);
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
                    .debug_selector(|| "header-class".to_owned())
                    .w(px(85.))
                    .child(self.class_select.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "header-ascendancy".to_owned())
                    .w(px(105.))
                    .child(self.ascendancy_select.clone()),
            )
            .when(game == Game::Poe1, |el| {
                el.child(
                    div()
                        .debug_selector(|| "header-bloodline".to_owned())
                        .w(px(86.))
                        .child(self.bloodline_select.clone()),
                )
            })
    }
}

impl HeaderView {
    pub(super) fn on_class_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((class_id, class_name)) = self.class_selects.class_value(index) else {
            return;
        };
        let class = ClassPick {
            class_id,
            ascend_class_id: 0,
        };
        self.request_class_change(class, class_name, cx);
    }

    pub(super) fn on_ascendancy_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(ascend_class_id) = self.class_selects.ascendancy_value(index) else {
            return;
        };
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let Some(current) = build.class else {
            return;
        };
        let class = ClassPick {
            ascend_class_id,
            ..current
        };
        self.request_class_change(class, current_class_name(&build), cx);
    }

    pub(super) fn on_bloodline_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.class_selects.bloodline_value(index) else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.set_secondary_ascendancy(id, cx);
        });
    }

    fn request_class_change(
        &mut self,
        class: ClassPick,
        class_name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        if !keeps_nodes(&build, class.class_id) {
            // Re-sync selects so the trigger reflects the active build until confirmed.
            self.sync_controls(cx);
            cx.emit(HeaderEvent::RequestClassChange(PendingClassChange {
                class,
                class_name,
                node_id: None,
            }));
            return;
        }
        self.session.update(cx, |session, cx| {
            session.change_class(
                ClassChange {
                    class,
                    connect: false,
                    node_id: None,
                },
                cx,
            );
        });
    }
}

/// Replaces the entries of `select` with the names of `values` when they changed.
fn sync_select(
    select: &Entity<Select>,
    current: &mut Vec<(u32, String)>,
    values: Vec<(u32, String)>,
    cx: &mut gpui::App,
) {
    if *current == values {
        return;
    }
    let entries = values
        .iter()
        .map(|(_, name)| SelectEntry::option(name.clone()))
        .collect();
    select.update(cx, |select, cx| select.set_entries(entries, cx));
    *current = values;
}

/// Returns the active class name of `build`, defaulting to the first class of its tree.
#[must_use]
pub fn current_class_name(build: &BuildView) -> String {
    build.class_name.clone().unwrap_or_else(|| {
        build
            .classes
            .first()
            .map_or_else(String::new, |class| class.name.clone())
    })
}
