//! The Configuration tab (upstream `ConfigTab.lua`): the config set, the options of the game in
//! their sections with the search and Show All, and the custom modifiers.

mod browser;
mod catalog;
mod custom;
mod hover;
mod option;
mod preview;
mod render;
mod row;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, KeyBinding, ScrollHandle,
    Subscription, Task, Window, actions, point, px,
};
use pob_app::ConfigSectionView;
use pob_core::Game;
use pob_workbench::settings::view_state::ViewStateChange;
use rubigo::{TextInput, TextInputEvent};

use self::catalog::CatalogLayout;
use self::custom::CustomMods;
use self::hover::{FocusWithin, Hover};
use self::option::OptionControl;
use self::preview::Preview;
use self::row::SectionModel;
use crate::widgets::sets::BuildSetSelector;
use crate::workbench::WorkbenchStore;

/// Key context of the shell while the Configuration tab shows.
pub(crate) const CONFIG_CONTEXT: &str = "ConfigurationTab";
/// The longest search of upstream.
const SEARCH_LIMIT: usize = 100;

actions!(
    configuration,
    [
        /// Focus the search of the Configuration tab.
        FocusConfigSearch,
        /// Show or hide the stat changes in the tooltips of the Configuration tab.
        ToggleConfigDiffs,
    ]
);

/// Binds the search and stat change keys of the tab. The search key also works from a text
/// field, so the user can go to the search while typing a value.
pub(crate) fn bind_keys(cx: &mut App) {
    let search = Some(CONFIG_CONTEXT);
    let diffs = Some("ConfigurationTab && !TextControl");
    cx.bind_keys([
        KeyBinding::new("ctrl-f", FocusConfigSearch, search),
        KeyBinding::new("ctrl-d", ToggleConfigDiffs, diffs),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-f", FocusConfigSearch, search),
            KeyBinding::new("cmd-d", ToggleConfigDiffs, diffs),
        ]);
    }
    browser::bind_keys(cx);
}

/// Empties a search field and puts the focus in it, as its clear button does.
fn clear_search_field(search: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
    search.update(cx, |search, cx| search.set_text("", cx));
    window.focus(&search.focus_handle(cx), cx);
}

/// The config options of a game, as the tab loads them.
enum Catalog {
    /// The game data of the build is not loaded.
    Unloaded,
    Loading {
        _task: Task<()>,
    },
    Ready(Arc<[ConfigSectionView]>),
    Failed(String),
}

/// The Configuration tab of the active build.
pub struct ConfigTab {
    store: Entity<WorkbenchStore>,
    selector: Entity<BuildSetSelector>,
    search: Entity<TextInput>,
    custom: Entity<CustomMods>,
    preview: Entity<Preview>,
    catalog: Catalog,
    catalog_game: Option<Game>,
    show_all: bool,
    collapsed: HashSet<String>,
    controls: HashMap<String, OptionControl>,
    /// The sections that the last frame drew.
    frame: Vec<SectionModel>,
    hover: Hover,
    /// The focus trackers of the option rows, by option id.
    row_focus: HashMap<String, FocusWithin>,
    scroll: ScrollHandle,
    layout: CatalogLayout,
    _subscriptions: Vec<Subscription>,
}

