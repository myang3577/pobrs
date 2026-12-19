//! Host for shell-level dialogs (`Saved builds`, `Save As`, `Manage Loadouts`, `Loadouts` help,
//! `Similar builds on poe.ninja`).

use std::path::PathBuf;

use gpui::{AnyElement, AppContext, Context, Entity, IntoElement, Subscription, Window};

use pob_build::MonsterLibrary;
use pob_session::BuildView;

use crate::dialogs::builds::{BuildsModal, BuildsModalEvent, BuildsModalOptions, DialogBanner};
use crate::dialogs::loadouts::{
    ManageLoadoutsEvent, ManageLoadoutsModal, render_loadouts_help_modal,
};
use crate::dialogs::monster_library::{MonsterLibraryEvent, MonsterLibraryModal};
use crate::dialogs::save_as::{SaveAsEvent, SaveAsModal};
use crate::dialogs::similar_builds::{SimilarBuildsEvent, SimilarBuildsModal};
use crate::session::SessionController;

/// Callbacks bridging [`DialogHost`] events back into [`crate::DesktopApp`].
pub(crate) struct ShellDialogCallbacks<V> {
    pub(crate) new_build: fn(&mut V, &mut Window, &mut Context<V>),
    pub(crate) guarded_load: fn(&mut V, String, &mut Context<V>),
    pub(crate) guarded_open_xml: fn(&mut V, PathBuf, &mut Context<V>),
    pub(crate) guard_saved: fn(&mut V, &mut Window, &mut Context<V>),
    pub(crate) guard_canceled: fn(&mut V, &mut Context<V>),
}

impl<V> Clone for ShellDialogCallbacks<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for ShellDialogCallbacks<V> {}

enum ActiveShellDialog {
    Builds {
        modal: Entity<BuildsModal>,
        naming_for_guard: bool,
        _sub: Subscription,
    },
    SaveAs {
        modal: Entity<SaveAsModal>,
        _sub: Subscription,
    },
    ManageLoadouts {
        modal: Entity<ManageLoadoutsModal>,
        _sub: Subscription,
    },
    MonsterLibrary {
        modal: Entity<MonsterLibraryModal>,
        _sub: Subscription,
    },
    SimilarBuilds {
        modal: Entity<SimilarBuildsModal>,
        _sub: Subscription,
    },
    LoadoutsHelp,
}

/// Manages the single active shell modal (outside `About`, `ClassChange`, and `UnsavedChanges`).
#[derive(Default)]
pub(crate) struct DialogHost {
    active: Option<ActiveShellDialog>,
}

