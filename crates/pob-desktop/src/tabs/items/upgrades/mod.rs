//! The items that can replace the item of the selected slot: the other items of the build, the
//! shared items, the item databases, and the results of the trade search in one list, with the
//! change of the damage and of the hit pool that each one makes.

mod filters;
mod hover;
mod menu;
mod ranking;
mod render;
mod row;

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, EventEmitter, Focusable, Point, ScrollHandle, Subscription, Task,
    WeakEntity, Window,
};
use pob_build::trade::TradeSlot;
use pob_core::Game;
use pob_session::library::SharedItemView;
use pob_session::views::items::database::upgrades::{
    UpgradeItem, UpgradeOrder, UpgradeOrigin, UpgradeSource,
};
use pob_session::views::items::database::{
    CatalogItem, CharacterLimits, DatabaseKind, catalog_item_matches_slot, item_filter,
    league_options, type_options,
};
use pob_session::views::items::pool::{resolve_ctrl_click_slot, socketed_ids, usage_text};
use pob_session::views::jewel_views::TreeJewelSocketView;
use pob_session::{BuildSession, SessionError};
use rubigo::TextInput;

pub use self::filters::UpgradeSort;
use self::filters::{FilterControls, SlotFilter, UpgradeFilters};
use self::hover::LockedRowCard;
use self::ranking::Ranking;
use self::render::ListArea;
use super::ItemsTab;
use crate::session::{SessionController, SessionEvent};
use crate::widgets::input::focus_within::{BoundsCell, FocusTargets};
use crate::widgets::item_card::ItemPreview;
use crate::widgets::keywords::TooltipLock;

/// What the list asks of the Gear page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpgradeEvent {
    /// Open the item in the editor.
    Open(UpgradeOrigin, String),
    /// Equip the item in the slot.
    Equip(UpgradeOrigin, String, TradeSlot),
    /// Add item text to the build.
    Add(String),
    /// The item text under the pointer changed, for the copy key.
    Hover(Option<String>),
    /// Copy item text.
    Copy(String),
    /// Take the item off the slot.
    Unequip(String),
    /// Delete the item of the build or the shared item.
    Delete(UpgradeOrigin),
}

/// The slot or the socket that the list is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct UpgradePlace {
    /// The name in the page.
    pub(super) name: String,
    pub(super) slot: TradeSlot,
    /// Whether the selection is an item of a list, so that only the heading names the slot.
    pub(super) named: bool,
    /// The build item that is there.
    pub(super) item: Option<u32>,
}

/// The load state of the list of a database.
#[derive(Debug, Clone)]
enum ListState {
    /// The list is loading.
    Loading,
    /// The list failed to load.
    Failed(String),
    /// The items of the list.
    Ready(Arc<Vec<UpgradeItem>>),
}

/// An item of the list: the source that has it, and its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpgradeRow {
    source: UpgradeSource,
    index: usize,
}

/// The upgrades of the selected slot.
pub struct UpgradeBrowser {
    session: Entity<SessionController>,
    /// The page, for the menus of the items of the build and the shared items.
    tab: WeakEntity<ItemsTab>,
    game: Game,
    loaded: bool,
    place: Option<UpgradePlace>,
    filters: UpgradeFilters,
    controls: FilterControls,
    /// Whether the list has little width.
    compact: bool,
    databases: HashMap<DatabaseKind, ListState>,
    database_tasks: HashMap<DatabaseKind, Task<()>>,
    build_items: Arc<Vec<UpgradeItem>>,
    shared: Vec<(SharedItemView, Vec<String>)>,
    shared_items: Arc<Vec<UpgradeItem>>,
    /// The results of the last trade search for each slot.
    trade: Vec<(TradeSlot, Vec<UpgradeItem>)>,
    trade_items: Arc<Vec<UpgradeItem>>,
    /// The filtered and sorted items.
    rows: Vec<UpgradeRow>,
    ranking: Ranking,
    /// Whether the page draws the list.
    shown: bool,
    revision: u64,
    hovered: Option<(UpgradeRow, BoundsCell)>,
    row_focus: FocusTargets<UpgradeRow>,
    preview: ItemPreview,
    lock: TooltipLock<LockedRowCard>,
    area: ListArea,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<UpgradeEvent> for UpgradeBrowser {}

impl UpgradeBrowser {
    /// The upgrades for the active build of `session` on the page `tab`.
    pub(super) fn new(
        session: Entity<SessionController>,
        tab: WeakEntity<ItemsTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe(&session, |this, _, event, cx| {
                if matches!(event, SessionEvent::BuildReplaced) {
                    this.reset(cx);
                }
            }),
        ];
        let controls = FilterControls::new(window, &mut subscriptions, cx);
        let game = session.read(cx).active_game();
        let mut browser = Self {
            session,
            tab,
            game,
            loaded: false,
            place: None,
            filters: UpgradeFilters::default(),
            controls,
            compact: false,
            databases: HashMap::new(),
            database_tasks: HashMap::new(),
            build_items: Arc::default(),
            shared: Vec::new(),
            shared_items: Arc::default(),
            trade: Vec::new(),
            trade_items: Arc::default(),
            rows: Vec::new(),
            ranking: Ranking::default(),
            shown: false,
            revision: 0,
            hovered: None,
            row_focus: FocusTargets::default(),
            preview: ItemPreview::default(),
            lock: TooltipLock::default(),
            area: ListArea::default(),
            _subscriptions: subscriptions,
        };
        browser.sync(cx);
        browser
    }

