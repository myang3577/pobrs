//! The quick switcher (Mod+K): one search over the commands where the focus was, the game switch,
//! the tabs of the build, the other windows, the saved builds, the loadouts, socket groups, items,
//! passives, stats, and configuration options of the build, and the database. Enter runs the
//! selected row, Mod+Enter opens a saved build in a new window, and Escape closes the switcher.
//!
//! The rows come from the code that already describes them, so they stay up to date: the
//! commands from the action registry (doc comment and key binding), the tabs from
//! [`crate::tabs::TabId`], the windows from the window list, the builds from the saved build list,
//! the database from the entries of the Database page, and the rest from the views of the build and
//! its tabs.

mod commands;
mod database;
mod list;
mod objects;
mod places;
mod rows;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding,
    KeyContext, Render, SharedString, Subscription, Task, Window, actions, deferred, div,
    prelude::*, px, relative,
};
use list::{RowIcons, ShownEntry};
use pob_core::Game;
use pob_session::SessionError;
use pob_session::database::EntryArt;
use rubigo::{FocusNext, FocusPrevious, List, ListEvent, TextInput, TextInputEvent, Theme, layers};

pub use commands::{ActionListing, HIDDEN_ACTIONS, action_listing, game_row};
pub use objects::{BuildObjects, CalcStat, ConfigOptionEntry, NamedNode, StatEntry, object_rows};
pub use places::{build_rows, window_rows};
pub use rows::{RecentRows, SwitcherGroup, SwitcherRow, SwitcherTarget};

use crate::SessionController;
use crate::assets::row_icon::{CutIcons, IconReader};
use crate::rail::Page;
use crate::tabs::tree::raster::art_cache::TreeArtCache;

actions!(
    quick_switcher,
    [
        /// Select the row above the selected one.
        SelectPrevious,
        /// Select the row below the selected one.
        SelectNext,
        /// Close the switcher without a change.
        Close,
        /// Run the selected row; a saved build opens in a new window.
        RunInNewWindow,
    ]
);

/// Key context of the switcher. It is also a modal, so the shortcuts of the views wait.
const CONTEXT: &str = "QuickSwitcher";

const WIDTH: f32 = 560.;
const LIST_HEIGHT: f32 = 360.;
const TOP_OFFSET: f32 = 80.;

/// Binds the keys of the switcher.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some(CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(CONTEXT)),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            RunInNewWindow,
            Some(CONTEXT),
        ),
    ]);
}

/// What the switcher asks of the shell.
#[derive(Debug, Clone)]
pub enum SwitcherEvent {
    /// Close the switcher and run the target; a saved build opens in a new window when
    /// `new_window` is set.
    Run {
        /// What the row does.
        target: SwitcherTarget,
        /// Whether Mod+Enter ran the row.
        new_window: bool,
    },
    /// Close the switcher without a change.
    Close,
}

/// The active game of `session` and whether its data is loaded.
fn database_state(session: &Entity<SessionController>, cx: &App) -> (Game, bool) {
    let session = session.read(cx);
    let game = session.active_game();
    (game, session.is_data_loaded(game))
}

