//! The Items tab: the item set and the equipped item slots, the item pool, the unique and rare
//! item databases, the shared items, and the display item, in the 3 columns of upstream
//! `ItemsTab`.

mod actions;
mod choice;
mod clipboard;
mod confirm;
mod controls;
pub mod database;
pub mod dialogs;
mod display;
mod drag;
mod hover;
mod layout;
mod pool;
mod shared;
mod slots;

use gpui::{
    AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Render, ScrollHandle,
    Subscription, Window, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pob_session::BuildView;
use pob_session::views::items::crafting::anoint::AnointRankSettings;
use pob_session::views::items::crafting::craft_item::CraftChoice;

pub use self::actions::{ITEMS_TAB_CONTEXT, OpenHoveredItem, bind_keys};
use self::confirm::ConfirmState;
use self::database::{DatabaseBrowser, DatabaseEvent};
use self::display::OpenControls;
pub use self::hover::HoverPlace;
use self::hover::HoverState;
use self::pool::PoolState;
use self::shared::SharedState;
use self::slots::SlotsState;
use crate::dialogs::planner_note::PlannerNoteModal;
use crate::session::{SessionController, SessionEvent};
use crate::tabs::tree::TreeTab;
use crate::widgets::item_card::ItemPreview;
use crate::widgets::sets::BuildSetSelector;

/// The Items tab view.
pub struct ItemsTab {
    session: Entity<SessionController>,
    tree: Entity<TreeTab>,
    item_set: Entity<BuildSetSelector>,
    passive_tree: Entity<BuildSetSelector>,
    slots: SlotsState,
    pool: PoolState,
    database: Entity<DatabaseBrowser>,
    shared: SharedState,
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
    /// Feedback of the last copy or paste shortcut.
    clipboard_status: Option<String>,
    /// Counts up each time an item opens as the display item.
    open_count: u64,
    /// The `open_count` and display item state that the horizontal scroll last snapped to.
    snapped: (u64, bool),
    scroll: ScrollHandle,
    revision: u64,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ItemsTab {
    /// The Items tab of `session`. `tree` gives the passive tree for the socket previews.
    pub fn new(
        session: Entity<SessionController>,
        tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let item_set = cx.new(|cx| BuildSetSelector::item_set(session.clone(), cx));
        let passive_tree = cx.new(|cx| BuildSetSelector::passive_tree(session.clone(), cx));
        let database = cx.new(|cx| DatabaseBrowser::new(session.clone(), window, cx));
        let (pool, pool_subs) = PoolState::new(cx);
        let mut subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe(&session, |this, _, event, cx| {
                if matches!(event, SessionEvent::BuildReplaced) {
                    this.on_build_replaced(cx);
                }
            }),
            cx.observe(&item_set, |_, _, cx| cx.notify()),
            cx.observe(&passive_tree, |_, _, cx| cx.notify()),
            cx.observe(&database, |_, _, cx| cx.notify()),
            cx.subscribe(&database, |this, _, event: &DatabaseEvent, cx| {
                this.on_database_event(event, cx);
            }),
        ];
        subscriptions.extend(pool_subs);
        let mut tab = Self {
            session,
            tree,
            item_set,
            passive_tree,
            slots: SlotsState::default(),
            pool,
            database,
            shared: SharedState::default(),
            hover: HoverState::default(),
            display_preview: ItemPreview::default(),
            confirm: None,
            note: None,
            dialog: None,
            controls: None,
            craft_choice: Rc::default(),
            anoint_settings: Rc::default(),
            clipboard_status: None,
            open_count: 0,
            snapped: (0, false),
            scroll: ScrollHandle::new(),
            revision: 0,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab.reload_shared(cx);
        tab
    }

    /// The database browser of the tab.
    #[must_use]
    pub const fn database(&self) -> &Entity<DatabaseBrowser> {
        &self.database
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
        self.database.update(cx, DatabaseBrowser::hide);
    }

    /// Whether a dialog of the tab is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.confirm.is_some()
            || self.note.is_some()
            || self.dialog.is_some()
            || self.item_set.read(cx).is_manager_open()
            || self.passive_tree.read(cx).is_manager_open()
    }

    /// The open dialogs of the tab, for the shell modal layer.
    pub fn render_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        dialogs.extend(self.item_set.read(cx).render_dialog());
        dialogs.extend(self.passive_tree.read(cx).render_dialog());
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

    fn show_diffs(&self, cx: &App) -> bool {
        self.build(cx)
            .is_none_or(|build| build.view_state.show_item_stat_differences)
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let revision = self.session.read(cx).build_revision();
        if revision == self.revision {
            return;
        }
        self.revision = revision;
        self.sync_slots(cx);
        self.sync_pool(cx);
        self.refresh_previews(cx);
        cx.notify();
    }

    fn on_build_replaced(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        self.note = None;
        self.dialog = None;
        self.hover = HoverState::default();
        self.pool.clear_selection();
        self.reload_shared(cx);
        cx.notify();
    }

    fn on_database_event(&mut self, event: &DatabaseEvent, cx: &mut Context<Self>) {
        match event {
            DatabaseEvent::Open(raw) => self.open_item_text(raw.clone(), cx),
            DatabaseEvent::Hover(raw) => {
                self.hover.database_raw.clone_from(raw);
            }
            DatabaseEvent::Copy(raw) => self.copy_text(raw.clone(), cx),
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
        self.sync_row_focus(window, cx);
        self.render_layout(window, cx)
    }
}