    /// The scroll position of the panel that has the list.
    pub(super) const fn scroll(&self) -> &ScrollHandle {
        &self.area.scroll
    }

    /// The listed items of `source`, filtered and sorted.
    #[must_use]
    pub fn items(&self, source: UpgradeSource) -> Vec<&CatalogItem> {
        self.rows
            .iter()
            .filter(|row| source == UpgradeSource::All || row.source == source)
            .filter_map(|row| Some(&self.item(*row)?.item))
            .collect()
    }

    /// The listed rows, filtered and sorted.
    #[must_use]
    pub fn rows(&self) -> &[UpgradeRow] {
        &self.rows
    }

    /// What sorts the list.
    #[must_use]
    pub const fn sort(&self) -> &UpgradeSort {
        &self.filters.sort
    }

    /// The items of `source`. Empty until they are loaded.
    fn list(&self, source: UpgradeSource) -> &[UpgradeItem] {
        match source {
            UpgradeSource::All => &[],
            UpgradeSource::Build => &self.build_items,
            UpgradeSource::Shared => &self.shared_items,
            UpgradeSource::Trade => &self.trade_items,
            UpgradeSource::Database(kind) => match self.databases.get(&kind) {
                Some(ListState::Ready(items)) => items,
                _ => &[],
            },
        }
    }

    fn item(&self, row: UpgradeRow) -> Option<&UpgradeItem> {
        self.list(row.source).get(row.index)
    }

