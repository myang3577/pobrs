//! The Config view of the Compare tab (upstream `CompareTab:LayoutConfigView`): the config set of
//! the active build and the copy of the config of the compared build, the search and Show All,
//! and the options of both builds side by side in their sections, each editable.

mod frame;
mod render;

use std::collections::HashMap;

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, KeyBinding, ScrollHandle,
    Subscription, Window, point, px,
};
use pob_core::Game;
use pob_data_gen::game_data::ConfigOptionValue;
use pob_session::edit::sets::compare::ComparedEdit;
use pob_session::views::compare::config::{SECTION_GAP, SECTION_WIDTH};
use pob_session::views::config_tab::{config_edit, value_text};
use rubigo::{TextInput, TextInputEvent};

use self::frame::{SectionFrame, Side, find_row};
use super::ComparedBuilds;
use crate::tabs::config::FocusConfigSearch;
use crate::tabs::config::catalog::{Catalog, CatalogLayout};
use crate::tabs::config::option::{OptionControl, OptionInput};
use crate::widgets::focus_within::FocusWithin;
use crate::widgets::sets::BuildSetSelector;

/// Key context of the shell while the Config view of the Compare tab shows.
pub(crate) const COMPARE_CONFIG_CONTEXT: &str = "CompareConfigView";
/// The longest search of upstream.
const SEARCH_LIMIT: usize = 100;

/// Binds the key that focuses the search of the view (Ctrl+F).
pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(COMPARE_CONFIG_CONTEXT);
    cx.bind_keys([KeyBinding::new("ctrl-f", FocusConfigSearch, context)]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-f", FocusConfigSearch, context)]);
    }
}

/// The Config view of the Compare tab. The search and Show All stay while another view shows.
pub(crate) struct CompareConfig {
    model: Entity<ComparedBuilds>,
    selector: Entity<BuildSetSelector>,
    pub(in crate::tabs::compare) search: Entity<TextInput>,
    pub(in crate::tabs::compare) show_all: bool,
    catalog: Catalog,
    catalog_game: Option<Game>,
    /// The controls of the number and list options of each side, by side and option id.
    controls: HashMap<(Side, String), OptionControl>,
    /// The sections that the last frame drew.
    frame: Vec<SectionFrame>,
    /// The id of the option whose row the pointer or the focus is in.
    hovered: Option<String>,
    row_focus: HashMap<String, FocusWithin>,
    scroll: ScrollHandle,
    layout: CatalogLayout,
    _subscriptions: Vec<Subscription>,
}

impl CompareConfig {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = model.read(cx).session().clone();
        let selector = cx.new(|cx| BuildSetSelector::config_set(session.clone(), cx));
        let search = cx.new(|cx| {
            TextInput::new(window, cx)
                .placeholder("Search")
                .aria_label("Search config options")
                .max_chars(SEARCH_LIMIT)
        });
        let subscriptions = vec![
            cx.observe(&session, |view, _, cx| view.sync(cx)),
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&selector, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |view, _, event, cx| {
                if *event == TextInputEvent::Change {
                    view.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }),
        ];
        let mut view = Self {
            model,
            selector,
            search,
            show_all: false,
            catalog: Catalog::Unloaded,
            catalog_game: None,
            controls: HashMap::new(),
            frame: Vec::new(),
            hovered: None,
            row_focus: HashMap::new(),
            scroll: ScrollHandle::new(),
            layout: CatalogLayout::new(SECTION_WIDTH, SECTION_GAP),
            _subscriptions: subscriptions,
        };
        view.sync(cx);
        view
    }

    /// The focus of the search field, for Ctrl+F.
    pub(crate) fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }

    /// Loads the options of the game of the active build when the game or its data changes.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let wanted = {
            let session = self.model.read(cx).session().read(cx);
            session
                .build()
                .map(|build| build.game)
                .filter(|game| session.is_data_loaded(*game))
        };
        if wanted != self.catalog_game
            || (wanted.is_some() && matches!(self.catalog, Catalog::Unloaded))
        {
            self.catalog_game = wanted;
            self.controls.clear();
            self.frame.clear();
            let session = self.model.read(cx).session().clone();
            self.catalog = Catalog::load(&session, wanted, cx, |view| {
                (&mut view.catalog, view.catalog_game)
            });
        }
        cx.notify();
    }

    fn toggle_show_all(&mut self, cx: &mut Context<Self>) {
        self.show_all = !self.show_all;
        cx.notify();
    }

    fn set_hovered(&mut self, id: &str, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hovered = Some(id.to_owned());
        } else if self.hovered.as_deref() == Some(id) {
            self.hovered = None;
        }
        cx.notify();
    }

    /// Copies the config set of the compared build to the active build.
    fn copy_config(&self, cx: &mut Context<Self>) {
        let Some(index) = self.model.read(cx).active() else {
            return;
        };
        let session = self.model.read(cx).session().clone();
        session.update(cx, |session, cx| {
            session.run_edit(move |workbench| workbench.copy_compared_config(index), cx);
        });
    }

    /// Takes the input of the control of option `id` of `side`.
    fn input(&mut self, side: Side, id: &str, input: OptionInput, cx: &mut Context<Self>) {
        let value = match input {
            OptionInput::Point(_) => return,
            OptionInput::Commit(value) => value.map(ConfigOptionValue::Number),
            OptionInput::Choose(index) => {
                let Some(choice) =
                    find_row(&self.frame, id).and_then(|row| row.side(side).choices.get(index))
                else {
                    return;
                };
                Some(choice.value.clone())
            }
        };
        self.apply(side, id, value.as_ref(), cx);
    }

    /// Sets option `id` of `side` to `value`, or restores its default for `None`. A value equal
    /// to the shown one changes nothing.
    fn apply(
        &mut self,
        side: Side,
        id: &str,
        value: Option<&ConfigOptionValue>,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = find_row(&self.frame, id).map(|row| row.side(side)) else {
            return;
        };
        if value.is_some_and(|value| value_text(value) == option.shown) {
            return;
        }
        let Some(edit) = config_edit(&option.row(), value) else {
            return;
        };
        match side {
            Side::Primary => {
                let session = self.model.read(cx).session().clone();
                session.update(cx, |session, cx| {
                    session.run_edit(move |workbench| workbench.apply_config_edit(edit), cx);
                });
            }
            Side::Compared => self
                .model
                .update(cx, |model, cx| model.edit(ComparedEdit::from(edit), cx)),
        }
    }
}
