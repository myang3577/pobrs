//! The left column: the item set, the "Equipped items:" slot list of the active weapon set with
//! the flask and charm check boxes, the rune slots of a `PoE` 2 character, and the passive tree
//! with a "Socket #N:" row for each allocated jewel socket.

mod options;
mod render;

use std::collections::{BTreeMap, BTreeSet};

use gpui::{AppContext, Context, Entity, Subscription};
use pob_build::PlannerNoteTarget;
use pob_session::BuildView;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::items::pool::{slot_choices, socket_choices, socketed_ids};
use pob_session::views::items::slots::{
    EquipmentRow, equipment_rows, rune_slot_label, tree_socket_rows,
};
use rubigo::{OptionIcon, Select, SelectEntry, SelectOption};

use super::ItemsTab;
use super::hover::BoundsCell;
use super::select::choice::{self, Choice};
use super::select::option_tooltips::OptionTooltips;
use crate::assets::item_art::{base_art_path, item_art_cache, item_art_manifest};
use crate::dialogs::planner_note::{PlannerNoteEvent, PlannerNoteModal};
use crate::session::SessionController;
use crate::tabs::tree::raster::SocketPreview;

/// The item drop-down of one slot or socket.
struct SlotControl {
    choice: Choice<Option<u32>>,
    tooltips: OptionTooltips,
    bounds: BoundsCell,
    _subscription: Subscription,
}

/// The rune drop-down of one rune slot of the character.
struct RuneControl {
    choice: Choice<Option<String>>,
    _subscription: Subscription,
}

/// A "Socket #N:" row of the passive tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SocketRow {
    pub(super) node_id: u32,
    node_name: String,
    pub(super) index: usize,
}

/// The controls of the slot column.
#[derive(Default)]
pub(super) struct SlotsState {
    pub(super) rows: Vec<EquipmentRow>,
    slots: BTreeMap<String, SlotControl>,
    pub(super) sockets: Vec<SocketRow>,
    socket_controls: BTreeMap<u32, SlotControl>,
    runes: Vec<String>,
    rune_controls: BTreeMap<String, RuneControl>,
    pub(super) preview: SocketPreview,
}

impl ItemsTab {
    fn slot_control(&mut self, slot: &str, cx: &mut Context<Self>) -> &mut SlotControl {
        if !self.slots.slots.contains_key(slot) {
            let key = slot.to_owned();
            let edit_slot = slot.to_owned();
            let id = format!("slot-{slot}");
            let aria_label = format!("Item in {slot}");
            let tooltips = OptionTooltips::default();
            let select = Self::item_select(&self.session, (id, aria_label), &tooltips, cx);
            let (choice, subscription) = Choice::new(
                select,
                move |tab: &Self| tab.slots.slots.get(&key).map(|control| &control.choice),
                move |tab, item: Option<u32>, cx| tab.equip_slot(&edit_slot, item, cx),
                cx,
            );
            self.slots.slots.insert(
                slot.to_owned(),
                SlotControl {
                    choice,
                    tooltips,
                    bounds: BoundsCell::default(),
                    _subscription: subscription,
                },
            );
        }
        self.slots
            .slots
            .get_mut(slot)
            .unwrap_or_else(|| unreachable!("the slot control was inserted above"))
    }

    fn socket_control(&mut self, row: &SocketRow, cx: &mut Context<Self>) -> &mut SlotControl {
        let node_id = row.node_id;
        if let std::collections::btree_map::Entry::Vacant(entry) =
            self.slots.socket_controls.entry(node_id)
        {
            let id = format!("socket-{node_id}");
            let label = format!("Socket #{}: {}", row.index, row.node_name);
            let tooltips = OptionTooltips::default();
            let select = Self::item_select(&self.session, (id, label), &tooltips, cx);
            let (choice, subscription) = Choice::new(
                select,
                move |tab: &Self| {
                    tab.slots
                        .socket_controls
                        .get(&node_id)
                        .map(|control| &control.choice)
                },
                move |tab, item_id: Option<u32>, cx| {
                    tab.session.update(cx, |session, cx| {
                        session.make_tree_choice(TreeChoice::Jewel { node_id, item_id }, cx);
                    });
                },
                cx,
            );
            entry.insert(SlotControl {
                choice,
                tooltips,
                bounds: BoundsCell::default(),
                _subscription: subscription,
            });
        }
        self.slots
            .socket_controls
            .get_mut(&node_id)
            .unwrap_or_else(|| unreachable!("the socket control was inserted above"))
    }

