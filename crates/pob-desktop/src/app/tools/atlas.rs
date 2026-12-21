//! The Atlas tool of [`DesktopApp`]: its views, the new atlas tree of a new window, the Atlas home
//! page, new and open atlas trees with the unsaved-changes guard, Save and Save As, and the recent
//! atlas trees of the rail menu.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement,
    Subscription, Window, div, prelude::*, px,
};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;
use rubigo::{Select, SelectEntry, SelectEvent};

use super::super::guard::PendingGuard;
use super::super::{DesktopApp, status};
use crate::atlas::AtlasTool;
use crate::atlas::controller::AtlasController;
use crate::atlas::empty_state::render_poe2_empty_state;
use crate::atlas::workspace::{AtlasWorkspace, AtlasWorkspaceEvent};
use crate::dialogs::save_as::SaveAsTarget;
use crate::header::game_metadata::{GAMES, game_label};
use crate::home::atlas::{AtlasHome, AtlasHomeEvent};
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::rail::menu::recent_paths;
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
    let game = session.read(cx).active_game();
    let entries = GAMES
        .into_iter()
        .map(|game| SelectEntry::option(game_label(game)))
        .collect();
    let game_select = cx.new(|cx| {
        Select::new("atlas-game", entries, cx)
            .aria_label("Game")
            .compact()
            .selected(GAMES.iter().position(|&g| g == game))
    });
    let workspace =
        cx.new(|cx| AtlasWorkspace::new(controller.clone(), game_select.clone(), window, cx));
    subscriptions.extend([
        cx.subscribe(&game_select, |this, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(index) = *event
                && let Some(&game) = GAMES.get(index)
            {
                // The select shows the game of the window until a guard allows the switch.
                this.sync_atlas_game(cx);
                this.request_switch_game(game, cx);
            }
        }),
        cx.subscribe_in(
            &workspace,
            window,
            |this, _, event, window, cx| match event {
                AtlasWorkspaceEvent::OpenHome => this.open_atlas_home(None, window, cx),
                AtlasWorkspaceEvent::Save => this.save_atlas_tree(window, cx),
                AtlasWorkspaceEvent::SaveAs => this.open_atlas_save_as(window, cx),
            },
        ),
        cx.observe_in(&controller, window, |this, _, window, cx| {
            this.sync_window_title(window, cx);
            cx.notify();
        }),
        cx.observe(&workspace, |_, _, cx| cx.notify()),
    ]);
    AtlasTool {
        controller,
        workspace,
        game_select,
        home: None,
    }
}

