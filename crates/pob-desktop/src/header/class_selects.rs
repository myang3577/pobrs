//! Class, Ascendancy, and `PoE` 1 Bloodline drop-downs of the character popover, and the class
//! changes that they request.

use gpui::{App, Context, Entity, prelude::*};
use pob_build::{ClassChange, ClassPick};
use pob_session::BuildView;
use rubigo::{Select, SelectEntry};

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
    /// Bloodline IDs and names of the bloodline entries, `0` for none.
    bloodline_values: Vec<(u32, String)>,
}

impl ClassSelects {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            class_select: cx.new(|cx| {
                Select::new("header-class", Vec::new(), cx).aria_label("Character class")
            }),
            class_values: Vec::new(),
            ascendancy_select: cx.new(|cx| {
                Select::new("header-ascendancy", Vec::new(), cx).aria_label("Ascendancy")
            }),
            ascendancy_values: Vec::new(),
            bloodline_select: cx
                .new(|cx| Select::new("header-bloodline", Vec::new(), cx).aria_label("Bloodline")),
            bloodline_values: Vec::new(),
        }
    }

    /// Synchronizes all three select controls from `build` and `bloodlines`.
    pub(super) fn sync(&mut self, build: &BuildView, bloodlines: &[BloodlineEntry], cx: &mut App) {
        let classes: Vec<(u32, String)> = build
            .classes
            .iter()
            .map(|class| (class.id, class.name.clone()))
            .collect();
        let class_selected = build
            .class
            .and_then(|pick| index_of(&classes, pick.class_id));
        sync_select(
            &self.class_select,
            &mut self.class_values,
            classes,
            class_selected,
            cx,
        );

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
        let asc_selected = build
            .class
            .and_then(|pick| index_of(&ascendancies, pick.ascend_class_id));
        sync_select(
            &self.ascendancy_select,
            &mut self.ascendancy_values,
            ascendancies,
            asc_selected,
            cx,
        );

        let shown_bloodlines = bloodlines
            .iter()
            .filter(|entry| !entry.legacy || entry.id == build.secondary_ascendancy);
        let blood_values: Vec<(u32, String)> = std::iter::once((0, "None".to_owned()))
            .chain(shown_bloodlines.map(|entry| (entry.id, entry.name.clone())))
            .collect();
        let blood_selected = index_of(&blood_values, build.secondary_ascendancy).or(Some(0));
        let blood_disabled = blood_values.len() <= 1;
        sync_select(
            &self.bloodline_select,
            &mut self.bloodline_values,
            blood_values,
            blood_selected,
            cx,
        );
        self.bloodline_select
            .update(cx, |select, cx| select.set_disabled(blood_disabled, cx));
    }

    /// The class select.
    pub(super) const fn class(&self) -> &Entity<Select> {
        &self.class_select
    }

    /// The ascendancy select.
    pub(super) const fn ascendancy(&self) -> &Entity<Select> {
        &self.ascendancy_select
    }

    /// The `PoE` 1 bloodline select.
    pub(super) const fn bloodline(&self) -> &Entity<Select> {
        &self.bloodline_select
    }
}

impl HeaderView {
    pub(super) fn on_class_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((class_id, class_name)) = self.class_selects.class_values.get(index).cloned()
        else {
            return;
        };
        let class = ClassPick {
            class_id,
            ascend_class_id: 0,
        };
        self.request_class_change(class, class_name, cx);
    }

    pub(super) fn on_ascendancy_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(&(ascend_class_id, _)) = self.class_selects.ascendancy_values.get(index) else {
            return;
        };
        let session = self.session.read(cx);
        let Some(build) = session.build() else {
            return;
        };
        let Some(current) = build.class else {
            return;
        };
        let class_name = current_class_name(build);
        let class = ClassPick {
            ascend_class_id,
            ..current
        };
        self.request_class_change(class, class_name, cx);
    }

    pub(super) fn on_bloodline_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(&(id, _)) = self.class_selects.bloodline_values.get(index) else {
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
        let session = self.session.read(cx);
        let Some(keeps) = session
            .build()
            .map(|build| keeps_nodes(build, class.class_id))
        else {
            return;
        };
        if !keeps {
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

/// The position of `id` in `values`.
fn index_of(values: &[(u32, String)], id: u32) -> Option<usize> {
    values.iter().position(|(value, _)| *value == id)
}

/// Replaces the entries of `select` with the names of `values` when they changed, and selects
/// entry `selected`.
fn sync_select(
    select: &Entity<Select>,
    current: &mut Vec<(u32, String)>,
    values: Vec<(u32, String)>,
    selected: Option<usize>,
    cx: &mut App,
) {
    if *current != values {
        let entries = values
            .iter()
            .map(|(_, name)| SelectEntry::option(name.clone()))
            .collect();
        select.update(cx, |select, cx| select.set_entries(entries, cx));
        *current = values;
    }
    select.update(cx, |select, cx| select.set_selected(selected, cx));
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