    /// The item drop-down of a slot or a socket, with the card of each item on its option.
    fn item_select(
        session: &Entity<SessionController>,
        (id, aria_label): (String, String),
        tooltips: &OptionTooltips,
        cx: &mut Context<Self>,
    ) -> Entity<Select> {
        let (session, owner) = (session.clone(), cx.entity().downgrade());
        let tooltips = tooltips.clone();
        let art_cache = item_art_cache(cx);
        cx.new(|cx| {
            let select = Select::new(id, Vec::new(), cx)
                .aria_label(aria_label)
                .dim_when_disabled(false)
                .image_cache(art_cache);
            tooltips.attach(select, session, owner, cx)
        })
    }

    fn rune_control(&mut self, slot: &str, cx: &mut Context<Self>) -> &mut RuneControl {
        if !self.slots.rune_controls.contains_key(slot) {
            let key = slot.to_owned();
            let edit_slot = slot.to_owned();
            let art_cache = item_art_cache(cx);
            let (choice, subscription) = Choice::new(
                choice::select_with(
                    format!("rune-{slot}"),
                    rune_slot_label(slot).to_owned(),
                    |select, _| select.image_cache(art_cache),
                    cx,
                ),
                move |tab: &Self| {
                    tab.slots
                        .rune_controls
                        .get(&key)
                        .map(|control| &control.choice)
                },
                move |tab, rune: Option<String>, cx| {
                    let slot = edit_slot.clone();
                    tab.session.update(cx, |session, cx| {
                        session.run_edit(
                            move |session| session.set_character_rune(&slot, rune.as_deref()),
                            cx,
                        );
                    });
                },
                cx,
            );
            self.slots.rune_controls.insert(
                slot.to_owned(),
                RuneControl {
                    choice,
                    _subscription: subscription,
                },
            );
        }
        self.slots
            .rune_controls
            .get_mut(slot)
            .unwrap_or_else(|| unreachable!("the rune control was inserted above"))
    }

    /// Updates the slot, rune, and socket drop-downs for the build.
    pub(super) fn sync_slots(&mut self, cx: &mut Context<Self>) {
        let build = self.build(cx).cloned();
        let game = self.session.read(cx).active_game();
        let Some(build) = build else {
            self.slots = SlotsState::default();
            return;
        };
        let socketed = socketed_ids(&build.jewel_sockets);
        let revision = self.session.read(cx).build_revision();
        self.slots.rows = equipment_rows(game, &build.equipment_slots, build.sets.weapon_set);
        let rows = self.slots.rows.clone();
        let shown: BTreeSet<&str> = rows.iter().map(|row| row.slot.as_str()).collect();
        self.slots
            .slots
            .retain(|slot, _| shown.contains(slot.as_str()));
        for row in &rows {
            let current = build
                .items
                .iter()
                .find(|item| item.slot == row.slot)
                .map(|item| item.id);
            let choices = slot_choices(&row.slot, &build.all_items, current, &socketed);
            let disabled = choices.is_empty();
            let options = self.slot_options(&build, choices, &row.slot, &socketed, cx);
            let shown = (revision, self.manifest(cx));
            let control = self.slot_control(&row.slot, cx);
            control.tooltips.set(options.tooltips, None, shown);
            control
                .choice
                .set_entries(options.entries, Some(&current), disabled, cx);
        }
        self.sync_sockets(&build, &socketed, cx);
        self.sync_runes(&build, cx);
    }

