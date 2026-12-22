//! Session, header, sidebar, and tree event handlers for [`DesktopApp`].

use gpui::{Context, Entity, Window};
use pob_build::ClassChange;

use super::DesktopApp;
use crate::atlas::controller::AtlasController;
use crate::header::{HeaderEvent, HeaderView};
use crate::session::SessionEvent;
use crate::sidebar::SidebarEvent;
use crate::tabs::TabId;
use crate::tabs::tree::TreeTabEvent;
use crate::widgets::document_list::ListBanner;

const DEFAULT_WEAPON_SET_COUNT: u32 = 2;

impl DesktopApp {
    pub(super) fn on_session_event(
        &mut self,
        event: SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionEvent::BuildReplaced => self.set_alloc_mode(0, cx),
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
            // Upstream opens the Tree tab after an import that it calculated.
            SessionEvent::Imported { evaluated: true } => self.select_tab(TabId::Tree, cx),
            SessionEvent::LibraryChanged => {
                self.atlas
                    .controller
                    .update(cx, AtlasController::reload_library);
            }
            SessionEvent::Imported { evaluated: false }
            | SessionEvent::Updated
            | SessionEvent::Saved => {}
        }
        cx.notify();
    }

    pub(super) fn on_header_event(
        &mut self,
        _: &Entity<HeaderView>,
        event: &HeaderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HeaderEvent::SwitchGame(game) => self.request_switch_game(*game, cx),
            HeaderEvent::CycleAllocMode => self.cycle_alloc_mode(cx),
            HeaderEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            HeaderEvent::OpenImport => self.select_tab(TabId::import_tab(), cx),
            HeaderEvent::OpenBuilds => self.open_builds_home(None, window, cx),
            HeaderEvent::Save => self.quick_save(window, cx),
            HeaderEvent::OpenSaveAs => self.open_save_as_dialog(window, cx),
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
            SidebarEvent::SelectTab(tab) => self.select_tab(tab, cx),
            SidebarEvent::ToggleAbout => {
                self.about_open = !self.about_open;
                cx.notify();
            }
            SidebarEvent::OpenMonsterLibrary(library) => {
                self.open_monster_library(library, window, cx);
            }
        }
    }

    pub(super) fn on_tree_event(&mut self, event: &TreeTabEvent, cx: &mut Context<Self>) {
        match event {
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
        let set_count = self
            .session
            .read(cx)
            .build()
            .and_then(|b| b.allocation_counts.as_ref()?.weapon_sets.as_ref())
            .map_or(DEFAULT_WEAPON_SET_COUNT, |ws| {
                u32::try_from(ws.count).unwrap_or(DEFAULT_WEAPON_SET_COUNT)
            });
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
