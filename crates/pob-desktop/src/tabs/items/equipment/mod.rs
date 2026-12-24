//! The "Gear" panel: the slots of the active weapon set as in the game, the sockets and the other
//! slots of the build, the runes of a `PoE` 2 character, and the jewel sockets of the passive tree.

mod doll;
mod menu;
mod render;
mod runes;
mod tile;

use gpui::{AppContext, Context, Window};
use pob_build::PlannerNoteTarget;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::items::slots::{EquipmentRow, equipment_rows, tree_socket_rows};

pub(super) use self::doll::grid_width;
use self::runes::RuneControls;
use super::ItemsTab;
use super::hover::HoverPlace;
use crate::dialogs::planner_note::{PlannerNoteEvent, PlannerNoteModal};
use crate::tabs::tree::raster::SocketPreview;

/// A jewel socket of the passive tree, with its number in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SocketRow {
    pub(super) node_id: u32,
    pub(super) node_name: String,
    pub(super) index: usize,
}

/// The slots of the panel.
#[derive(Default)]
pub(super) struct EquipmentState {
    pub(super) rows: Vec<EquipmentRow>,
    pub(super) sockets: Vec<SocketRow>,
    runes: RuneControls,
    pub(super) preview: SocketPreview,
}

impl EquipmentState {
    /// The places of the panel, in its order.
    pub(super) fn places(&self) -> impl Iterator<Item = HoverPlace> + '_ {
        let slots = self
            .rows
            .iter()
            .map(|row| HoverPlace::Slot(row.slot.clone()));
        let sockets = self
            .sockets
            .iter()
            .map(|socket| HoverPlace::Socket(socket.node_id));
        slots.chain(sockets)
    }
}

impl ItemsTab {
    /// Updates the slots, the sockets, and the rune drop-downs for the build.
    pub(super) fn sync_equipment(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let game = session.active_game();
        let Some(build) = session.build().cloned() else {
            self.equipment = EquipmentState::default();
            return;
        };
        self.equipment.rows = equipment_rows(game, &build.equipment_slots, build.sets.weapon_set);
        self.equipment.sockets = tree_socket_rows(&build.jewel_sockets)
            .into_iter()
            .enumerate()
            .map(|(index, socket)| SocketRow {
                node_id: socket.node_id,
                node_name: socket.node_name.clone(),
                index: index + 1,
            })
            .collect();
        self.sync_runes(&build, cx);
    }

    /// Equips build item `item` in `slot`, or empties the slot.
    pub(super) fn equip_slot(&mut self, slot: &str, item: Option<u32>, cx: &mut Context<Self>) {
        let slot = slot.to_owned();
        self.session.update(cx, |session, cx| match item {
            Some(id) => session.run_edit(move |session| session.equip_pool_item(id, &slot), cx),
            None => session.run_edit(move |session| session.unequip_slot(&slot), cx),
        });
    }

    /// Takes the item off the slot or the jewel socket `place`.
    pub(super) fn unequip(&mut self, place: &HoverPlace, cx: &mut Context<Self>) {
        match place {
            HoverPlace::Slot(slot) => self.equip_slot(slot, None, cx),
            HoverPlace::Socket(node_id) => {
                let choice = TreeChoice::Jewel {
                    node_id: *node_id,
                    item_id: None,
                };
                self.session
                    .update(cx, |session, cx| session.make_tree_choice(choice, cx));
            }
            HoverPlace::Pool(_) | HoverPlace::Shared(_) => {}
        }
    }

    /// Turns the flask, charm, or tincture of `slot` on or off.
    pub(super) fn toggle_flask(&mut self, slot: &str, cx: &mut Context<Self>) {
        let slot = slot.to_owned();
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.toggle_flask(&slot), cx);
        });
    }

    /// Opens the build planner note of item slot `slot` (`PoE` 2).
    pub(super) fn open_slot_note(
        &mut self,
        slot: &str,
        window: &mut Window,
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
