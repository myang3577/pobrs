//! Shell dialogs of [`DesktopApp`]: `Saved builds`, `Save As`, `Manage Loadouts`, the `Loadouts`
//! help, and `Similar builds on poe.ninja`.

use gpui::{Context, Entity, Window};
use pob_build::MonsterLibrary;

use super::DesktopApp;
use super::guard::PendingGuard;
use crate::dialogs::builds::{BuildsModal, DialogBanner};
use crate::dialogs::host::ShellDialogCallbacks;
use crate::dialogs::loadouts::ManageLoadoutsModal;
use crate::dialogs::monster_library::MonsterLibraryModal;
use crate::dialogs::save_as::SaveAsModal;
use crate::dialogs::similar_builds::SimilarBuildsModal;

impl DesktopApp {
    /// Whether the `Saved builds` modal is currently open.
    #[must_use]
    pub const fn is_builds_open(&self) -> bool {
        self.dialogs.is_builds_open()
    }

    /// Whether the `Save As` modal is currently open.
    #[must_use]
    pub const fn is_save_as_open(&self) -> bool {
        self.dialogs.is_save_as_open()
    }

    /// Whether the `Manage Loadouts` modal is currently open.
    #[must_use]
    pub const fn is_manage_loadouts_open(&self) -> bool {
        self.dialogs.is_manage_loadouts_open()
    }

    /// Whether the `Loadouts` help modal is currently open.
    #[must_use]
    pub const fn is_loadouts_help_open(&self) -> bool {
        self.dialogs.is_loadouts_help_open()
    }

    /// Whether the Specter or Beast Library modal is currently open.
    #[must_use]
    pub const fn is_monster_library_open(&self) -> bool {
        self.dialogs.is_monster_library_open()
    }

    /// Active `Similar builds on poe.ninja` modal entity when open.
    #[must_use]
    pub fn similar_builds_modal(&self) -> Option<Entity<SimilarBuildsModal>> {
        self.dialogs.similar_builds_modal()
    }

    /// Active `Saved builds` modal entity when open.
    #[must_use]
    pub fn builds_modal(&self) -> Option<Entity<BuildsModal>> {
        self.dialogs.builds_modal()
    }

    /// Active `Save As` modal entity when open.
    #[must_use]
    pub fn save_as_modal(&self) -> Option<Entity<SaveAsModal>> {
        self.dialogs.save_as_modal()
    }

    /// Active `Manage Loadouts` modal entity when open.
    #[must_use]
    pub fn manage_loadouts_modal(&self) -> Option<Entity<ManageLoadoutsModal>> {
        self.dialogs.manage_loadouts_modal()
    }

    /// Active Monster Library modal entity when open.
    #[must_use]
    pub fn monster_library_modal(&self) -> Option<Entity<MonsterLibraryModal>> {
        self.dialogs.monster_library_modal()
    }

    /// Opens the `Saved builds` dialog.
    pub fn open_builds_dialog(
        &mut self,
        initial_banner: Option<DialogBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dialogs.open_builds(
            self.session.clone(),
            initial_banner,
            |this: &mut Self| &mut this.dialogs,
            Self::dialog_callbacks(),
            window,
            cx,
        );
    }

    /// Opens the `Save As` dialog.
    pub fn open_save_as_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialogs.open_save_as(
            self.session.clone(),
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens `Manage Loadouts`.
    pub fn open_manage_loadouts(&mut self, cx: &mut Context<Self>) {
        self.dialogs.open_manage_loadouts(
            self.session.clone(),
            |this: &mut Self| &mut this.dialogs,
            cx,
        );
    }

    /// Opens the Specter or Beast Library modal.
    pub fn open_monster_library(
        &mut self,
        library: MonsterLibrary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dialogs.open_monster_library(
            self.session.clone(),
            library,
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens `Similar builds on poe.ninja` for the active build. Without a build it does nothing.
    pub fn open_similar_builds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        self.dialogs.open_similar_builds(
            self.session.clone(),
            build,
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens the `Loadouts` help dialog.
    pub fn open_loadouts_help(&mut self, cx: &mut Context<Self>) {
        self.dialogs.open_loadouts_help(cx);
    }

    /// Closes any open Builds, Save As, or Loadouts shell dialog.
    pub fn close_shell_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialogs.close();
        cx.notify();
    }

    pub(super) fn dialog_callbacks() -> ShellDialogCallbacks<Self> {
        ShellDialogCallbacks {
            new_build: |this, _, cx| this.request_new_build(cx),
            guarded_load: |this, path, cx| {
                this.pending_guard = Some(PendingGuard::LoadSaved(path));
                cx.notify();
            },
            guarded_open_xml: |this, path, cx| {
                this.pending_guard = Some(PendingGuard::ImportFile(path));
                cx.notify();
            },
            guard_saved: |this, window, cx| {
                if let Some(pending) = this.pending_guard.take() {
                    this.complete_guard(pending, window, cx);
                }
            },
            guard_canceled: Self::cancel_pending_guard,
        }
    }
}
