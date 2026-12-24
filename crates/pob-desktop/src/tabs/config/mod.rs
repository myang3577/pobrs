//! The Config tab (upstream `ConfigTab.lua`): the config set, a chip for each changed option, the
//! options of the game in groups by subject with the search and Show All, and the custom
//! modifiers.

mod browser;
pub(crate) mod catalog;
mod custom;
mod effects;
mod hover;
mod menu;
pub(crate) mod option;
mod page;
mod preview;
pub(crate) mod render;
pub(crate) mod row;
mod subject;
mod switcher;

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, ScrollHandle, Subscription, Window,
    actions, point, px,
};
use pob_core::Game;
use rubigo::{TextInput, TextInputEvent};

use self::catalog::Catalog;
use self::custom::CustomMods;
use self::effects::Effects;
use self::hover::Hover;
use self::option::OptionControl;
use self::page::Page;
use self::page::columns::Columns;
use self::page::reveal::Reveal;
use self::preview::Preview;
use self::subject::Subject;
use crate::session::SessionController;
use crate::widgets::input::focus_within::FocusWithin;
use crate::widgets::sets::BuildSetSelector;

/// The longest search of upstream.
const SEARCH_LIMIT: usize = 100;

actions!(
    config,
    [
        /// Show all config options, or only the options that the build uses.
        ToggleShowAllOptions,
    ]
);

/// Binds the keys of the modifier browser of the tab.
pub(crate) fn bind_keys(cx: &mut App) {
    browser::bind_keys(cx);
}

/// Empties a search field and puts the focus in it, as its clear button does.
fn clear_search_field(search: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
    search.update(cx, |search, cx| search.set_text("", cx));
    window.focus(&search.focus_handle(cx), cx);
}

/// The Config tab of the active build.
pub struct ConfigTab {
    session: Entity<SessionController>,
    selector: Entity<BuildSetSelector>,
    search: Entity<TextInput>,
    custom: Entity<CustomMods>,
    preview: Entity<Preview>,
    effects: Entity<Effects>,
    catalog: Catalog,
    catalog_game: Option<Game>,
    show_all: bool,
    collapsed: HashSet<Subject>,
    /// The controls of the number and list options, by option id, and whether each is compact.
    controls: HashMap<String, (bool, OptionControl)>,
    /// The options that the last frame drew.
    page: Page,
    /// The options without the search, while a search hides some of them.
    unfiltered: Option<Page>,
    columns: Columns,
    reveal: Reveal,
    hover: Hover,
    /// The focus trackers of the option rows, by option id.
    row_focus: HashMap<String, FocusWithin>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl ConfigTab {
    /// Creates the tab for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let selector = cx.new(|cx| BuildSetSelector::config_set(session.clone(), cx));
        let search = cx.new(|cx| TextInput::search(window, cx).max_chars(SEARCH_LIMIT));
        let custom = cx.new(|cx| CustomMods::new(session.clone(), window, cx));
        let preview = cx.new(|_| Preview::default());
        let effects = cx.new(|_| Effects::new(session.clone()));
        let subscriptions = vec![
            cx.observe(&session, |tab, _, cx| tab.sync(cx)),
            cx.observe(&selector, |_, _, cx| cx.notify()),
            cx.observe(&custom, |_, _, cx| cx.notify()),
            cx.observe(&preview, |_, _, cx| cx.notify()),
            cx.observe(&effects, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |tab, search, event, cx| {
                // Escape empties the search, as a search field of a web page does.
                if *event == TextInputEvent::Cancel {
                    search.update(cx, |search, cx| search.set_text("", cx));
                }
                if matches!(event, TextInputEvent::Change | TextInputEvent::Cancel) {
                    tab.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }),
        ];
        let mut tab = Self {
            session,
            selector,
            search,
            custom,
            preview,
            effects,
            catalog: Catalog::Unloaded,
            catalog_game: None,
            show_all: false,
            collapsed: HashSet::new(),
            controls: HashMap::new(),
            page: Page::default(),
            unfiltered: None,
            columns: Columns::default(),
            reveal: Reveal::default(),
            hover: Hover::default(),
            row_focus: HashMap::new(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// Loads the options of the game of the build when the game or its data changes, and updates
    /// the stat change of the hovered option.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let (game, loaded) = {
            let session = self.session.read(cx);
            let game = session.build().map(|build| build.game);
            (game, game.is_some_and(|game| session.is_data_loaded(game)))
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
        self.page = Page::default();
        self.unfiltered = None;
        self.reveal = Reveal::default();
        self.hover = Hover::default();
        self.catalog = Catalog::load(&self.session, game, cx, |tab| {
            (&mut tab.catalog, tab.catalog_game)
        });
    }

    /// The search text, without the spaces around it.
    fn query(&self, cx: &App) -> String {
        self.search.read(cx).text().trim().to_owned()
    }

    /// Hides or shows the options of a group. The state stays for when a search ends.
    fn toggle_group(&mut self, subject: Subject, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&subject) {
            self.collapsed.insert(subject);
        }
        cx.notify();
    }

    pub(crate) fn toggle_show_all_options(
        &mut self,
        _: &ToggleShowAllOptions,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_show_all(cx);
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

    /// Starts the tab afresh when another tab opens: no search, no hover, all groups open, and
    /// the top of the view.
    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.show_all = false;
        self.collapsed.clear();
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.hover = Hover::default();
        self.reveal = Reveal::default();
        self.effects.update(cx, |effects, _| effects.stop());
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

#[cfg(test)]
mod tests;
