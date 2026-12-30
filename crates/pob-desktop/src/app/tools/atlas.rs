//! The Atlas tool of [`DesktopApp`]: its views, the new atlas tree of a new window, the Atlas home
//! page, new and open atlas trees with the unsaved-changes guard, Save and Save As, and the recent
//! atlas trees of the rail menu.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement,
    Subscription, Window, div, prelude::*, px,
};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;

use super::super::guard::PendingGuard;
use super::super::{DesktopApp, status};
use crate::atlas::AtlasTool;
use crate::atlas::controller::AtlasController;
use crate::atlas::workspace::AtlasWorkspace;
use crate::dialogs::save_as::SaveAsTarget;
use crate::home::atlas::{AtlasHome, AtlasHomeEvent};
use crate::home::document_home::DocumentHome;
use crate::rail::menu::recent_paths;
use crate::rail::{ToolId, View};
use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::document_list::ListBanner;

/// Creates the Atlas tool of the window of `session` and adds its subscriptions to
/// `subscriptions`.
pub(in crate::app) fn new_atlas_tool(
    session: &Entity<SessionController>,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<DesktopApp>,
) -> AtlasTool {
    let atlas_session = session.read(cx).build_session().atlas_session();
    let controller = cx.new(|cx| AtlasController::new(atlas_session, cx));
    let workspace = cx.new(|cx| AtlasWorkspace::new(controller.clone(), window, cx));
    subscriptions.extend([
        cx.observe_in(&controller, window, |this, _, window, cx| {
            this.sync_window_title(window, cx);
            cx.notify();
        }),
        cx.observe(&workspace, |_, _, cx| cx.notify()),
    ]);
    AtlasTool {
        controller,
        workspace,
        home: None,
    }
}

/// Creates the Atlas home page with `banner` and follows its events.
fn new_atlas_home(
    controller: &Entity<AtlasController>,
    banner: Option<ListBanner>,
    window: &mut Window,
    cx: &mut Context<DesktopApp>,
) -> (Entity<AtlasHome>, Subscription) {
    let controller = controller.clone();
    let home = cx.new(|cx| AtlasHome::new(controller, banner, window, cx));
    let subscription = cx.subscribe_in(&home, window, |this, _, event, window, cx| match event {
        AtlasHomeEvent::Back => this.close_atlas_home(cx),
        AtlasHomeEvent::NewTree => this.request_new_atlas_tree(window, cx),
        AtlasHomeEvent::Open(path) => this.request_open_atlas_tree(path.clone(), window, cx),
        AtlasHomeEvent::Import(input) => this.request_import_atlas(input.clone(), window, cx),
    });
    (home, subscription)
}

impl DesktopApp {
    /// The atlas tree controller of the window.
    #[must_use]
    pub fn atlas_controller(&self) -> &Entity<AtlasController> {
        &self.atlas.controller
    }

    /// The atlas tree window of the Atlas tool.
    #[must_use]
    pub fn atlas_workspace(&self) -> &Entity<AtlasWorkspace> {
        &self.atlas.workspace
    }

    /// The Atlas home page while it is open.
    #[must_use]
    pub fn atlas_home(&self) -> Option<Entity<AtlasHome>> {
        self.atlas.home.as_ref().map(|(home, _)| home.clone())
    }

    /// Shows the atlas tree of the active game as soon as its game data is loaded: the open one,
    /// or a new unsaved Standard tree.
    pub(in crate::app) fn start_atlas_tree(&self, cx: &mut App) {
        let session = self.session.read(cx);
        let game = session.active_game();
        let controller = self.atlas.controller.read(cx);
        if controller.has_document() || controller.is_busy() || !session.is_data_loaded(game) {
            return;
        }
        self.atlas.controller.update(cx, |controller, cx| {
            controller.switch_game(game, cx);
            if !controller.has_document() {
                controller.new_tree(game, AtlasVariant::Standard, cx);
            }
        });
    }

    /// Lists the saved atlas trees again on the Atlas home page, if it is open, as it shows again.
    pub(in crate::app) fn reload_atlas_home(&self, cx: &mut App) {
        if let Some((home, _)) = &self.atlas.home {
            home.update(cx, DocumentHome::reload_list);
        }
    }

    /// Opens the Atlas home page with `banner`, or shows `banner` on the open page and lists the
    /// saved atlas trees again.
    pub fn open_atlas_home(
        &mut self,
        banner: Option<ListBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_view(View::Tool(ToolId::Atlas), cx);
        let home = if let Some((home, _)) = &self.atlas.home {
            home.update(cx, |home, cx| {
                home.set_banner(banner, cx);
                home.reload_list(cx);
            });
            home.clone()
        } else {
            let (home, subscription) = new_atlas_home(&self.atlas.controller, banner, window, cx);
            self.atlas.home = Some((home.clone(), subscription));
            home
        };
        let focus = home.focus_handle(cx);
        self.tab_focus = Some(focus.clone());
        window.focus(&focus, cx);
        self.sync_window_title(window, cx);
        cx.notify();
    }

    /// Closes the Atlas home page and returns to the open atlas tree. Without one, the home page
    /// stays.
    pub fn close_atlas_home(&mut self, cx: &mut Context<Self>) {
        if self.atlas.has_document(cx) && self.atlas.home.take().is_some() {
            self.tab_focus = Some(self.focus_handle.clone());
            cx.notify();
        }
    }

