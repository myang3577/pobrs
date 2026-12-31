//! The header of a window: the open document with its commands, the search, and Save. Its
//! popovers have the character of the build, the agent connection, and the share commands.

mod agent;
mod bar;
mod character;
mod class_selects;
pub mod experience_multiplier;
pub mod game_metadata;
pub mod loadouts;
mod popover;
mod portrait;
pub mod share;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, NavigationDirection, ScrollHandle, Subscription,
    Window, prelude::*,
};
use pob_build::is_bandit;
use pob_session::BuildView;
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEvent};

pub use agent::AgentPanel;
use class_selects::ClassSelects;
pub use class_selects::{PendingClassChange, current_class_name, keeps_nodes};
use loadouts::LoadoutsDropdown;
pub use popover::HeaderPopover;
pub use portrait::Portrait;
pub(crate) use portrait::render_portrait;
use share::SharePanel;

use crate::session::SessionController;

const MIN_LEVEL: f64 = 1.0;
const MAX_LEVEL: f64 = 100.0;

/// Events emitted by [`HeaderView`] to the root shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderEvent {
    /// Show the previous or the next place of the window.
    Go(NavigationDirection),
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
    /// Open the saved build at this path.
    OpenBuild(String),
    /// Open the quick switcher.
    OpenQuickSwitcher,
    /// Show why the game data did not load.
    ShowDataStatus,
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
    /// The name of a page without a document, such as the library of a tool.
    Heading(&'static str),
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
    /// The game and variant of the atlas tree.
    pub detail: String,
    /// Whether the tree has unsaved changes.
    pub is_dirty: bool,
    /// The commands that the tree can run now.
    pub commands: DocumentCommands,
    /// Whether the tree has a saved file, so that Save as makes a copy.
    pub is_named: bool,
}

/// The header bar and its popovers. In a narrow window the document name gets shorter.
pub struct HeaderView {
    session: Entity<SessionController>,
    subject: HeaderSubject,
    level_field: Entity<NumberField>,
    class_selects: ClassSelects,
    loadouts: LoadoutsDropdown,
    /// Whether Back and Forward have a place to show.
    can_go: (bool, bool),
    popover: Option<HeaderPopover>,
    popover_scroll: ScrollHandle,
    popover_focus: FocusHandle,
    /// The saved builds that the character popover offers, from the newest.
    recent_builds: Vec<String>,
    /// Where the focus was before the popover opened.
    previous_focus: Option<FocusHandle>,
    agent: Entity<AgentPanel>,
    share: Entity<SharePanel>,
    _subscriptions: [Subscription; 7],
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

        let class_selects = ClassSelects::new(cx);
        let loadouts = LoadoutsDropdown::new(cx);

        let agent = cx.new(|cx| AgentPanel::new(session.clone(), cx));
        let share = cx.new(|cx| SharePanel::new(session.clone(), window, cx));

        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.sync_controls(cx)),
            cx.observe(&share, |_, _, cx| cx.notify()),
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
            on_select(class_selects.class(), Self::on_class_selected, cx),
            on_select(class_selects.ascendancy(), Self::on_ascendancy_selected, cx),
            on_select(class_selects.bloodline(), Self::on_bloodline_selected, cx),
            on_select(loadouts.select(), Self::on_loadout_selected, cx),
        ];

        let mut header = Self {
            session,
            subject: HeaderSubject::Build,
            level_field,
            class_selects,
            loadouts,
            can_go: (false, false),
            popover: None,
            popover_scroll: ScrollHandle::new(),
            popover_focus: cx.focus_handle(),
            recent_builds: Vec::new(),
            previous_focus: None,
            agent,
            share,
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

    /// The share commands of the build.
    #[must_use]
    pub const fn share(&self) -> &Entity<SharePanel> {
        &self.share
    }

    /// Shows `subject`. The shell calls it before it draws the header. The popovers belong to the
    /// open build, except the agent popover, whose button is on every page.
    pub(crate) fn set_subject(&mut self, subject: HeaderSubject, cx: &mut Context<Self>) {
        if subject != HeaderSubject::Build && self.popover != Some(HeaderPopover::Agent) {
            self.close_popover(cx);
        }
        self.subject = subject;
    }

    /// Sets whether Back and Forward have a place to show. The shell calls it before it draws the
    /// header.
    pub(crate) const fn set_navigation(&mut self, can_go_back: bool, can_go_forward: bool) {
        self.can_go = (can_go_back, can_go_forward);
    }

    fn commit_level(&self, level: Option<u32>, cx: &mut Context<Self>) {
        let Some(bandit) = self.session.read(cx).build().map(bandit_of) else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.set_build_header(level, bandit, cx);
        });
    }

    fn toggle_level_mode(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build() else {
            return;
        };
        let next_level = build.level_auto.then_some(build.level);
        self.commit_level(next_level, cx);
    }
}

/// Calls `handle` with the index of the entry that the user picks in `select`.
fn on_select(
    select: &Entity<Select>,
    handle: fn(&mut HeaderView, usize, &mut Context<HeaderView>),
    cx: &mut Context<HeaderView>,
) -> Subscription {
    cx.subscribe(select, move |this, _, event, cx| {
        if let SelectEvent::Change(index) = *event {
            handle(this, index, cx);
        }
    })
}

fn bandit_of(build: &BuildView) -> Option<String> {
    build.bandit.clone().filter(|bandit| is_bandit(bandit))
}
