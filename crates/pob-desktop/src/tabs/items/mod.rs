//! The Gear page: the slots and the shared items at the left, and the selected item with the items
//! that can replace it, or the editor of the open item, at the right.

mod actions;
mod clipboard;
mod confirm;
pub(crate) mod controls;
mod detail;
pub mod dialogs;
mod drag;
mod equipment;
mod hover;
mod layout;
mod pool;
mod select;
mod shared;
pub mod upgrades;

use gpui::{
    AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Render, ScrollHandle,
    Subscription, Window, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pob_build::trade::{TradeSlot, TradeTarget};
use pob_session::BuildView;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::items::crafting::anoint::AnointRankSettings;
use pob_session::views::items::crafting::craft_item::CraftChoice;
use pob_session::views::items::database::upgrades::UpgradeOrigin;

pub use self::actions::{
    CancelItemEdit, CraftItem, CreateItem, DeleteAllItems, DeleteUnusedItems, EditItemText,
    ITEMS_TAB_CONTEXT, ManageGearSets, OpenHoveredItem, SaveItem, SortItems, TradeForItems,
    TradeForSlot, bind_keys,
};
use self::confirm::ConfirmState;
use self::detail::OpenControls;
use self::dialogs::KeptTradeSettings;
use self::equipment::EquipmentState;
pub use self::hover::HoverPlace;
use self::hover::HoverState;
use self::layout::PageState;
use self::shared::SharedState;
use self::upgrades::{UpgradeBrowser, UpgradeEvent};
use crate::dialogs::planner_note::PlannerNoteModal;
use crate::session::{SessionController, SessionEvent};
use crate::tabs::tree::TreeTab;
use crate::widgets::item_card::ItemPreview;
use crate::widgets::sets::BuildSetSelector;

/// The Gear page.
pub struct ItemsTab {
    session: Entity<SessionController>,
    tree: Entity<TreeTab>,
    item_set: Entity<BuildSetSelector>,
    passive_tree: Entity<BuildSetSelector>,
    equipment: EquipmentState,
    shared: SharedState,
    /// The slot, the socket, or the list item that the right panel shows.
    selection: HoverPlace,
    /// The card of the selected item.
    selected_preview: ItemPreview,
    upgrades: Entity<UpgradeBrowser>,
    hover: HoverState,
    /// The stat changes of the display item.
    display_preview: ItemPreview,
    confirm: Option<ConfirmState>,
    note: Option<(Entity<PlannerNoteModal>, Subscription)>,
    /// The open dialog of the display item.
    dialog: Option<(AnyView, Subscription)>,
    /// The controls of the open display item.
    controls: Option<OpenControls>,
    /// The choices of the Craft Item dialog, kept for the next item.
    craft_choice: Rc<RefCell<CraftChoice>>,
    /// The settings of the anoint ranking, kept for the next Anoint Item dialog.
    anoint_settings: Rc<Cell<AnointRankSettings>>,
    /// The settings of the last trade search, kept for the next search of the same items.
    trade_settings: Option<KeptTradeSettings>,
    /// Feedback of the last copy or paste shortcut.
    clipboard_status: Option<String>,
    /// Counts up each time an item opens as the display item.
    open_count: u64,
    page: PageState,
    editor_scroll: ScrollHandle,
    revision: u64,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ItemsTab {
    /// The Gear page of `session`. `tree` gives the passive tree for the socket previews.
    pub fn new(
        session: Entity<SessionController>,
        tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let item_set = cx.new(|cx| BuildSetSelector::item_set(session.clone(), cx));
        let passive_tree = cx.new(|cx| BuildSetSelector::passive_tree(session.clone(), cx));
        let tab = cx.entity().downgrade();
        let upgrades = cx.new(|cx| UpgradeBrowser::new(session.clone(), tab, window, cx));
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe(&session, |this, _, event, cx| match event {
                SessionEvent::BuildReplaced => this.on_build_replaced(cx),
                SessionEvent::LibraryChanged => this.on_library_changed(cx),
                _ => {}
            }),
            cx.observe(&item_set, |_, _, cx| cx.notify()),
            cx.observe(&passive_tree, |_, _, cx| cx.notify()),
            cx.observe(&upgrades, |_, _, cx| cx.notify()),
            cx.subscribe(&upgrades, |this, _, event: &UpgradeEvent, cx| {
                this.on_upgrade_event(event, cx);
            }),
        ];
        let mut tab = Self {
            session,
            tree,
            item_set,
            passive_tree,
            equipment: EquipmentState::default(),
            shared: SharedState::default(),
            selection: HoverPlace::Slot("Weapon 1".to_owned()),
            selected_preview: ItemPreview::default(),
            upgrades,
            hover: HoverState::default(),
            display_preview: ItemPreview::default(),
            confirm: None,
            note: None,
            dialog: None,
            controls: None,
            craft_choice: Rc::default(),
            anoint_settings: Rc::default(),
            trade_settings: None,
            clipboard_status: None,
            open_count: 0,
            page: PageState::default(),
            editor_scroll: ScrollHandle::new(),
            revision: 0,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab.reload_shared(cx);
        tab
    }

    /// The upgrades of the selected slot.
    #[must_use]
    pub const fn upgrades(&self) -> &Entity<UpgradeBrowser> {
        &self.upgrades
    }

    /// The slot, the socket, or the list item that the right panel shows.
    #[must_use]
    pub const fn selection(&self) -> &HoverPlace {
        &self.selection
    }

    /// Feedback of the last copy or paste shortcut.
    #[must_use]
    pub fn clipboard_status(&self) -> Option<&str> {
        self.clipboard_status.as_deref()
    }

    /// The item text of the hovered item card.
    #[must_use]
    pub fn hovered_item_text(&self) -> Option<&str> {
        self.hover
            .preview
            .target()
            .map(|target| target.raw.as_str())
    }

    /// The names of the shared items, in list order.
    #[must_use]
    pub fn shared_item_names(&self) -> Vec<String> {
        self.shared_names()
    }

    /// The open dialog of the display item.
    #[must_use]
    pub fn dialog(&self) -> Option<&AnyView> {
        self.dialog.as_ref().map(|(dialog, _)| dialog)
    }

    /// Stops the background work that only the shown tab needs.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.hover.lock.clear();
        self.upgrades.update(cx, UpgradeBrowser::hide);
    }

    /// Whether a dialog of the tab is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.confirm.is_some()
            || self.note.is_some()
            || self.dialog.is_some()
            || self.item_set.read(cx).is_manager_open()
    }

    /// Lists every item of the build, and scrolls to the list.
    fn show_all_items(&self, window: &Window, cx: &mut Context<Self>) {
        self.page.scroll_to_detail(window, cx);
        self.upgrades
            .update(cx, UpgradeBrowser::show_all_build_items);
    }

    /// Opens the manager of the gear sets.
    pub(crate) fn manage_gear_sets(&mut self, cx: &mut Context<Self>) {
        if self.build(cx).is_some() {
            self.item_set.update(cx, BuildSetSelector::open_manager);
        }
    }

    /// The open dialogs of the tab, for the shell modal layer.
    pub fn render_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        dialogs.extend(self.item_set.read(cx).render_dialog());
        if let Some(confirm) = self.render_confirm(cx) {
            dialogs.push(confirm);
        }
        if let Some((note, _)) = &self.note {
            dialogs.push(note.clone().into_any_element());
        }
        if let Some((dialog, _)) = &self.dialog {
            dialogs.push(dialog.clone().into_any_element());
        }
        dialogs
    }

    fn build<'a>(&self, cx: &'a App) -> Option<&'a BuildView> {
        self.session.read(cx).build()
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let revision = self.session.read(cx).build_revision();
        if revision == self.revision {
            return;
        }
        self.revision = revision;
        self.sync_equipment(cx);
        self.sync_selection(cx);
        self.refresh_previews(cx);
        cx.notify();
    }

    fn on_build_replaced(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        self.note = None;
        self.dialog = None;
        self.hover = HoverState::default();
        self.reload_shared(cx);
        self.select_first_slot(cx);
    }

    /// Whether the flask, charm, or tincture of `slot` is on.
    fn is_active(&self, slot: &str, cx: &App) -> bool {
        self.build(cx).is_some_and(|build| {
            build
                .items
                .iter()
                .any(|item| item.slot == slot && item.active)
        })
    }

    /// Equips build item `id` in `slot`.
    fn equip_in(&mut self, id: u32, slot: &TradeSlot, cx: &mut Context<Self>) {
        match slot {
            TradeSlot::Slot(slot) => self.equip_slot(slot, Some(id), cx),
            TradeSlot::Socket(node_id) => {
                let choice = TreeChoice::Jewel {
                    node_id: *node_id,
                    item_id: Some(id),
                };
                self.session
                    .update(cx, |session, cx| session.make_tree_choice(choice, cx));
            }
        }
    }

    fn on_upgrade_event(&mut self, event: &UpgradeEvent, cx: &mut Context<Self>) {
        match event {
            UpgradeEvent::Open(UpgradeOrigin::Build(id), _) => self.open_build_item(*id, cx),
            UpgradeEvent::Open(_, raw) => self.open_item_text(raw.clone(), cx),
            UpgradeEvent::Equip(UpgradeOrigin::Build(id), _, slot) => self.equip_in(*id, slot, cx),
            UpgradeEvent::Equip(_, raw, TradeSlot::Slot(slot)) => {
                self.equip_custom(slot, raw.clone(), cx);
            }
            UpgradeEvent::Equip(_, raw, slot) => {
                let (raw, target) = (raw.clone(), TradeTarget::Slot(slot.clone()));
                self.session.update(cx, |session, cx| {
                    session.run_edit(move |session| session.add_trade_item(&raw, &target), cx);
                });
            }
            UpgradeEvent::Add(raw) => self.add_to_build(raw.clone(), cx),
            UpgradeEvent::Hover(raw) => self.hover.database_raw.clone_from(raw),
            UpgradeEvent::Copy(raw) => self.copy_text(raw.clone(), cx),
            UpgradeEvent::Unequip(slot) => self.equip_slot(slot, None, cx),
            UpgradeEvent::Delete(UpgradeOrigin::Build(id)) => self.delete_pool_item(*id, cx),
            UpgradeEvent::Delete(UpgradeOrigin::Shared(id)) => self.request_remove_shared(*id, cx),
            UpgradeEvent::Delete(UpgradeOrigin::Database(_) | UpgradeOrigin::Trade) => {}
        }
    }
}

impl Focusable for ItemsTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ItemsTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_controls(window, cx);
        self.sync_place_focus(window, cx);
        self.render_layout(window, cx)
    }
}