/// The quick switcher.
pub struct QuickSwitcher {
    rows: Vec<SwitcherRow>,
    session: Entity<SessionController>,
    /// The game of the rows of the database, and whether its data was loaded.
    database: (Game, bool),
    /// The page behind the switcher, whose rows come first.
    page: Option<Page>,
    /// The rows that match the search under their group headers, the best first.
    shown: Rc<RefCell<Vec<ShownEntry>>>,
    /// The pictures of the rows, which load after the rows.
    icons: Rc<RefCell<RowIcons>>,
    search: Entity<TextInput>,
    /// The list of the shown rows, which holds the selection.
    list: Entity<List>,
    focus_handle: FocusHandle,
    database_load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SwitcherEvent> for QuickSwitcher {}

impl QuickSwitcher {
    /// The switcher over `page` with the commands at the focus of `window`, the rows `places`, and
    /// the database of the active game of `session`. The command rows of `places` go with the other
    /// commands, by title. Call it before the switcher takes the focus.
    pub fn new(
        page: Option<Page>,
        places: Vec<SwitcherRow>,
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut rows = commands::command_rows(window, cx);
        let (commands, places): (Vec<_>, Vec<_>) = places
            .into_iter()
            .partition(|row| row.group == SwitcherGroup::Command);
        rows.extend(commands);
        rows.sort_by(|a, b| a.title.cmp(&b.title));
        rows.extend(places);
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Run a command, or find a page, build, gem, or item")
        });
        let shown: Rc<RefCell<Vec<ShownEntry>>> = Rc::default();
        let icons: Rc<RefCell<RowIcons>> = Rc::default();
        let list = list::new_list(&shown, &icons, cx);
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event, cx| match event {
                TextInputEvent::Change => this.refilter(cx),
                TextInputEvent::Submit => {
                    let selected = this.list.read(cx).selected_index();
                    this.run(selected, false, cx);
                }
                TextInputEvent::Cancel => cx.emit(SwitcherEvent::Close),
            }),
            cx.observe(&session, |this, session, cx| {
                if this.database != database_state(&session, cx) {
                    this.load_database(cx);
                }
            }),
            cx.subscribe(&list, |this, _, event, cx| {
                if let ListEvent::Activate(index) = *event {
                    this.run(Some(index), false, cx);
                }
            }),
        ];
        let mut switcher = Self {
            rows,
            database: database_state(&session, cx),
            session,
            page,
            shown,
            icons,
            search,
            list,
            focus_handle: cx.focus_handle(),
            database_load: Task::ready(()),
            _subscriptions: subscriptions,
        };
        switcher.refilter(cx);
        switcher.load_database(cx);
        switcher
    }

    /// Loads the rows of the database of the active game in place of the rows that the switcher
    /// has, then the pictures. The read of its thousands of entries does not hold up the switcher.
    fn load_database(&mut self, cx: &mut Context<Self>) {
        self.database = database_state(&self.session, cx);
        let (game, _) = self.database;
        let rows = self.session.read(cx).query(
            move |session| {
                let categories = session.database_entries(game)?.unwrap_or_default();
                Ok(database::database_rows(game, categories))
            },
            cx,
        );
        self.database_load = cx.spawn(async move |this, cx| {
            // The Database page shows a read error.
            let rows = rows.await.unwrap_or_default();
            let icons = this.update(cx, |this, cx| {
                this.rows.retain(|row| !rows::is_database(row));
                this.rows.extend(rows);
                // The list without a search has no entries of the database.
                if !this.search.read(cx).text().is_empty() {
                    let chosen = this.chosen_key(cx);
                    this.refilter(cx);
                    this.select_key(chosen.as_ref(), cx);
                }
                this.read_icons(game, cx)
            });
            let Ok(icons) = icons else { return };
            let icons = icons.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.icons.borrow_mut().extend(icons);
                this.list.update(cx, |_, cx| cx.notify());
            });
        });
    }

    /// Reads the pictures in `game` of the rows that have none yet.
    fn read_icons(&self, game: Game, cx: &mut App) -> Task<Result<RowIcons, SessionError>> {
        let known = self.icons.borrow();
        let arts: Vec<(SharedString, Arc<EntryArt>)> = self
            .rows
            .iter()
            .filter(|row| !known.contains_key(&row.key))
            .filter_map(|row| Some((row.key.clone(), Arc::clone(row.art.as_ref()?))))
            .collect();
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        let cut = cx.default_global::<CutIcons>().clone();
        self.session.read(cx).query(
            move |session| {
                let reader = IconReader::new(session, game, &art_cache, &cut);
                Ok(arts
                    .into_iter()
                    .map(|(key, art)| (key, reader.icon(&art)))
                    .collect())
            },
            cx,
        )
    }

    /// The key of the selected row when the user moved the selection from the best match.
    fn chosen_key(&self, cx: &App) -> Option<SharedString> {
        let selected = self.list.read(cx).selected_index()?;
        let shown = self.shown.borrow();
        let is_row = |entry: &ShownEntry| matches!(entry, ShownEntry::Row(_));
        if shown.iter().position(is_row) == Some(selected) {
            return None;
        }
        match shown.get(selected)? {
            ShownEntry::Row(row) => Some(row.key.clone()),
            ShownEntry::Header(_) => None,
        }
    }

    /// Selects the shown row with `key`, when the list has it.
    fn select_key(&self, key: Option<&SharedString>, cx: &mut Context<Self>) {
        let has_key =
            |entry: &ShownEntry| matches!(entry, ShownEntry::Row(row) if Some(&row.key) == key);
        let index = self.shown.borrow().iter().position(has_key);
        if index.is_some() {
            self.list
                .update(cx, |list, cx| list.set_selected(index, cx));
        }
    }

    /// The search field, which holds the focus while the switcher is open.
    #[must_use]
    pub fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }

    /// The rows that match the search, in the order of the list.
    fn shown_rows(&self) -> Vec<SwitcherRow> {
        self.shown
            .borrow()
            .iter()
            .filter_map(|entry| match entry {
                ShownEntry::Row(row) => Some(row.clone()),
                ShownEntry::Header(_) => None,
            })
            .collect()
    }

    /// The titles of the rows that match the search, in the order of the list.
    #[must_use]
    pub fn shown_titles(&self) -> Vec<SharedString> {
        self.shown_rows().into_iter().map(|row| row.title).collect()
    }

    /// The groups of the headers of the list, in order.
    #[must_use]
    pub fn shown_groups(&self) -> Vec<SwitcherGroup> {
        self.shown
            .borrow()
            .iter()
            .filter_map(|entry| match entry {
                ShownEntry::Header(group) => Some(*group),
                ShownEntry::Row(_) => None,
            })
            .collect()
    }

    /// The shown row with the title `title`.
    #[must_use]
    pub fn shown_row(&self, title: &str) -> Option<SwitcherRow> {
        self.shown_rows().into_iter().find(|row| row.title == title)
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).text().to_string();
        let order = rows::ranked(&self.rows, &text, self.page, &RecentRows::keys(cx));
        let shown = list::grouped(&self.rows, &order);
        let count = shown.len();
        *self.shown.borrow_mut() = shown;
        self.list.update(cx, |list, cx| list.reset(count, cx));
        cx.notify();
    }

    /// Runs the shown row `index`.
    fn run(&mut self, index: Option<usize>, new_window: bool, cx: &mut Context<Self>) {
        let entry = index.and_then(|index| self.shown.borrow().get(index).cloned());
        if let Some(ShownEntry::Row(row)) = entry {
            RecentRows::record(row.key, cx);
            cx.emit(SwitcherEvent::Run {
                target: row.target,
                new_window,
            });
        }
    }
}

