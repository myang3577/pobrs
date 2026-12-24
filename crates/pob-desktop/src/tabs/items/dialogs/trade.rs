//! The trade dialogs of the Gear page: "Trade for these items", "Find on trade" of the selected
//! slot, and Buy Similar of an item from the editor and from the menus of the items.

use gpui::{AppContext, Context, Entity, EventEmitter, Render, Window};
use pob_build::trade::{TradeSlot, TradeTarget, TradeUnique, trade_slot_supported};
use pob_core::Game;
use rubigo::{IconName, MenuItem};

use super::super::ItemsTab;
use crate::dialogs::trade::{
    BuySimilarDialog, TradeDialogClosed, TradeResults, TradeSearchDialog, TradeSearchRow,
};
use crate::session::SessionController;
use crate::widgets::context_menu::view_entry;

impl ItemsTab {
    /// Shows the trade dialog that `make` creates for the active game until it closes.
    fn open_trade_dialog<D: Render + EventEmitter<TradeDialogClosed>>(
        &mut self,
        make: impl FnOnce(Entity<SessionController>, Game, &mut Context<D>) -> D,
        cx: &mut Context<Self>,
    ) -> Entity<D> {
        let session = self.session.clone();
        let game = session.read(cx).active_game();
        let dialog = cx.new(|cx| make(session, game, cx));
        let subscription = cx.subscribe(&dialog, |tab, _, _: &TradeDialogClosed, cx| {
            tab.dialog = None;
            cx.notify();
        });
        self.dialog = Some((dialog.clone().into(), subscription));
        cx.notify();
        dialog
    }

    /// The rows of the trade search: the slots of the active weapon set that the trade site
    /// has, the jewel sockets of the tree, and the unique items of upstream "Other trades".
    fn trade_rows(&self, cx: &Context<Self>) -> Vec<TradeSearchRow> {
        let game = self.session.read(cx).active_game();
        let slots = self
            .equipment
            .rows
            .iter()
            .filter(|row| trade_slot_supported(game, &row.slot))
            .map(|row| TradeSearchRow {
                label: row.label.clone(),
                target: TradeTarget::Slot(TradeSlot::Slot(row.slot.clone())),
            });
        let sockets = self.equipment.sockets.iter().map(|socket| TradeSearchRow {
            label: format!("Socket #{}", socket.index),
            target: TradeTarget::Slot(TradeSlot::Socket(socket.node_id)),
        });
        let uniques = TradeUnique::of_game(game)
            .iter()
            .map(|unique| TradeSearchRow {
                label: unique.name().to_owned(),
                target: TradeTarget::Unique(*unique),
            });
        slots.chain(sockets).chain(uniques).collect()
    }

    /// Opens "Trade for these items".
    pub(crate) fn open_trade_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.trade_rows(cx);
        self.open_trade_rows(rows, window, cx);
    }

    /// Opens the trade search of the selected slot.
    pub(crate) fn open_slot_trade_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slot) = self.selected_slot(cx) else {
            return;
        };
        let target = TradeTarget::Slot(slot);
        let mut rows = self.trade_rows(cx);
        rows.retain(|row| row.target == target);
        if !rows.is_empty() {
            self.open_trade_rows(rows, window, cx);
        }
    }

    /// Opens the trade search of `rows`. The list of items gets what it finds for a slot.
    fn open_trade_rows(
        &mut self,
        rows: Vec<TradeSearchRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dialog = self.open_trade_dialog(
            |session, game, cx| TradeSearchDialog::new(session, game, rows, window, cx),
            cx,
        );
        cx.subscribe(&dialog, |tab, _, results: &TradeResults, cx| {
            if let TradeTarget::Slot(slot) = &results.target {
                tab.upgrades.update(cx, |upgrades, cx| {
                    upgrades.set_trade_results(slot, &results.items, cx);
                });
            }
        })
        .detach();
    }

    /// Opens Buy Similar of the item `raw` in `slot`, or in the slot of its base.
    pub(in crate::tabs::items) fn open_buy_similar(
        &mut self,
        raw: String,
        slot: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_trade_dialog(
            |session, game, cx| BuySimilarDialog::new(&session, raw, slot, game, window, cx),
            cx,
        );
    }

    /// The "Search trade" entry of the menu of the item `raw` in `slot`, which opens Buy
    /// Similar.
    pub(in crate::tabs::items) fn search_trade_entry(
        &self,
        raw: &str,
        slot: Option<String>,
        cx: &Context<Self>,
    ) -> MenuItem {
        let tab = cx.entity().downgrade();
        let raw = raw.to_owned();
        let no_build = self.build(cx).is_none();
        view_entry(
            "Search trade",
            IconName::Search,
            &tab,
            move |tab, window, cx| {
                tab.open_buy_similar(raw.clone(), slot.clone(), window, cx);
            },
        )
        .disabled(no_build)
    }
}
