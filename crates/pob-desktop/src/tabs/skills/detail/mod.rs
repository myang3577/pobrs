//! The selected socket group of the Skills tab: its settings, and its gems with the damage that
//! each support adds.

mod commands;
pub(super) mod controls;
mod gains;
pub(super) mod gem_icon;
pub(super) mod gem_row;
pub(super) mod gem_select;
pub(super) mod preview_trigger;
pub(super) mod previews;
mod render;

use std::collections::HashSet;
use std::sync::Arc;

#[cfg(test)]
use gpui::App;
use gpui::{Context, Entity, EventEmitter, Subscription, Task, Window, prelude::*};
use pob_build::{GemOption, GroupGemStates};
use pob_core::Game;
use pob_session::views::skill_views::display::{
    has_imbued_elsewhere, shows_gem_table, support_highlight,
};

use controls::GroupHeaderControls;
use gains::GainState;
use gem_row::{GemRowControls, GemRowData, GemRowEvent};
use previews::SharedGemCatalog;

use crate::session::SessionController;

/// Stable identity of a socket group within its active build and skill set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GroupIdentity {
    pub(super) generation: u64,
    pub(super) game: Game,
    pub(super) skill_set: Option<u32>,
    pub(super) group_index: usize,
}

impl GroupIdentity {
    /// Captures the identity of `group_index` in `session`'s active build.
    pub(super) fn from_session(session: &SessionController, group_index: usize) -> Option<Self> {
        let build = session.build()?;
        (group_index < build.skills.len()).then_some(Self {
            generation: session.build_generation(),
            game: session.active_game(),
            skill_set: Some(build.sets.active_skill_set),
            group_index,
        })
    }

    /// Whether `session` still points at the same build, game, skill set, and group slot.
    pub(super) fn is_current_in(self, session: &SessionController) -> bool {
        Self::from_session(session, self.group_index) == Some(self)
    }
}

/// Events emitted by [`SkillGroupDetail`] to [`crate::tabs::skills::SkillsTab`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkillGroupDetailEvent {
    /// User clicked the delete button of the group.
    RequestDelete(usize),
    /// User chose "Add note..." in the menu of a `PoE` 2 gem to edit its `BuildPlanner` note.
    OpenPlannerNote {
        group_index: usize,
        gem_index: usize,
        name: String,
    },
}

/// The panel of the selected socket group.
pub(crate) struct SkillGroupDetail {
    session: Entity<SessionController>,
    selected_index: Option<usize>,
    catalog_game: Option<Game>,
    catalog_loaded: bool,
    catalog: SharedGemCatalog,
    catalog_task: Option<Task<()>>,
    states_key: Option<(usize, u64)>,
    states: Option<GroupGemStates>,
    states_task: Option<Task<()>>,
    gains: GainState,
    hovered_gem: Option<usize>,
    header: Entity<GroupHeaderControls>,
    rows: Vec<(Entity<GemRowControls>, Subscription)>,
    pending_focus_first_gem: bool,
    _subscription: Subscription,
}

impl EventEmitter<SkillGroupDetailEvent> for SkillGroupDetail {}