impl Focusable for QuickSwitcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for QuickSwitcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let search = self.search.focus_handle(cx);
        let search_after_click = search.clone();
        let mut key_context = KeyContext::default();
        key_context.add("Modal");
        key_context.add(CONTEXT);
        let panel = div()
            .id("quick-switcher")
            .debug_selector(|| "quick-switcher".to_owned())
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.list.update(cx, |list, cx| list.select_by(-1, cx));
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.list.update(cx, |list, cx| list.select_by(1, cx));
            }))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(SwitcherEvent::Close)))
            .on_action(cx.listener(|this, _: &RunInNewWindow, _, cx| {
                let selected = this.list.read(cx).selected_index();
                this.run(selected, true, cx);
            }))
            // The search keeps the focus: Tab would move it to the controls behind the backdrop,
            // and a click on a row would leave it in the list, where typing does not search.
            .capture_action(move |_: &FocusNext, window, cx| {
                window.focus(&search, cx);
                cx.stop_propagation();
            })
            .capture_action({
                let search = self.search.focus_handle(cx);
                move |_: &FocusPrevious, window, cx| {
                    window.focus(&search, cx);
                    cx.stop_propagation();
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, move |_, window, cx| {
                window.focus(&search_after_click, cx);
            })
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(theme.space.md)
            .w(px(WIDTH))
            .max_w(relative(0.92))
            .p(theme.space.md)
            .bg(theme.colors.surface)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .rounded(theme.border.radius)
            .child(self.search.clone())
            .child(div().h(px(LIST_HEIGHT)).child(self.list.clone()));
        let backdrop = div()
            .id("quick-switcher-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(TOP_OFFSET))
            .bg(theme.colors.backdrop)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(SwitcherEvent::Close)),
            )
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(panel);
        deferred(backdrop).with_priority(layers::MODAL)
    }
}
