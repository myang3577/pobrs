//! The Preview tab: a read-only summary of the active build with its share code, gear, gems,
//! passive tree, and notes.

mod gear;
mod gems;
mod notes;
mod passive_tree;
mod render;
#[cfg(test)]
mod tests;

use gpui::{AppContext, ClipboardItem, Context, Entity, ScrollHandle, Subscription, Window};
use pob_core::Game;
use rubigo::{TextArea, Theme};

use self::gear::GearHover;
use crate::session::{ExportFeedback, SessionController};
use crate::tabs::config::catalog::Catalog;
use crate::tabs::tree::TreeTab;

/// The share code of a build revision. `None` when its export failed.
struct ShareCode {
    revision: u64,
    code: Option<String>,
}

/// The Preview tab.
pub struct PreviewTab {
    session: Entity<SessionController>,
    code_area: Entity<TextArea>,
    /// The last export.
    export: Option<ShareCode>,
    /// The build revision of a queued export.
    exporting: Option<u64>,
    /// Whether Copy took the code that shows.
    copied: bool,
    /// Whether the tab shows. Only a shown tab exports the build.
    shown: bool,
    /// The config options of the game of the build, whose lists label the bandit and pantheon.
    catalog: Catalog,
    catalog_game: Option<Game>,
    /// The Gear row whose item card shows.
    gear_hover: Option<GearHover>,
    /// The read-only tree of the Passive Tree section, made when the section first shows, and
    /// the subscription that draws the tab again when the tree changes.
    tree: Option<(Entity<TreeTab>, Subscription)>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl PreviewTab {
    /// Creates the tab for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code_size = Theme::get(cx).text.small;
        let code_area = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Share code")
                .read_only()
                .rows(4)
                .line_height(1.25)
                .text_size(code_size)
        });
        let subscriptions = vec![cx.observe(&session, |tab, _, cx| tab.sync(cx))];
        let mut tab = Self {
            session,
            code_area,
            export: None,
            exporting: None,
            copied: false,
            shown: false,
            catalog: Catalog::default(),
            catalog_game: None,
            gear_hover: None,
            tree: None,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// The read-only share code box.
    #[must_use]
    pub const fn code_area(&self) -> &Entity<TextArea> {
        &self.code_area
    }

    /// Sets whether the tab shows. A shown tab exports the build when its share code is stale.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown != shown {
            self.shown = shown;
            // A hidden row or tree gets no hover end.
            self.gear_hover = None;
            if let Some((tree, _)) = &self.tree {
                tree.update(cx, |tree, cx| tree.set_hover(None, cx));
            }
            self.sync(cx);
        }
    }

    /// The share code of the current build revision. `None` while it exports, after a failed
    /// export, and while edits wait in the queue.
    #[must_use]
    pub fn share_code(&self, cx: &gpui::App) -> Option<&str> {
        let session = self.session.read(cx);
        if session.has_pending_edits() {
            return None;
        }
        self.export
            .as_ref()
            .filter(|export| export.revision == session.build_revision())
            .and_then(|export| export.code.as_deref())
    }

    /// Whether the share code of the build waits for an export.
    fn is_exporting(&self, cx: &gpui::App) -> bool {
        let session = self.session.read(cx);
        session.build().is_some()
            && (session.has_pending_edits()
                || self
                    .export
                    .as_ref()
                    .is_none_or(|export| export.revision != session.build_revision()))
    }

    /// Copies the share code.
    pub fn copy_code(&mut self, cx: &mut Context<Self>) {
        if let Some(code) = self.share_code(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(code.to_owned()));
            self.copied = true;
            cx.notify();
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        self.sync_catalog(cx);
        self.request_export(cx);
        self.sync_code(cx);
        cx.notify();
    }

    fn sync_catalog(&mut self, cx: &mut Context<Self>) {
        let wanted = {
            let session = self.session.read(cx);
            session
                .build()
                .map(|build| build.game)
                .filter(|game| *game == Game::Poe1 && session.is_data_loaded(*game))
        };
        if wanted != self.catalog_game
            || (wanted.is_some() && matches!(self.catalog, Catalog::Unloaded))
        {
            self.catalog_game = wanted;
            let session = self.session.clone();
            self.catalog = Catalog::load(&session, wanted, cx, |tab| {
                (&mut tab.catalog, tab.catalog_game)
            });
        }
    }

    /// Exports the build of the shown tab when its share code is stale. The export waits for the
    /// edits in the queue and keeps the banners of the session.
    fn request_export(&mut self, cx: &mut Context<Self>) {
        let revision = {
            let session = self.session.read(cx);
            if !self.shown || session.build().is_none() || session.has_pending_edits() {
                return;
            }
            session.build_revision()
        };
        let current = self
            .export
            .as_ref()
            .is_some_and(|export| export.revision == revision);
        if current || self.exporting == Some(revision) {
            return;
        }
        self.exporting = Some(revision);
        let tab = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.export_for_sharing(
                ExportFeedback::Quiet,
                move |revision, exported, cx| {
                    let _ = tab.update(cx, |tab, cx| {
                        tab.exporting = None;
                        tab.copied = false;
                        tab.export = Some(ShareCode {
                            revision,
                            code: exported.map(|exported| exported.share_code),
                        });
                        tab.sync(cx);
                    });
                },
                cx,
            );
        });
    }

    fn sync_code(&self, cx: &mut Context<Self>) {
        let code = self.share_code(cx).unwrap_or_default().to_owned();
        let placeholder = if self.is_exporting(cx) {
            "Generating share code..."
        } else {
            ""
        };
        self.code_area.update(cx, |area, cx| {
            if area.text().as_ref() != code {
                area.set_text(code, cx);
            }
            area.set_placeholder(placeholder, cx);
        });
    }
}