impl DialogHost {
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.active.is_some()
    }

    #[must_use]
    pub(crate) const fn is_builds_open(&self) -> bool {
        matches!(self.active, Some(ActiveShellDialog::Builds { .. }))
    }

    #[must_use]
    pub(crate) const fn is_save_as_open(&self) -> bool {
        matches!(self.active, Some(ActiveShellDialog::SaveAs { .. }))
    }

    #[must_use]
    pub(crate) const fn is_manage_loadouts_open(&self) -> bool {
        matches!(self.active, Some(ActiveShellDialog::ManageLoadouts { .. }))
    }

    #[must_use]
    pub(crate) const fn is_loadouts_help_open(&self) -> bool {
        matches!(self.active, Some(ActiveShellDialog::LoadoutsHelp))
    }

    #[must_use]
    pub(crate) const fn is_monster_library_open(&self) -> bool {
        matches!(self.active, Some(ActiveShellDialog::MonsterLibrary { .. }))
    }

    #[must_use]
    pub(crate) fn monster_library_modal(&self) -> Option<Entity<MonsterLibraryModal>> {
        match &self.active {
            Some(ActiveShellDialog::MonsterLibrary { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    #[must_use]
    pub(crate) fn similar_builds_modal(&self) -> Option<Entity<SimilarBuildsModal>> {
        match &self.active {
            Some(ActiveShellDialog::SimilarBuilds { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    #[must_use]
    pub(crate) fn builds_modal(&self) -> Option<Entity<BuildsModal>> {
        match &self.active {
            Some(ActiveShellDialog::Builds { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    #[must_use]
    pub(crate) fn save_as_modal(&self) -> Option<Entity<SaveAsModal>> {
        match &self.active {
            Some(ActiveShellDialog::SaveAs { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    #[must_use]
    pub(crate) fn manage_loadouts_modal(&self) -> Option<Entity<ManageLoadoutsModal>> {
        match &self.active {
            Some(ActiveShellDialog::ManageLoadouts { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    pub(crate) fn close(&mut self) {
        self.active = None;
    }

    /// Opens `Saved builds` in standard header mode (with `New` and XML file buttons).
    pub(crate) fn open_builds<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        initial_banner: Option<DialogBanner>,
        access: fn(&mut V) -> &mut Self,
        callbacks: ShellDialogCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let options = BuildsModalOptions {
            allow_new_build: true,
            show_xml_files: true,
            initial_banner,
        };
        self.open_builds_inner(session, options, false, access, callbacks, window, cx);
    }

    /// Opens `Saved builds` in naming mode to save an unnamed build before completing a guard.
    pub(crate) fn open_builds_for_guard<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        callbacks: ShellDialogCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        self.open_builds_inner(
            session,
            BuildsModalOptions::default(),
            true,
            access,
            callbacks,
            window,
            cx,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Modal wiring passes session, options, mode flag, host accessor, callbacks, and window."
    )]
    fn open_builds_inner<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        options: BuildsModalOptions,
        naming_for_guard: bool,
        access: fn(&mut V) -> &mut Self,
        callbacks: ShellDialogCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| BuildsModal::new(session, options, window, cx));
        let sub = cx.subscribe_in(
            &modal,
            window,
            move |view, _, event, window, cx| match event {
                BuildsModalEvent::Close => {
                    let was_naming = matches!(
                        access(view).active,
                        Some(ActiveShellDialog::Builds {
                            naming_for_guard: true,
                            ..
                        })
                    );
                    access(view).close();
                    if was_naming {
                        (callbacks.guard_canceled)(view, cx);
                    }
                    cx.notify();
                }
                BuildsModalEvent::NewBuild => {
                    access(view).close();
                    (callbacks.new_build)(view, window, cx);
                }
                BuildsModalEvent::GuardedLoad(path) => {
                    access(view).close();
                    (callbacks.guarded_load)(view, path.clone(), cx);
                }
                BuildsModalEvent::GuardedOpenXml(path) => {
                    access(view).close();
                    (callbacks.guarded_open_xml)(view, path.clone(), cx);
                }
                BuildsModalEvent::Saved => {
                    let was_naming = matches!(
                        access(view).active,
                        Some(ActiveShellDialog::Builds {
                            naming_for_guard: true,
                            ..
                        })
                    );
                    if was_naming {
                        access(view).close();
                        (callbacks.guard_saved)(view, window, cx);
                    }
                }
            },
        );
        self.active = Some(ActiveShellDialog::Builds {
            modal,
            naming_for_guard,
            _sub: sub,
        });
        cx.notify();
    }

    /// Opens `Save As`.
    pub(crate) fn open_save_as<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| SaveAsModal::new(session, window, cx));
        let sub = cx.subscribe(&modal, move |view, _, _: &SaveAsEvent, cx| {
            access(view).close();
            cx.notify();
        });
        self.active = Some(ActiveShellDialog::SaveAs { modal, _sub: sub });
        cx.notify();
    }

    /// Opens `Manage Loadouts`.
    pub(crate) fn open_manage_loadouts<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| ManageLoadoutsModal::new(session, cx));
        let sub = cx.subscribe(&modal, move |view, _, _: &ManageLoadoutsEvent, cx| {
            access(view).close();
            cx.notify();
        });
        self.active = Some(ActiveShellDialog::ManageLoadouts { modal, _sub: sub });
        cx.notify();
    }

    /// Opens the Specter or Beast Library modal.
    pub(crate) fn open_monster_library<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        library: MonsterLibrary,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| MonsterLibraryModal::new(session, library, window, cx));
        let sub = cx.subscribe(&modal, move |view, _, _: &MonsterLibraryEvent, cx| {
            access(view).close();
            cx.notify();
        });
        self.active = Some(ActiveShellDialog::MonsterLibrary { modal, _sub: sub });
        cx.notify();
    }

    /// Opens `Similar builds on poe.ninja` for `build`.
    pub(crate) fn open_similar_builds<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        build: BuildView,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| SimilarBuildsModal::new(session, build, window, cx));
        let sub = cx.subscribe(&modal, move |view, _, _: &SimilarBuildsEvent, cx| {
            access(view).close();
            cx.notify();
        });
        self.active = Some(ActiveShellDialog::SimilarBuilds { modal, _sub: sub });
        cx.notify();
    }

    /// Opens the `Loadouts` help modal.
    pub(crate) fn open_loadouts_help<V: 'static>(&mut self, cx: &mut Context<V>) {
        self.active = Some(ActiveShellDialog::LoadoutsHelp);
        cx.notify();
    }

    /// Renders the active shell dialog, if any.
    pub(crate) fn render<V: 'static>(
        &self,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        match self.active.as_ref()? {
            ActiveShellDialog::Builds { modal, .. } => Some(modal.clone().into_any_element()),
            ActiveShellDialog::SaveAs { modal, .. } => Some(modal.clone().into_any_element()),
            ActiveShellDialog::ManageLoadouts { modal, .. } => {
                Some(modal.clone().into_any_element())
            }
            ActiveShellDialog::MonsterLibrary { modal, .. } => {
                Some(modal.clone().into_any_element())
            }
            ActiveShellDialog::SimilarBuilds { modal, .. } => {
                Some(modal.clone().into_any_element())
            }
            ActiveShellDialog::LoadoutsHelp => {
                let entity = cx.entity().downgrade();
                Some(
                    render_loadouts_help_modal(
                        move |_, cx| {
                            let _ = entity.update(cx, |view, cx| {
                                access(view).close();
                                cx.notify();
                            });
                        },
                        cx,
                    )
                    .into_any_element(),
                )
            }
        }
    }
}