/// Creates the Atlas home page with `banner` and follows its events.
fn new_atlas_home(
    controller: &Entity<AtlasController>,
    game_select: &Entity<Select>,
    banner: Option<ListBanner>,
    window: &mut Window,
    cx: &mut Context<DesktopApp>,
) -> (Entity<AtlasHome>, Subscription) {
    let (controller, game_select) = (controller.clone(), game_select.clone());
    let home = cx.new(|cx| AtlasHome::new(controller, game_select, banner, window, cx));
    let subscription = cx.subscribe_in(&home, window, |this, _, event, window, cx| match event {
        AtlasHomeEvent::Back => this.close_atlas_home(cx),
        AtlasHomeEvent::NewTree => this.request_new_atlas_tree(window, cx),
        AtlasHomeEvent::Open(path) => this.request_open_atlas_tree(path.clone(), window, cx),
        AtlasHomeEvent::Import(link) => this.request_import_atlas_link(link.clone(), window, cx),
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

    /// Shows the game of the window in the game select of the Atlas tool.
    pub(in crate::app) fn sync_atlas_game(&self, cx: &mut App) {
        let game = self.session.read(cx).active_game();
        let index = GAMES.iter().position(|&g| g == game);
        self.atlas
            .game_select
            .update(cx, |select, cx| select.set_selected(index, cx));
    }

    /// Starts a new unsaved Standard atlas tree when the window has none, its game is `PoE` 1, and
    /// the `PoE` 1 game data is loaded, so that the Atlas tool always has an atlas tree, as Builds
    /// always has a build.
    pub(in crate::app) fn start_default_atlas_tree(&self, cx: &mut App) {
        let session = self.session.read(cx);
        if session.active_game() != Game::Poe1
            || !session.is_data_loaded(Game::Poe1)
            || self.atlas.has_document(cx)
            || self.atlas.controller.read(cx).is_busy()
        {
            return;
        }
        self.atlas.controller.update(cx, |controller, cx| {
            controller.new_tree(AtlasVariant::Standard, cx);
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
        self.active_tool = ToolId::Atlas;
        let home = if let Some((home, _)) = &self.atlas.home {
            home.update(cx, |home, cx| {
                home.set_banner(banner, cx);
                home.reload_list(cx);
            });
            home.clone()
        } else {
            let (home, subscription) = new_atlas_home(
                &self.atlas.controller,
                &self.atlas.game_select,
                banner,
                window,
                cx,
            );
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
        if self.atlas.is_dirty(cx) {
            self.pending_guard = Some(PendingGuard::NewAtlasTree);
            cx.notify();
            return;
        }
        self.new_atlas_tree(window, cx);
    }

    /// Starts a new Standard atlas tree and shows it.
    pub(in crate::app) fn new_atlas_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.atlas.controller.update(cx, |controller, cx| {
            controller.new_tree(AtlasVariant::Standard, cx);
        });
        if self.atlas.has_document(cx) {
            self.close_atlas_home(cx);
        } else {
            let message = self.atlas.controller.read(cx).error().map(str::to_owned);
            let banner = message.map(|message| ListBanner {
                is_error: true,
                message,
            });
            self.open_atlas_home(banner, window, cx);
        }
    }

    /// Opens the saved atlas tree at `path`, after the unsaved-changes prompt when the open one
    /// is dirty.
    pub fn request_open_atlas_tree(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.atlas.is_dirty(cx) {
            self.pending_guard = Some(PendingGuard::LoadAtlasTree(path));
            cx.notify();
            return;
        }
        self.load_atlas_tree(path, window, cx);
    }

    /// Opens the saved atlas tree at `path`. A tree that does not open shows the Atlas home page
    /// with the error.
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
                            Ok(()) => this.close_atlas_home(cx),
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

    /// Imports an atlas link or bare code as a new unsaved Standard atlas tree.
    ///
    /// In `PoE` 2, switches to the Atlas tool so the `PoE` 2 empty state shows without touching
    /// [`AtlasSession`]. Invalid input or unknown node IDs open the Atlas home page and show the
    /// inline error in the Import box without disturbing the open atlas tree. Valid input switches
    /// to the Atlas tool and guards unsaved changes on the open atlas tree first.
    pub fn request_import_atlas_link(
        &mut self,
        link: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.read(cx).active_game() == Game::Poe2 {
            self.select_tool(ToolId::Atlas, window, cx);
            return;
        }
        if let Err(err) = self
            .atlas
            .controller
            .read(cx)
            .session()
            .prepare_import_link(&link)
        {
            if self.active_tool != ToolId::Atlas || !self.atlas.is_home_open() {
                self.open_atlas_home(None, window, cx);
            }
            if let Some(home) = self.atlas_home() {
                let message = err.to_string();
                home.update(cx, |home, cx| home.show_import_error(&link, message, cx));
            }
            return;
        }
        self.select_tool(ToolId::Atlas, window, cx);
        if self.atlas.is_dirty(cx) {
            self.pending_guard = Some(PendingGuard::ImportAtlasLink(link));
            cx.notify();
            return;
        }
        self.import_atlas_link(&link, window, cx);
    }

    /// Replaces the open atlas tree with a new unsaved Standard tree imported from `link`.
    pub(in crate::app) fn import_atlas_link(
        &mut self,
        link: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self
            .atlas
            .controller
            .update(cx, |controller, cx| controller.import_link(link, cx));
        match result {
            Ok(()) => {
                self.select_tool(ToolId::Atlas, window, cx);
                self.close_atlas_home(cx);
                let target = self.default_focus_handle(cx);
                self.tab_focus = Some(target.clone());
                window.focus(&target, cx);
                self.sync_window_title(window, cx);
            }
            Err(message) => {
                self.open_atlas_home(None, window, cx);
                if let Some(home) = self.atlas_home() {
                    home.update(cx, |home, cx| home.show_import_error(link, message, cx));
                }
            }
        }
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
        self.atlas
            .controller
            .update(cx, |controller, cx| controller.save(|_, _| {}, cx));
    }

    /// Opens `Save As` (or `Save`) of the atlas tree.
    pub fn open_atlas_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.atlas.has_document(cx) {
            self.dialogs.open_save_as(
                SaveAsTarget::Atlas(self.atlas.controller.clone()),
                |this: &mut Self| &mut this.dialogs,
                window,
                cx,
            );
        }
    }

    /// Saves the atlas tree for the unsaved-changes prompt, then saves the next dirty tool.
    pub(in crate::app) fn save_atlas_for_guard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.atlas.controller.read(cx).saved_name().is_none() {
            self.dialogs.open_save_as_for_guard(
                SaveAsTarget::Atlas(self.atlas.controller.clone()),
                |this: &mut Self| &mut this.dialogs,
                Self::guard_save_callbacks(),
                window,
                cx,
            );
            return;
        }
        let window_handle = window.window_handle();
        let app = cx.entity().downgrade();
        self.atlas.controller.update(cx, |controller, cx| {
            controller.save(
                move |saved, cx| {
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app.update(cx, |this, cx| {
                            if saved {
                                this.save_next_guard_tool(window, cx);
                            } else {
                                this.cancel_pending_guard(cx);
                            }
                        });
                    });
                },
                cx,
            );
        });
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

    /// Renders the Atlas tool: the `PoE` 2 empty state, the Atlas home page, the atlas tree window,
    /// or, before the `PoE` 1 game data loads, the load status that Builds also shows.
    pub(in crate::app) fn render_atlas_tool(&self, cx: &Context<Self>) -> AnyElement {
        if self.session.read(cx).active_game() == Game::Poe2 {
            let app = cx.entity().downgrade();
            return render_poe2_empty_state(
                &self.atlas.game_select,
                move |_, cx| {
                    let _ = app.update(cx, |this, cx| this.request_switch_game(Game::Poe1, cx));
                },
                cx,
            );
        }
        match &self.atlas.home {
            Some((home, _)) => home.clone().into_any_element(),
            None if self.atlas.has_document(cx) => self.atlas.workspace.clone().into_any_element(),
            None => render_atlas_loading(&self.session, &self.atlas.controller, cx),
        }
    }

    /// The dialog of the atlas tree window, while the window shows.
    pub(in crate::app) fn atlas_dialog(&self, cx: &mut App) -> Option<AnyElement> {
        if self.active_tool != ToolId::Atlas || self.atlas.is_home_open() {
            return None;
        }
        self.atlas
            .workspace
            .update(cx, |workspace, cx| workspace.dialog(cx))
    }
}

/// The Atlas tool before it has an atlas tree: the load status of the game data, and the error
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
        .child(status::render_status_area(session, cx))
        .into_any_element()
}