impl SkillGroupDetail {
    /// Creates the detail card bound to `session`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let catalog: SharedGemCatalog = Arc::new(Vec::new());
        let header =
            cx.new(|cx| GroupHeaderControls::new(session.clone(), catalog.clone(), window, cx));
        let subscription = cx.observe(&session, |this, _, cx| {
            this.sync_catalog(cx);
            this.sync_states(cx);
            cx.notify();
        });
        let mut detail = Self {
            session,
            selected_index: None,
            catalog_game: None,
            catalog_loaded: false,
            catalog,
            catalog_task: None,
            states_key: None,
            states: None,
            states_task: None,
            gains: GainState::default(),
            hovered_gem: None,
            header,
            rows: Vec::new(),
            pending_focus_first_gem: false,
            _subscription: subscription,
        };
        detail.sync_catalog(cx);
        detail
    }

    /// Sets the selected socket group index (`None` hides the card).
    pub(crate) fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.selected_index != index {
            self.flush_pending(cx);
            self.selected_index = index;
            self.hovered_gem = None;
            self.states_key = None;
            self.states = None;
            self.states_task = None;
            self.sync_states(cx);
            cx.notify();
        }
    }

    /// Commits any pending text or numeric edits against their bound socket group identity.
    pub(crate) fn flush_pending(&mut self, cx: &mut Context<Self>) {
        self.header.update(cx, GroupHeaderControls::flush_pending);
        for (row, _) in &self.rows {
            row.update(cx, GemRowControls::flush_pending);
        }
    }

    /// Discards pending text or numeric edits without applying them.
    pub(crate) fn discard_pending(&mut self, cx: &mut Context<Self>) {
        self.header.update(cx, |header, _| header.discard_pending());
        for (row, _) in &self.rows {
            row.update(cx, |row, _| row.discard_pending());
        }
    }

    /// Schedules focusing the first gem combobox (slot 1) on the next render frame.
    pub(crate) fn request_focus_first_gem(&mut self, cx: &mut Context<Self>) {
        self.pending_focus_first_gem = true;
        cx.notify();
    }

    /// Row `gem_index` of the gem table.
    pub(crate) fn gem_row(&self, gem_index: usize) -> Option<&Entity<GemRowControls>> {
        self.rows.get(gem_index).map(|(row, _)| row)
    }

    #[cfg(test)]
    pub(crate) fn running_ranking_cancel_token(
        &self,
        gem_index: usize,
        cx: &App,
    ) -> Option<pob_build::CancelToken> {
        self.rows.get(gem_index).and_then(|(row, _)| {
            row.read(cx)
                .gem_select()
                .read(cx)
                .running_ranking_cancel_token()
        })
    }

    fn sync_catalog(&mut self, cx: &mut Context<Self>) {
        let (game, loaded) = {
            let session = self.session.read(cx);
            let game = session.active_game();
            (game, session.is_data_loaded(game))
        };
        if self.catalog_game == Some(game) && self.catalog_loaded == loaded {
            return;
        }
        self.catalog_game = Some(game);
        self.catalog_loaded = loaded;
        if !loaded {
            self.catalog = Arc::new(Vec::new());
            self.catalog_task = None;
            return;
        }
        let query = self
            .session
            .read(cx)
            .query(move |session| session.list_gems(game), cx);
        self.catalog_task = Some(cx.spawn(async move |this, cx| {
            let result: Result<Vec<GemOption>, _> = query.await;
            let _ = this.update(cx, |detail, cx| {
                if detail.catalog_game == Some(game)
                    && let Ok(gems) = result
                {
                    detail.catalog = Arc::new(gems);
                    cx.notify();
                }
            });
        }));
    }

    fn sync_states(&mut self, cx: &mut Context<Self>) {
        let Some(group_index) = self.selected_index else {
            return;
        };
        let (has_group, revision) = {
            let session = self.session.read(cx);
            (
                session
                    .build()
                    .is_some_and(|b| group_index < b.skills.len()),
                session.build_revision(),
            )
        };
        if !has_group {
            self.states = None;
            self.states_key = None;
            self.states_task = None;
            return;
        }
        if self.states_key == Some((group_index, revision)) {
            return;
        }
        self.states_key = Some((group_index, revision));
        let query = self.session.read(cx).query(
            move |session| session.skill_group_gem_states(group_index),
            cx,
        );
        self.states_task = Some(cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |detail, cx| {
                if detail.states_key == Some((group_index, revision)) {
                    detail.states = result.ok();
                    cx.notify();
                }
            });
        }));
    }

    fn ensure_row_count(
        &mut self,
        group_index: usize,
        needed_rows: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while self.rows.len() < needed_rows {
            let gem_index = self.rows.len();
            let row = cx.new(|cx| {
                GemRowControls::new(
                    self.session.clone(),
                    group_index,
                    gem_index,
                    self.catalog.clone(),
                    window,
                    cx,
                )
            });
            let sub = cx.subscribe(&row, Self::on_row_event);
            self.rows.push((row, sub));
        }
        self.rows.truncate(needed_rows);
    }

    fn on_row_event(
        &mut self,
        _: Entity<GemRowControls>,
        event: &GemRowEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            GemRowEvent::HoverRow { gem_index, active } => {
                let next = if *active {
                    Some(*gem_index)
                } else if self.hovered_gem == Some(*gem_index) {
                    None
                } else {
                    self.hovered_gem
                };
                if self.hovered_gem != next {
                    self.hovered_gem = next;
                    cx.notify();
                }
            }
            GemRowEvent::OpenPlannerNote { gem_index, name } => {
                if let Some(gi) = self.selected_index {
                    cx.emit(SkillGroupDetailEvent::OpenPlannerNote {
                        group_index: gi,
                        gem_index: *gem_index,
                        name: name.clone(),
                    });
                }
            }
        }
    }

    fn sync_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group_index) = self.selected_index else {
            return;
        };
        let (game, build) = {
            let session = self.session.read(cx);
            (session.active_game(), session.build().cloned())
        };
        let Some(build) = build else {
            return;
        };
        let Some(group) = build.skills.get(group_index) else {
            return;
        };

        let imbued_elsewhere = has_imbued_elsewhere(&build.skills, group_index);
        self.header.update(cx, |header, cx| {
            header.sync(
                group_index,
                group,
                imbued_elsewhere,
                self.states.clone(),
                self.catalog.clone(),
                cx,
            );
        });

        let needed_rows = if shows_gem_table(game, group) {
            group.gems.len() + 1
        } else {
            0
        };
        self.ensure_row_count(group_index, needed_rows, window, cx);
        if needed_rows > 0 {
            self.sync_gains(group, cx);
        }

        let highlights: HashSet<usize> =
            support_highlight(&group.gems, self.states.as_ref(), self.hovered_gem);
        for (gem_index, (row, _)) in self.rows.iter().enumerate() {
            let gem = group.gems.get(gem_index).cloned();
            let data = GemRowData {
                matches_socket: group
                    .socket_matches
                    .get(gem_index)
                    .copied()
                    .unwrap_or(false),
                highlighted: highlights.contains(&gem_index),
                gain: self
                    .gains
                    .cell(gem_index, gem.as_ref(), self.states.as_ref()),
                gem,
            };
            let catalog = self.catalog.clone();
            row.update(cx, |row, cx| {
                row.sync(group_index, gem_index, data, catalog, cx);
            });
        }

        if self.pending_focus_first_gem {
            self.pending_focus_first_gem = false;
            if let Some((first_row, _)) = self.rows.first() {
                let select = first_row.read(cx).gem_select().clone();
                window.defer(cx, move |window, cx| {
                    select.update(cx, |sel, cx| sel.focus_input(window, cx));
                });
            }
        }
    }
}
