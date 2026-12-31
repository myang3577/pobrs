//! Back and Forward: the pages and the database entries that a window showed, as in a browser. The
//! history follows what the window shows, so each way to a page counts. Another build or another
//! game starts a new history.

use gpui::{Context, NavigationDirection, Window};
use pob_core::Game;

use super::DesktopApp;
use crate::actions::{GoBack, GoForward};
use crate::home::database;
use crate::rail::{Page, ToolId};
use crate::widgets::input::key_repeat;

/// The most places that Back returns to.
const LIMIT: usize = 100;

/// A place in the window that Back and Forward show again.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// A page. The Atlas page shows the open atlas tree.
    Page(Page),
    /// The home page of the Atlas tool.
    AtlasHome,
    Database(database::Place),
}

impl Place {
    /// Whether `other` is a later state of this place, such as the next letter of a search.
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Database(this), Self::Database(other)) => this.is_same(other),
            _ => self == other,
        }
    }
}

/// The places that a window showed since its build opened.
#[derive(Debug, Default)]
pub(in crate::app) struct History {
    /// The game and the count of the opened builds.
    build: Option<(Game, u64)>,
    current: Option<Place>,
    back: Vec<Place>,
    forward: Vec<Place>,
}

impl History {
    /// Follows the window to `place` with the open build `build`.
    fn record(&mut self, build: (Game, u64), place: Place) {
        if self.build != Some(build) {
            *self = Self {
                build: Some(build),
                ..Self::default()
            };
        }
        let left = self
            .current
            .take()
            .filter(|current| !current.is_same(&place));
        if let Some(left) = left {
            self.forward.clear();
            if self.back.len() == LIMIT {
                self.back.remove(0);
            }
            self.back.push(left);
        }
        self.current = Some(place);
    }

    /// Moves one place in `direction`, and returns the place to show.
    fn step(&mut self, direction: NavigationDirection) -> Option<Place> {
        let (from, to) = match direction {
            NavigationDirection::Back => (&mut self.back, &mut self.forward),
            NavigationDirection::Forward => (&mut self.forward, &mut self.back),
        };
        let place = from.pop()?;
        to.extend(self.current.replace(place.clone()));
        Some(place)
    }

    /// Whether Back and Forward have a place to show.
    pub(in crate::app) const fn can_go(&self) -> (bool, bool) {
        (!self.back.is_empty(), !self.forward.is_empty())
    }
}

impl DesktopApp {
    /// The place that shows. `None` before the first page opens.
    fn place(&self, cx: &Context<Self>) -> Option<Place> {
        match self.active_page()? {
            Page::Atlas if self.atlas.is_home_open() => Some(Place::AtlasHome),
            Page::Database => {
                let page = self.database_page.as_ref()?;
                Some(Place::Database(page.read(cx).place()))
            }
            page => Some(Place::Page(page)),
        }
    }

    /// Adds the place that shows to the history, unless it is there.
    pub(in crate::app) fn record_place(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.place(cx) else {
            return;
        };
        let build = (self.page_game, self.session.read(cx).build_generation());
        let could_go = self.history.can_go();
        self.history.record(build, place);
        if self.history.can_go() != could_go {
            cx.notify();
        }
    }

    pub(in crate::app) fn handle_go_back(
        &mut self,
        _: &GoBack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !key_repeat::is_repeat(cx) {
            self.go(NavigationDirection::Back, window, cx);
        }
    }

    pub(in crate::app) fn handle_go_forward(
        &mut self,
        _: &GoForward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !key_repeat::is_repeat(cx) {
            self.go(NavigationDirection::Forward, window, cx);
        }
    }

    /// Shows the previous or the next place of the history.
    pub(in crate::app) fn go(
        &mut self,
        direction: NavigationDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        let Some(place) = self.history.step(direction) else {
            return;
        };
        match place {
            Place::Page(Page::Atlas) => {
                self.close_atlas_home(cx);
                self.select_tool(ToolId::Atlas, window, cx);
            }
            Place::Page(page) => self.open_page(page, window, cx),
            Place::AtlasHome => self.open_atlas_home(None, window, cx),
            Place::Database(place) => {
                self.show_database_page(window, cx);
                if let Some(page) = &self.database_page {
                    page.update(cx, |page, cx| page.return_to(place, window, cx));
                }
            }
        }
        self.close_popovers(cx);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