impl ConfigTab {
    /// Creates the tab for the build of `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let selector = cx.new(|cx| BuildSetSelector::config_set(store.clone(), cx));
        let search = cx.new(|cx| {
            TextInput::new(window, cx)
                .placeholder("Search")
                .max_chars(SEARCH_LIMIT)
        });
        let custom = cx.new(|cx| CustomMods::new(store.clone(), window, cx));
        let preview = cx.new(|_| Preview::default());
        let subscriptions = vec![
            cx.observe(&store, |tab, _, cx| tab.sync(cx)),
            cx.observe(&selector, |_, _, cx| cx.notify()),
            cx.observe(&custom, |_, _, cx| cx.notify()),
            cx.observe(&preview, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |tab, _, event, cx| {
                if *event == TextInputEvent::Change {
                    tab.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }),
        ];
        let mut tab = Self {
            store,
            selector,
            search,
            custom,
            preview,
            catalog: Catalog::Unloaded,
            catalog_game: None,
            show_all: false,
            collapsed: HashSet::new(),
            controls: HashMap::new(),
            frame: Vec::new(),
            hover: Hover::default(),
            row_focus: HashMap::new(),
            scroll: ScrollHandle::new(),
            layout: CatalogLayout::default(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// Loads the options of the game of the build when the game or its data changes, and updates
    /// the stat change of the hovered option.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let (game, loaded) = {
            let store = self.store.read(cx);
            let game = store.build().map(|build| build.game);
            (game, game.is_some_and(|game| store.is_data_loaded(game)))
        };
        let wanted = game.filter(|_| loaded);
        if wanted != self.catalog_game
            || (wanted.is_some() && matches!(self.catalog, Catalog::Unloaded))
        {
            self.load_catalog(wanted, cx);
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    fn load_catalog(&mut self, game: Option<Game>, cx: &mut Context<Self>) {
        self.catalog_game = game;
        self.controls.clear();
        self.row_focus.clear();
        self.frame.clear();
        self.hover = Hover::default();
        let Some(game) = game else {
            self.catalog = Catalog::Unloaded;
            return;
        };
        let request = self
            .store
            .read(cx)
            .query(move |workbench| workbench.list_config_options(game), cx);
        self.catalog = Catalog::Loading {
            _task: cx.spawn(async move |tab, cx| {
                let result = request.await;
                let _ = tab.update(cx, |tab, cx| {
                    if tab.catalog_game == Some(game) {
                        tab.catalog = match result {
                            Ok(sections) => Catalog::Ready(sections.into()),
                            Err(error) => Catalog::Failed(error.to_string()),
                        };
                        cx.notify();
                    }
                });
            }),
        };
    }

    /// The search text, without the spaces around it.
    fn query(&self, cx: &App) -> String {
        self.search.read(cx).text().trim().to_owned()
    }

    /// Whether a section shows its rows. A search opens every section, as upstream does.
    fn is_open(&self, name: &str, searching: bool) -> bool {
        searching || !self.collapsed.contains(name)
    }

    /// Collapses or expands a section. The state stays for when a search ends.
    fn toggle_section(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.collapsed.remove(name) {
            self.collapsed.insert(name.to_owned());
        }
        cx.notify();
    }

    fn toggle_show_all(&mut self, cx: &mut Context<Self>) {
        self.show_all = !self.show_all;
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        clear_search_field(&self.search, window, cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Whether the tooltips show stat changes. The Configuration tab shares the toggle of the
    /// items (upstream `ItemsTab`), which the build saves.
    fn shows_diffs(&self, cx: &App) -> bool {
        self.store
            .read(cx)
            .build()
            .is_none_or(|build| build.view_state.show_item_stat_differences)
    }

    /// Shows or hides the stat changes of the tooltips (Ctrl+D).
    pub(crate) fn toggle_diffs(&mut self, cx: &mut Context<Self>) {
        let show = !self.shows_diffs(cx);
        self.store.update(cx, |store, cx| {
            if store.build().is_some() {
                store.set_view_state(ViewStateChange::ItemStatDifferences { show }, cx);
            }
        });
        self.refresh_preview(cx);
        self.custom.update(cx, CustomMods::refresh_preview);
        cx.notify();
    }

    /// Starts the tab afresh when another tab opens: no search, no hover, all sections open, and
    /// the top of the view.
    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.show_all = false;
        self.collapsed.clear();
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.hover = Hover::default();
        self.refresh_preview(cx);
        self.custom.update(cx, CustomMods::leave);
    }

    /// Whether the config set manager or the Mod Browser is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.selector.read(cx).is_manager_open() || self.custom.read(cx).is_browser_open()
    }

    /// The dialogs of the tab, for the modal layer of the shell.
    pub(crate) fn render_dialogs(&self, cx: &App) -> Vec<AnyElement> {
        self.selector
            .read(cx)
            .render_dialog()
            .into_iter()
            .chain(self.custom.read(cx).render_browser())
            .collect()
    }

    /// Whether Show All shows the options that the build does not use.
    #[must_use]
    pub const fn shows_all(&self) -> bool {
        self.show_all
    }

    /// The search field.
    #[must_use]
    pub const fn search(&self) -> &Entity<TextInput> {
        &self.search
    }
}
