//! Host for shell-level dialogs (`Save As`, `Manage Loadouts`, `Loadouts` help,
//! `Similar builds on poe.ninja`, and Monster Library).

use gpui::{
    AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, Subscription, Window,
};

use pob_build::MonsterLibrary;
use pob_session::BuildView;

use crate::dialogs::loadouts::{
    ManageLoadoutsEvent, ManageLoadoutsModal, render_loadouts_help_modal,
};
use crate::dialogs::monster_library::{MonsterLibraryEvent, MonsterLibraryModal};
use crate::dialogs::quick_switcher::QuickSwitcher;
use crate::dialogs::save_as::{SaveAsEvent, SaveAsModal, SaveAsTarget};
use crate::dialogs::similar_builds::{SimilarBuildsEvent, SimilarBuildsModal};
use crate::session::SessionController;

/// Callbacks bridging guarded `Save As` completion back into [`crate::DesktopApp`].
pub(crate) struct GuardSaveCallbacks<V> {
    pub(crate) saved: fn(&mut V, &mut Window, &mut Context<V>),
    pub(crate) canceled: fn(&mut V, &mut Context<V>),
}

impl<V> Clone for GuardSaveCallbacks<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for GuardSaveCallbacks<V> {}

enum ActiveShellDialog {
    SaveAs {
        modal: Entity<SaveAsModal>,
        naming_for_guard: bool,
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
    QuickSwitcher {
        modal: Entity<QuickSwitcher>,
        /// The focus before the switcher opened, where its row runs.
        previous_focus: Option<FocusHandle>,
        _sub: Subscription,
    },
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

    /// Whether `Save As` is open to name the build that the unsaved-changes prompt saves.
    #[must_use]
    pub(crate) const fn is_naming_for_guard(&self) -> bool {
        matches!(
            self.active,
            Some(ActiveShellDialog::SaveAs {
                naming_for_guard: true,
                ..
            })
        )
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

    #[must_use]
    pub(crate) fn quick_switcher(&self) -> Option<Entity<QuickSwitcher>> {
        match &self.active {
            Some(ActiveShellDialog::QuickSwitcher { modal, .. }) => Some(modal.clone()),
            _ => None,
        }
    }

    pub(crate) fn close(&mut self) {
        self.active = None;
    }

    /// Shows the quick switcher `modal`; `sub` follows its events.
    pub(crate) fn show_quick_switcher(
        &mut self,
        modal: Entity<QuickSwitcher>,
        previous_focus: Option<FocusHandle>,
        sub: Subscription,
    ) {
        self.active = Some(ActiveShellDialog::QuickSwitcher {
            modal,
            previous_focus,
            _sub: sub,
        });
    }

    /// Closes the quick switcher, and returns the focus before it opened. Another dialog stays.
    pub(crate) fn close_quick_switcher(&mut self) -> Option<FocusHandle> {
        match self.active.take() {
            Some(ActiveShellDialog::QuickSwitcher { previous_focus, .. }) => previous_focus,
            other => {
                self.active = other;
                None
            }
        }
    }

    /// Opens `Save` / `Save As` of `target` in standalone mode.
    pub(crate) fn open_save_as<V: 'static>(
        &mut self,
        target: SaveAsTarget,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| SaveAsModal::new(target, window, cx));
        let sub = cx.subscribe(&modal, move |view, _, _: &SaveAsEvent, cx| {
            access(view).close();
            cx.notify();
        });
        self.active = Some(ActiveShellDialog::SaveAs {
            modal,
            naming_for_guard: false,
            _sub: sub,
        });
        cx.notify();
    }

    /// Opens `Save` in naming mode to save an unnamed document of `target` before completing a
    /// pending guard.
    pub(crate) fn open_save_as_for_guard<V: 'static>(
        &mut self,
        target: SaveAsTarget,
        access: fn(&mut V) -> &mut Self,
        callbacks: GuardSaveCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let modal = cx.new(|cx| SaveAsModal::new(target, window, cx));
        let sub = cx.subscribe_in(
            &modal,
            window,
            move |view, _, event: &SaveAsEvent, window, cx| {
                let was_naming = access(view).is_naming_for_guard();
                access(view).close();
                if was_naming {
                    match event {
                        SaveAsEvent::Saved => (callbacks.saved)(view, window, cx),
                        SaveAsEvent::Cancel => (callbacks.canceled)(view, cx),
                    }
                }
                cx.notify();
            },
        );
        self.active = Some(ActiveShellDialog::SaveAs {
            modal,
            naming_for_guard: true,
            _sub: sub,
        });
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
        session: &Entity<SessionController>,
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
            ActiveShellDialog::QuickSwitcher { modal, .. } => {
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