    /// The sources that the chosen source shows.
    fn sources(&self) -> impl Iterator<Item = UpgradeSource> + '_ {
        let chosen = self.filters.from;
        UpgradeSource::lists(self.game)
            .iter()
            .copied()
            .filter(move |source| chosen == UpgradeSource::All || *source == chosen)
    }

    /// Shows the upgrades of `place`.
    pub(super) fn set_place(&mut self, place: Option<UpgradePlace>, cx: &mut Context<Self>) {
        if self.place != place {
            self.place = place;
            self.refilter(cx);
        }
    }

    /// Sets the shared items, each with the slots of the build that take it.
    pub(super) fn set_shared(
        &mut self,
        items: Vec<(SharedItemView, Vec<String>)>,
        cx: &mut Context<Self>,
    ) {
        if self.shared != items {
            self.shared = items;
            self.read_shared();
            self.refilter(cx);
        }
    }

    /// Sets whether the list has little width.
    pub(super) const fn set_compact(&mut self, compact: bool) {
        self.compact = compact;
    }

    /// Lists the items `found` that the trade search found for `slot`, each with its text and its
    /// price, in place of those of the search before.
    pub(super) fn set_trade_results(
        &mut self,
        slot: &TradeSlot,
        found: &[(String, String)],
        cx: &mut Context<Self>,
    ) {
        let items = found
            .iter()
            .map(|(raw, price)| UpgradeItem::of_trade(raw, price.clone(), slot, self.known_items()))
            .collect();
        self.trade.retain(|(known, _)| known != slot);
        self.trade.push((slot.clone(), items));
        self.read_trade();
        self.refilter(cx);
    }

    fn read_trade(&mut self) {
        let items = self.trade.iter().flat_map(|(_, items)| items).cloned();
        self.trade_items = Arc::new(items.collect());
    }

    /// Lists every item of the build, also the items that do not fit the selected slot.
    pub(super) fn show_all_build_items(&mut self, cx: &mut Context<Self>) {
        self.filters.clear();
        self.filters.from = UpgradeSource::Build;
        self.filters.slot = SlotFilter::Any;
        self.controls
            .search
            .update(cx, |search, cx| search.set_text("", cx));
        self.filters.item.query.clear();
        self.on_filter_change(cx);
    }

    /// Lists the items again from the top of the list after a change of a filter.
    fn on_filter_change(&mut self, cx: &mut Context<Self>) {
        self.area.scroll_to_first();
        self.refilter(cx);
    }

    /// Shows the first source and sorts by damage again, as for a new build.
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.filters.from = UpgradeSource::All;
        self.filters.sort = UpgradeSort::default();
        self.filters.clear();
        self.trade.clear();
        self.read_trade();
        self.hovered = None;
        self.area.scroll.set_offset(Point::default());
        self.refilter(cx);
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let game = session.active_game();
        let loaded = session.is_data_loaded(game);
        let revision = session.build_revision();
        let changed = game != self.game || loaded != self.loaded;
        if changed {
            self.game = game;
            self.loaded = loaded;
            self.databases.clear();
            self.database_tasks.clear();
        }
        for kind in DatabaseKind::for_game(game) {
            self.ensure_database(*kind, cx);
        }
        if changed || revision != self.revision {
            self.revision = revision;
            self.build_items = Arc::new(session_items(self.session.read(cx)));
            self.refilter(cx);
        }
        cx.notify();
    }

    /// The items of the databases that give an item text its item type.
    fn known_items(&self) -> Vec<&CatalogItem> {
        [DatabaseKind::Unique, DatabaseKind::Rare]
            .into_iter()
            .flat_map(|kind| self.list(UpgradeSource::Database(kind)))
            .map(|item| &item.item)
            .collect()
    }

    fn read_shared(&mut self) {
        let known = self.known_items();
        let items = self
            .shared
            .iter()
            .map(|(item, slots)| UpgradeItem::of_shared(item, slots, known.iter().copied()))
            .collect();
        self.shared_items = Arc::new(items);
    }

    /// Loads the list of `kind` when the game data is loaded and the list is not there.
    fn ensure_database(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        if !self.loaded || self.databases.contains_key(&kind) {
            return;
        }
        let game = self.game;
        self.databases.insert(kind, ListState::Loading);
        let query = self
            .session
            .read(cx)
            .query(move |session| list_items(session, kind, game), cx);
        let task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                if this.game != game {
                    return;
                }
                let state = match result {
                    Ok(items) => ListState::Ready(Arc::new(items)),
                    Err(error) => ListState::Failed(error.to_string()),
                };
                this.databases.insert(kind, state);
                this.read_shared();
                this.refilter(cx);
            });
        });
        self.database_tasks.insert(kind, task);
    }

    /// Filters and sorts the items again, and calculates their changes after a delay.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        self.update_ranking_key();
        self.resort(cx);
        let items = || {
            self.sources()
                .flat_map(|source| self.list(source))
                .map(|item| &item.item)
        };
        let options = (type_options(items()), league_options(items()));
        let place = self.place.as_ref().map(|place| place.name.as_str());
        self.controls
            .refresh(self.game, &self.filters, place, options, cx);
        self.rank(true, cx);
    }

    /// Filters and sorts the items again.
    fn resort(&mut self, cx: &mut Context<Self>) {
        let limits = CharacterLimits::of(self.session.read(cx).build());
        let mut filters = self.filters.item.clone();
        if let SlotFilter::Named(slot) = &self.filters.slot {
            filters.slot.clone_from(slot);
        }
        let passes = item_filter(&filters, &limits, self.game);
        let build = self.session.read(cx).build();
        let place = self
            .place
            .as_ref()
            .filter(|_| self.filters.slot == SlotFilter::Selected);
        let fits = |item: &UpgradeItem| {
            place.is_none_or(|place| {
                let current = place.item.map(UpgradeOrigin::Build);
                current != Some(item.origin)
                    && item.fits(self.game, &place.slot)
                    && !build.is_some_and(|build| {
                        is_in_other_socket(&build.jewel_sockets, item.origin, &place.slot)
                    })
                    && self.ranking.can_fit(&item.item.raw)
            })
        };
        let stat = self.sort_column();
        let order = |item: &UpgradeItem| match stat {
            Some(stat) => {
                UpgradeOrder::by_change(item, self.ranking.order_change(&item.item.raw, stat))
            }
            None => UpgradeOrder::by_name(item),
        };
        let mut rows = Vec::new();
        for source in self.sources() {
            for (index, item) in self.list(source).iter().enumerate() {
                if fits(item) && passes(&item.item) {
                    rows.push((order(item), UpgradeRow { source, index }));
                }
            }
        }
        rows.sort_by(|(left, _), (right, _)| left.compare(right));
        let rows = rows.into_iter().map(|(_, row)| row).collect();
        self.rows = rows;
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Stops the calculation while the page does not draw the list.
    pub(super) fn hide(&mut self, _: &mut Context<Self>) {
        self.lock.clear();
        self.shown = false;
        self.ranking.stop();
    }

    /// Focuses the search field.
    pub(super) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let search = self.controls.search.clone();
        search.update(cx, TextInput::select_all_text);
        window.focus(&search.focus_handle(cx), cx);
    }

    /// The slot that a Ctrl+click (with Shift for the other slot) on `item` equips it in.
    fn default_slot(&self, item: &UpgradeItem, shift: bool, cx: &App) -> Option<TradeSlot> {
        let build = self.session.read(cx).build()?;
        let slot = resolve_ctrl_click_slot(
            item.item.default_slot.as_deref(),
            build.sets.weapon_set,
            shift,
            |slot| match &item.slots {
                Some(slots) => slots.iter().any(|known| known == slot),
                None => {
                    build.equipment_slots.iter().any(|known| known == slot)
                        && catalog_item_matches_slot(self.game, slot, &item.item)
                }
            },
        );
        slot.map(TradeSlot::Slot)
    }

    /// Where the Equip button of `item` puts it: the selected slot, or the slot of the item while
    /// the list shows the items of other slots.
    fn equip_slot(&self, item: &UpgradeItem, cx: &App) -> Option<TradeSlot> {
        match (&self.filters.slot, &self.place) {
            (SlotFilter::Selected, Some(place)) => match &place.slot {
                // Only the calculation knows whether the socket takes the jewel.
                TradeSlot::Socket(_) if !self.ranking.fits(&item.item.raw) => None,
                slot => Some(slot.clone()),
            },
            _ => self
                .default_slot(item, false, cx)
                .filter(|slot| !self.is_equipped_in(item, slot, cx)),
        }
    }

    /// Whether `item` is the item of the build in `slot`.
    fn is_equipped_in(&self, item: &UpgradeItem, slot: &TradeSlot, cx: &App) -> bool {
        let (UpgradeOrigin::Build(id), TradeSlot::Slot(slot)) = (item.origin, slot) else {
            return false;
        };
        self.session.read(cx).build().is_some_and(|build| {
            build
                .items
                .iter()
                .any(|item| item.id == id && item.slot == *slot)
        })
    }
}

