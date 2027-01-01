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
    /// the Import box without disturbing the open atlas trees. Valid input replaces the open tree
    /// of its game, after the unsaved-changes prompt when that tree is dirty, and shows the Atlas
    /// tool of that game.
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
        let game = match prepared {
            Ok(tree) => tree.game,
            Err(err) => {
                if self.active_tool() != Some(ToolId::Atlas) || !self.atlas.is_home_open() {
                    self.open_atlas_home(None, window, cx);
                }
                if let Some(home) = self.atlas_home() {
                    let message = err.to_string();
                    home.update(cx, |home, cx| home.show_import_error(&input, message, cx));
                }
                return;
            }
        };
        if game == self.session.read(cx).active_game() {
            self.select_tool(ToolId::Atlas, window, cx);
        }
        if self
            .documents()
            .dirty_document(ToolId::Atlas, game, cx)
            .is_some()
        {
            self.pending_guard = Some(PendingGuard::ImportAtlas { input, game });
            cx.notify();
            return;
        }
        self.import_atlas(&input, window, cx);
    }

    /// Opens a new unsaved Standard tree imported from `input` (link or `pobrs-atlas:` code) as
    /// the atlas tree of its game, and shows it.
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
            Ok(()) => self.show_opened_atlas_tree(window, cx),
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