    fn sync_sockets(
        &mut self,
        build: &BuildView,
        socketed: &BTreeSet<u32>,
        cx: &mut Context<Self>,
    ) {
        self.slots.sockets = tree_socket_rows(&build.jewel_sockets)
            .into_iter()
            .enumerate()
            .map(|(index, socket)| SocketRow {
                node_id: socket.node_id,
                node_name: socket.node_name.clone(),
                index: index + 1,
            })
            .collect();
        let rows = self.slots.sockets.clone();
        self.slots
            .socket_controls
            .retain(|node, _| rows.iter().any(|row| row.node_id == *node));
        for row in &rows {
            let Some(socket) = build
                .jewel_sockets
                .iter()
                .find(|s| s.node_id == row.node_id)
            else {
                continue;
            };
            let choices = socket_choices(build, socket, socketed);
            let disabled = choices.is_empty();
            let options = self.slot_options(
                build,
                choices,
                &format!("Jewel {}", row.node_id),
                socketed,
                cx,
            );
            let shown = (self.session.read(cx).build_revision(), self.manifest(cx));
            let control = self.socket_control(row, cx);
            control.tooltips.set(options.tooltips, None, shown);
            control
                .choice
                .set_entries(options.entries, Some(&socket.item_id), disabled, cx);
        }
    }

    fn sync_runes(&mut self, build: &BuildView, cx: &mut Context<Self>) {
        self.slots.runes = build
            .character_runes
            .iter()
            .map(|slot| slot.slot.clone())
            .collect();
        let shown = self.slots.runes.clone();
        self.slots
            .rune_controls
            .retain(|slot, _| shown.contains(slot));
        let manifest = (!build.character_runes.is_empty())
            .then(|| item_art_manifest(self.session.read(cx).build_session(), build.game))
            .flatten();
        let option = |label: String, base_id: Option<&str>| {
            let mut entry = SelectOption::new(label);
            entry.icon = manifest
                .as_ref()
                .zip(base_id)
                .and_then(|(manifest, base_id)| base_art_path(manifest, base_id))
                .map(OptionIcon::Asset);
            SelectEntry::Option(entry)
        };
        for slot in &build.character_runes {
            let mut options = vec![(SelectEntry::option("None"), None)];
            if let Some(rune) = &slot.rune
                && slot.options.iter().all(|option| option.name != *rune)
            {
                options.push((
                    option(
                        format!("{rune} (does not fit)"),
                        slot.rune_base_id.as_deref(),
                    ),
                    Some(rune.clone()),
                ));
            }
            options.extend(slot.options.iter().map(|rune| {
                let lines = rune.lines.join(", ");
                let label = if lines.is_empty() {
                    rune.name.clone()
                } else {
                    format!("{} — {lines}", rune.name)
                };
                (option(label, Some(&rune.base_id)), Some(rune.name.clone()))
            }));
            self.rune_control(&slot.slot, cx).choice.set_entries(
                options,
                Some(&slot.rune),
                false,
                cx,
            );
        }
    }

    /// Equips build item `item` in `slot`, or empties the slot.
    pub(super) fn equip_slot(&mut self, slot: &str, item: Option<u32>, cx: &mut Context<Self>) {
        let slot = slot.to_owned();
        self.session.update(cx, |session, cx| match item {
            Some(id) => session.run_edit(move |session| session.equip_pool_item(id, &slot), cx),
            None => session.run_edit(move |session| session.unequip_slot(&slot), cx),
        });
    }
}

impl ItemsTab {
    /// Opens the build planner note of item slot `slot` (`PoE` 2).
    pub(super) fn open_slot_note(
        &mut self,
        slot: &str,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let target = PlannerNoteTarget::Slot {
            slot: slot.to_owned(),
        };
        let modal = cx.new(|cx| {
            PlannerNoteModal::new(self.session.clone(), target, slot.to_owned(), window, cx)
        });
        let subscription = cx.subscribe(&modal, |tab, _, _: &PlannerNoteEvent, cx| {
            tab.note = None;
            cx.notify();
        });
        self.note = Some((modal, subscription));
        cx.notify();
    }
}
