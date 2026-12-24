//! The header of a window: the open document with its commands, the search, and Save. The
//! character popover has the class, the level, and the loadouts of the build.

mod bar;
mod character;
mod class_selects;
pub mod experience_multiplier;
pub mod game_metadata;
pub mod loadouts;
pub mod point_summary;
mod portrait;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Subscription, Window, prelude::*,
};
use pob_build::is_bandit;
use pob_session::BuildView;
use rubigo::{NumberField, NumberFieldEvent};

use class_selects::ClassSelects;
pub use class_selects::{PendingClassChange, current_class_name, keeps_nodes};
use loadouts::{LoadoutsAction, LoadoutsDropdown};
pub use portrait::Portrait;

use crate::session::SessionController;

const MIN_LEVEL: f64 = 1.0;
const MAX_LEVEL: f64 = 100.0;

/// Events emitted by [`HeaderView`] to the root shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderEvent {
    /// Undo the last edit of the document.
    Undo,
    /// Redo the last undone edit of the document.
    Redo,
    /// Save the document.
    Save,
    /// Save the document with a new name.
    OpenSaveAs,
    /// Open the library of the document.
    OpenLibrary,
    /// Open the quick switcher.
    OpenQuickSwitcher,
    /// Show the agent connection.
    OpenAgent,
    /// Show the import and the export of the build. The missing game data badge opens it too.
    OpenShare,
    /// Cycle the passive allocation mode of `PoE` 2.
    CycleAllocMode,
    /// The user picked a class that disconnects allocated passive nodes.
    RequestClassChange(PendingClassChange),
    /// The user selected `Manage` in the loadouts.
    OpenManageLoadouts,
    /// The user selected `Help >>` in the loadouts.
    OpenLoadoutsHelp,
    /// Find similar builds on `poe.ninja`.
    OpenSimilarBuilds,
}

/// What the header shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum HeaderSubject {
    /// The open build.
    #[default]
    Build,
    /// The open atlas tree.
    Atlas(AtlasSubject),
    /// A library of saved documents.
    Library,
}

/// The commands that a document can run now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentCommands {
    /// Whether an edit can be undone.
    pub can_undo: bool,
    /// Whether an undone edit can be redone.
    pub can_redo: bool,
    /// Whether Save has something to save.
    pub can_save: bool,
}

/// The open atlas tree in the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasSubject {
    /// The name of the atlas tree.
    pub name: String,
    /// The game and the points of the atlas tree.
    pub detail: String,
    /// Whether the tree has unsaved changes.
    pub is_dirty: bool,
    /// The commands that the tree can run now.
    pub commands: DocumentCommands,
    /// Whether the tree has a saved file, so that Save as makes a copy.
    pub is_named: bool,
}

/// The header bar and its character popover. In a narrow window the document name gets shorter.
pub struct HeaderView {
    session: Entity<SessionController>,
    subject: HeaderSubject,
    level_field: Entity<NumberField>,
    class_selects: ClassSelects,
    loadouts: LoadoutsDropdown,
    character_open: bool,
    character_scroll: ScrollHandle,
    character_focus: FocusHandle,
    /// Where the focus was before the popover opened.
    previous_focus: Option<FocusHandle>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<HeaderEvent> for HeaderView {}

impl HeaderView {
    /// Creates the header view bound to `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_level = session
            .read(cx)
            .build()
            .map_or(1.0, |build| f64::from(build.level));
        let level_field = cx.new(|cx| {
            NumberField::new(Some(initial_level), window, cx)
                .integer()
                .range(MIN_LEVEL, MAX_LEVEL)
                .wheel_step()
                .aria_label("Level", cx)
        });

        let class_selects = ClassSelects::new(
            cx,
            Self::on_class_selected,
            Self::on_ascendancy_selected,
            Self::on_bloodline_selected,
        );
        let loadouts = LoadoutsDropdown::new(
            session.clone(),
            |this: &mut Self| &mut this.loadouts,
            |_, action, cx| match action {
                LoadoutsAction::Manage => cx.emit(HeaderEvent::OpenManageLoadouts),
                LoadoutsAction::Help => cx.emit(HeaderEvent::OpenLoadoutsHelp),
            },
            cx,
        );

        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.sync_controls(cx)),
            cx.subscribe(&level_field, |this, _, event, cx| {
                if let NumberFieldEvent::Commit(Some(value)) = *event {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "Level field is integer-rounded and clamped to 1..=100."
                    )]
                    let level = value.round().clamp(MIN_LEVEL, MAX_LEVEL) as u32;
                    this.commit_level(Some(level), cx);
                }
            }),
        ];

        let mut header = Self {
            session,
            subject: HeaderSubject::Build,
            level_field,
            class_selects,
            loadouts,
            character_open: false,
            character_scroll: ScrollHandle::new(),
            character_focus: cx.focus_handle(),
            previous_focus: None,
            _subscriptions: subscriptions,
        };
        header.sync_controls(cx);
        header
    }

    fn sync_controls(&mut self, cx: &mut Context<Self>) {
        let (build_snapshot, bloodlines) = {
            let session = self.session.read(cx);
            (session.build().cloned(), session.bloodlines().to_vec())
        };
        if let Some(build) = &build_snapshot {
            let level = Some(f64::from(build.level));
            if self.level_field.read(cx).value() != level {
                self.level_field
                    .update(cx, |field, cx| field.set_value(level, cx));
            }
            self.class_selects.sync(build, &bloodlines, cx);
            self.loadouts.sync(build, cx);
        }
        cx.notify();
    }

    /// The loadouts of the character popover.
    #[must_use]
    pub const fn loadouts(&self) -> &LoadoutsDropdown {
        &self.loadouts
    }

    /// Shows `subject`. The shell calls it before it draws the header.
    pub(crate) fn set_subject(&mut self, subject: HeaderSubject) {
        self.character_open &= subject == HeaderSubject::Build;
        self.subject = subject;
    }

    fn commit_level(&self, level: Option<u32>, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let bandit = bandit_of(&build);
        self.session.update(cx, |session, cx| {
            session.set_build_header(level, bandit, cx);
        });
    }

    fn toggle_level_mode(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let next_level = if build.level_auto {
            Some(build.level)
        } else {
            None
        };
        self.commit_level(next_level, cx);
    }
}

fn bandit_of(build: &BuildView) -> Option<String> {
    build.bandit.clone().filter(|bandit| is_bandit(bandit))
}
