//! The trade dialogs of the Items tab: "Trade for these items", and Buy Similar of an item from
//! the display item and from the menus of the items.

use gpui::{AppContext, Context, Entity, EventEmitter, Render, Window};
use pob_build::trade::{TradeSlot, TradeTarget, TradeUnique, trade_slot_supported};
use rubigo::{IconName, MenuItem};

use super::super::ItemsTab;
use crate::dialogs::trade::{
    BuySimilarDialog, TradeDialogClosed, TradeSearchDialog, TradeSearchRow,
};
use crate::widgets::context_menu::view_entry;

impl ItemsTab {
    /// Shows the trade dialog `dialog` until it closes.
    fn open_trade_dialog<D: Render + EventEmitter<TradeDialogClosed>>(
        &mut self,
        dialog: Entity<D>,
        cx: &mut Context<Self>,
    ) {
        let subscription = cx.subscribe(&dialog, |tab, _, _: &TradeDialogClosed, cx| {
            tab.dialog = None;
            cx.notify();
        });
        self.dialog = Some((dialog.into(), subscription));
        cx.notify();
    }

    /// The rows of the trade search: the slots of the active weapon set that the trade site
    /// has, the jewel sockets of the tree, and the unique items of upstream "Other trades".
    fn trade_rows(&self, cx: &Context<Self>) -> Vec<TradeSearchRow> {
        let game = self.session.read(cx).active_game();
        let slots = self
            .slots
            .rows
            .iter()
            .filter(|row| trade_slot_supported(game, &row.slot))
            .map(|row| TradeSearchRow {
                label: row.label.clone(),
                target: TradeTarget::Slot(TradeSlot::Slot(row.slot.clone())),
            });
        let sockets = self.slots.sockets.iter().map(|socket| TradeSearchRow {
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
    pub(in crate::tabs::items) fn open_trade_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.trade_rows(cx);
        let session = self.session.clone();
        let game = session.read(cx).active_game();
        let dialog = cx.new(|cx| TradeSearchDialog::new(session, game, rows, window, cx));
        self.open_trade_dialog(dialog, cx);
    }

    /// Opens Buy Similar of the item `raw` in `slot`, or in the slot of its base.
    pub(in crate::tabs::items) fn open_buy_similar(
        &mut self,
        raw: String,
        slot: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let game = session.read(cx).active_game();
        let dialog = cx.new(|cx| BuySimilarDialog::new(&session, raw, slot, game, window, cx));
        self.open_trade_dialog(dialog, cx);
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
