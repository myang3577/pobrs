//! Importing `PoE` 1 atlas links and `PoE` 2 `pobrs-atlas:` share codes into [`DesktopApp`],
//! with validation, unsaved-changes guards, and window-game switching.

use gpui::{Context, Window};
use pob_core::tree_url::{ATLAS_CODE_PREFIX, find_atlas_code};

use super::super::DesktopApp;
use super::super::guard::PendingGuard;
use crate::rail::ToolId;

impl DesktopApp {
    /// Imports a `PoE` 1 atlas link/bare code or a `PoE` 2 `pobrs-atlas:` share code as a new
    /// unsaved Standard atlas tree.
    ///
    /// Invalid input or unknown node IDs open the Atlas home page and show the inline error in
    /// the Import box without disturbing the open atlas tree. Valid input switches to the Atlas
    /// tool, guards unsaved changes, and switches the window game when the imported tree belongs
    /// to the other game.
    pub fn request_import_atlas(
        &mut self,
        input: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prepared = {
            let session = self.atlas.controller.read(cx).session();
            if is_atlas_code_input(&input) {
                session.prepare_import_code(&input)
            } else {
                session.prepare_import_link(&input)
            }
        };
        let target_game = match prepared {
            Ok(tree) => tree.game,
            Err(err) => {
                if self.active_tool != ToolId::Atlas || !self.atlas.is_home_open() {
                    self.open_atlas_home(None, window, cx);
                }
                if let Some(home) = self.atlas_home() {
                    let message = err.to_string();
                    home.update(cx, |home, cx| home.show_import_error(&input, message, cx));
                }
                return;
            }
        };
        self.select_tool(ToolId::Atlas, window, cx);
        let switch_game = target_game != self.session.read(cx).active_game();
        if self.needs_atlas_guard(switch_game, cx) {
            self.pending_guard = Some(PendingGuard::ImportAtlas { input, switch_game });
            cx.notify();
            return;
        }
        self.import_atlas(&input, window, cx);
    }

    /// Replaces the open atlas tree with a new unsaved Standard tree imported from `input` (link
    /// or `pobrs-atlas:` code), switching the window game if needed.
    pub(in crate::app) fn import_atlas(
        &mut self,
        input: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_code = is_atlas_code_input(input);
        let result = self.atlas.controller.update(cx, |controller, cx| {
            if is_code {
                controller.import_code(input, cx)
            } else {
                controller.import_link(input, cx)
            }
        });
        match result {
            Ok(()) => {
                self.switch_window_to_atlas_game(cx);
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
                    home.update(cx, |home, cx| home.show_import_error(input, message, cx));
                }
            }
        }
    }
}

/// Whether `input` should be decoded as a `PoE` 2 `pobrs-atlas:` share code rather than a `PoE` 1
/// official link or bare code.
fn is_atlas_code_input(input: &str) -> bool {
    input.trim().starts_with(ATLAS_CODE_PREFIX) || find_atlas_code(input).is_some()
}