/// Whether another tree socket than `slot` holds `item` of the build. Equip moves such a jewel,
/// but the calculation of its change adds a copy, so the change is wrong.
fn is_in_other_socket(
    sockets: &[TreeJewelSocketView],
    item: UpgradeOrigin,
    slot: &TradeSlot,
) -> bool {
    let (UpgradeOrigin::Build(id), TradeSlot::Socket(node)) = (item, slot) else {
        return false;
    };
    sockets
        .iter()
        .any(|socket| socket.item_id == Some(id) && socket.node_id != *node)
}

/// The items of the build that is open in `session`, each with where the build uses it.
fn session_items(session: &SessionController) -> Vec<UpgradeItem> {
    session.build().map_or_default(|build| {
        let socketed = socketed_ids(&build.jewel_sockets);
        build
            .all_items
            .iter()
            .map(|item| UpgradeItem::of_build(item, usage_text(item, &build.sets, &socketed)))
            .collect()
    })
}

fn list_items(
    session: &BuildSession,
    kind: DatabaseKind,
    game: Game,
) -> Result<Vec<UpgradeItem>, SessionError> {
    let items: Vec<CatalogItem> = match kind {
        DatabaseKind::Unique => session
            .list_uniques(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
        DatabaseKind::Rare => session
            .list_rares(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
        DatabaseKind::Viscera => session
            .list_viscera(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
    };
    Ok(items
        .into_iter()
        .map(|item| UpgradeItem::of_database(kind, item))
        .collect())
}

#[cfg(test)]
mod tests {
    use pob_build::trade::TradeSlot;
    use pob_session::views::items::database::upgrades::UpgradeOrigin;
    use pob_session::views::jewel_views::TreeJewelSocketView;

    use super::is_in_other_socket;

    #[test]
    fn a_jewel_of_another_socket_is_no_upgrade() {
        let sockets = [(1, Some(7)), (2, None)].map(|(node_id, item_id)| TreeJewelSocketView {
            node_id,
            node_name: String::new(),
            item_id,
            item_title: None,
        });
        let used = |item, node| is_in_other_socket(&sockets, item, &TradeSlot::Socket(node));
        assert!(used(UpgradeOrigin::Build(7), 2));
        assert!(!used(UpgradeOrigin::Build(7), 1), "its own socket");
        assert!(!used(UpgradeOrigin::Build(8), 2), "a free jewel");
        assert!(!used(UpgradeOrigin::Shared(7), 2), "not a build item");
    }
}