    /// Starts a new atlas tree, after the unsaved-changes prompt when the open one is dirty.
    pub fn request_new_atlas_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let game = self.session.read(cx).active_game();
        if self.dirty_document(ToolId::Atlas, game, cx).is_some() {
            self.pending_guard = Some(PendingGuard::NewAtlasTree(game));
            cx.notify();
            return;
        }
        self.new_atlas_tree(game, window, cx);
    }

    /// Starts a new Standard atlas tree of `game` and shows it. The window can be on the other game
    /// after the prompt.
    pub(in crate::app) fn new_atlas_tree(
        &mut self,
        game: Game,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.atlas.controller.update(cx, |controller, cx| {
            controller.new_tree(game, AtlasVariant::Standard, cx);
        });
        if self.atlas.has_document(cx) {
            self.show_opened_atlas_tree(window, cx);
        } else {
            let message = self.atlas.controller.read(cx).error().map(str::to_owned);
            let banner = message.map(|message| ListBanner {
                is_error: true,
                message,
            });
            self.open_atlas_home(banner, window, cx);
        }
    }

    /// Opens the saved atlas tree at `path`, after the unsaved-changes prompt when the open tree
    /// of its game is dirty.
    pub fn request_open_atlas_tree(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A tree that does not load fails in the open, which shows the error.
        let game = self
            .atlas
            .controller
            .read(cx)
            .session()
            .library()
            .load_atlas_tree(&path)
            .map_or_else(|_| self.session.read(cx).active_game(), |doc| doc.game);
        if self.dirty_document(ToolId::Atlas, game, cx).is_some() {
            self.pending_guard = Some(PendingGuard::LoadAtlasTree { path, game });
            cx.notify();
            return;
        }
        self.load_atlas_tree(path, window, cx);
    }

    /// Opens the saved atlas tree at `path`. A tree of the other game switches the window game. A
    /// tree that does not open shows the Atlas home page with the error.
    pub(in crate::app) fn load_atlas_tree(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let window_handle = window.window_handle();
        let app = cx.entity().downgrade();
        self.atlas.controller.update(cx, |controller, cx| {
            controller.load(
                path,
                move |result, cx| {
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app.update(cx, |this, cx| match result {
                            Ok(()) => this.show_opened_atlas_tree(window, cx),
                            Err(message) => {
                                let banner = ListBanner {
                                    is_error: true,
                                    message,
                                };
                                this.open_atlas_home(Some(banner), window, cx);
                            }
                        });
                    });
                },
                cx,
            );
        });
    }

    /// Saves the atlas tree under its name. An unnamed tree opens `Save` to name it.
    pub(in crate::app) fn save_atlas_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let controller = self.atlas.controller.read(cx);
        if !controller.has_document() || controller.is_busy() {
            return;
        }
        if controller.saved_name().is_none() {
            self.open_atlas_save_as(window, cx);
            return;
        }
        self.atlas.controller.update(cx, |controller, cx| {
            controller.save(controller.game(), |_, _| {}, cx);
        });
    }

    /// Opens `Save As` (or `Save`) of the atlas tree.
    pub fn open_atlas_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.atlas.has_document(cx) {
            let game = self.atlas.controller.read(cx).game();
            self.dialogs.open_save_as(
                SaveAsTarget::Atlas(self.atlas.controller.clone(), game),
                |this: &mut Self| &mut this.dialogs,
                window,
                cx,
            );
        }
    }

    /// Up to 3 most recently changed saved atlas trees for the Atlas rail menu.
    pub(crate) fn recent_atlas_paths(&self, cx: &App) -> Vec<String> {
        let library = self.atlas.controller.read(cx).session().library();
        library.list_atlas_trees().map_or_default(|list| {
            recent_paths(
                list.trees
                    .iter()
                    .map(|tree| (tree.path.as_str(), tree.modified)),
            )
        })
    }

    /// Opens a recent atlas tree from the Atlas rail menu.
    pub(crate) fn open_recent_atlas_tree(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tool(ToolId::Atlas, window, cx);
        self.request_open_atlas_tree(path, window, cx);
    }

    /// Renders the Atlas tool: the Atlas home page, the atlas tree window, or, before the active
    /// game's data loads, the load status that Builds also shows.
    pub(in crate::app) fn render_atlas_tool(&self, cx: &Context<Self>) -> AnyElement {
        match &self.atlas.home {
            Some((home, _)) => home.clone().into_any_element(),
            None if self.atlas.has_document(cx) => self.atlas.workspace.clone().into_any_element(),
            None => render_atlas_loading(&self.session, &self.atlas.controller, cx),
        }
    }

    /// The dialog of the atlas tree window, while the window shows.
    pub(in crate::app) fn atlas_dialog(&self, cx: &mut App) -> Option<AnyElement> {
        if self.active_tool() != Some(ToolId::Atlas) || self.atlas.is_home_open() {
            return None;
        }
        self.atlas
            .workspace
            .update(cx, |workspace, cx| workspace.dialog(cx))
    }
}

/// The Atlas tool before it has an atlas tree: whether the game data loads, and the error
/// when the new atlas tree did not start.
fn render_atlas_loading(
    session: &Entity<SessionController>,
    controller: &Entity<AtlasController>,
    cx: &App,
) -> AnyElement {
    let error = controller.read(cx).error().map(str::to_owned);
    div()
        .debug_selector(|| "atlas-loading".to_owned())
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .children(error.map(|error| div().p(px(16.)).text_color(colors::danger()).child(error)))
        .child(status::render_loading(session, cx))
        .into_any_element()
}
