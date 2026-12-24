//! Session, header, sidebar, and tree event handlers for [`DesktopApp`].

use gpui::{Context, Entity, Window};
use pob_build::ClassChange;

use super::DesktopApp;
use crate::atlas::controller::AtlasController;
use crate::header::{HeaderEvent, HeaderView};
use crate::session::{OpenedBuild, SessionEvent};
use crate::sidebar::SidebarEvent;
use crate::tabs::TabId;
use crate::tabs::overview::OverviewEvent;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::document_list::ListBanner;

impl DesktopApp {
    pub(super) fn on_session_event(
        &mut self,
        event: SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The event is about the build of the active game, so the window shows its page first.
        self.follow_game(cx);
        match event {
            SessionEvent::BuildReplaced => {
                // The question is about the class of the previous build.
                self.pending_class_change = None;
                self.set_alloc_mode(0, cx);
            }
            // Upstream returns to the build list when a build fails to load.
            SessionEvent::LoadFailed => {
                if let Some(message) = self
                    .session
                    .update(cx, |session, _| session.take_failed_load())
                {
                    let banner = ListBanner {
                        is_error: true,
                        message,
                    };
                    self.open_builds_home(Some(banner), window, cx);
                }
            }
            SessionEvent::Opened(opened) => self.show_opened_build(opened, window, cx),
            SessionEvent::LibraryChanged => {
                self.atlas
                    .controller
                    .update(cx, AtlasController::reload_library);
            }
            SessionEvent::Updated | SessionEvent::Saved => {}
        }
        cx.notify();
    }

    /// Shows the page that an opened build starts on. An empty build starts on the tree, as an
    /// overview of it has nothing to show. An import without game data shows the Builds page, where
    /// the user sees why the data did not load.
    fn show_opened_build(
        &mut self,
        opened: OpenedBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match opened {
            // The Builds page stays open when Close Build starts the empty build.
            OpenedBuild::New => self.set_build_tab(TabId::Tree, cx),
            OpenedBuild::Saved | OpenedBuild::Imported { evaluated: true } => {
                self.select_tab(TabId::Overview, cx);
            }
            OpenedBuild::Imported { evaluated: false } => {
                if !self.is_builds_home_open() {
                    self.open_builds_home(None, window, cx);
                }
            }
        }
    }

    pub(super) fn on_overview_event(
        &mut self,
        event: &OverviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            OverviewEvent::Open(target) => self.open_target(target.clone(), window, cx),
            OverviewEvent::ConvertTree => {
                self.select_tab(TabId::Tree, cx);
                self.tree.update(cx, TreeTab::convert_to_target);
            }
        }
    }

    pub(super) fn on_header_event(
        &mut self,
        _: &Entity<HeaderView>,
        event: &HeaderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HeaderEvent::Undo => self.undo_document(cx),
            HeaderEvent::Redo => self.redo_document(cx),
            HeaderEvent::Save => self.save_document(window, cx),
            HeaderEvent::OpenSaveAs => self.save_document_as(window, cx),
            HeaderEvent::OpenLibrary => self.open_active_tool_home(window, cx),
            HeaderEvent::OpenQuickSwitcher => self.toggle_quick_switcher(window, cx),
            HeaderEvent::ShowDataStatus => self.open_builds_home(None, window, cx),
            HeaderEvent::CycleAllocMode => self.cycle_alloc_mode(cx),
            HeaderEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            HeaderEvent::OpenManageLoadouts => self.open_manage_loadouts(cx),
            HeaderEvent::OpenLoadoutsHelp => self.open_loadouts_help(cx),
            HeaderEvent::OpenSimilarBuilds => self.open_similar_builds(window, cx),
        }
    }

    pub(super) fn on_sidebar_event(
        &mut self,
        event: SidebarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SidebarEvent::OpenMonsterLibrary(library) => {
                self.open_monster_library(library, window, cx);
            }
            SidebarEvent::ShowInCalcs(key) => self.show_stat_in_calcs(&key, cx),
        }
    }

    /// Opens the Calcs page at the cell that explains the stat with the breakdown key `key`.
    fn show_stat_in_calcs(&mut self, key: &str, cx: &mut Context<Self>) {
        self.select_tab(TabId::Calcs, cx);
        let found = self
            .calcs
            .update(cx, |calcs, cx| calcs.show_breakdown(key, cx));
        if !found {
            self.session.update(cx, |session, cx| {
                session.set_notice("The Calcs page has no cell for this stat.", cx);
            });
        }
    }

    pub(super) fn on_tree_event(&mut self, event: &TreeTabEvent, cx: &mut Context<Self>) {
        match event {
            TreeTabEvent::OpenPanel => self.set_tree_panel(true, cx),
            TreeTabEvent::AllocModeChanged(mode) => self.set_alloc_mode(*mode, cx),
            TreeTabEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            TreeTabEvent::EditItem(id) => {
                self.select_tab(TabId::Items, cx);
                self.items
                    .update(cx, |items, cx| items.open_build_item(*id, cx));
            }
        }
    }

    fn cycle_alloc_mode(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build() else {
            return;
        };
        let set_count = build.sets.weapon_set_count;
        let limit = set_count.max(self.alloc_mode) + 1;
        self.set_alloc_mode((self.alloc_mode + 1) % limit, cx);
    }

    fn set_alloc_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
        self.alloc_mode = mode;
        self.tree
            .update(cx, |tree, cx| tree.set_alloc_mode(mode, cx));
        cx.notify();
    }

    pub(super) fn confirm_class_change(&mut self, connect: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_class_change.take() else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.change_class(
                ClassChange {
                    class: pending.class,
                    connect,
                    node_id: pending.node_id,
                },
                cx,
            );
        });
        cx.notify();
    }
}
