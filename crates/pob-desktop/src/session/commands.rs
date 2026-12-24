//! Shell build edit commands and passive-tree bloodline lookup for [`SessionController`].

use gpui::{App, Context};
use pob_build::{BuildError, ClassChange, SkillChoicesUpdate, SkillGroupUpdate};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_session::BuildSession;
use pob_session::edit::tree_choices::TreeChoice;

use super::queue::{OpOutput, OpResult, PendingOp};
use super::{ActionOutcome, BloodlineEntry, OpenedBuild, SessionController, SessionEvent};

impl SessionController {
    /// Re-evaluates the active build and refreshes cached status on the background executor.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.run_action(|_| Ok(ActionOutcome::default()), cx);
    }

    /// Reads the status of the active build again after a change of the user folder, and tells
    /// the views of the user folder to read it again.
    pub fn reload_library(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
        cx.emit(SessionEvent::LibraryChanged);
    }

    /// Undoes the last build edit when history is available; an empty stack is a no-op.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.enqueue_history_step(BuildSession::can_undo, BuildSession::undo_build, cx);
    }

    /// Reapplies the last undone build edit when history is available; an empty stack is a no-op.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.enqueue_history_step(BuildSession::can_redo, BuildSession::redo_build, cx);
    }

    fn enqueue_history_step(
        &mut self,
        available: fn(&BuildSession) -> bool,
        apply: fn(&BuildSession) -> Result<pob_session::BuildView, pob_session::SessionError>,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = self.session_generation;
        self.enqueue(
            PendingOp {
                work: Box::new(move |session| {
                    if !available(session) {
                        return Ok(OpOutput::Unchanged);
                    }
                    let build = apply(session)?;
                    OpOutput::edited(session, build, None, false)
                }),
                on_complete: None,
                clear_error: false,
                error_banner: true,
                expected_generation: Some(expected_generation),
                build_edit: true,
            },
            cx,
        );
    }

    /// Starts a new clean build for `game`, replacing the active build.
    pub fn new_build(&mut self, game: Game, cx: &mut Context<Self>) {
        self.run_action(
            move |session| {
                let build = session.new_build(game)?;
                Ok(ActionOutcome {
                    build: Some(build),
                    replaces_build: true,
                    opened: Some(OpenedBuild::New),
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Switches the active game and shows its open build again. The first switch to a game starts
    /// a clean build.
    pub fn switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        self.run_action(
            move |session| {
                let status = session.switch_game(game)?;
                Ok(ActionOutcome {
                    status: Some(status),
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Whether a save of the active build waits or runs.
    #[must_use]
    pub const fn is_saving(&self) -> bool {
        self.pending_saves > 0
    }

    /// The saves of the active build that wait or run.
    #[cfg(test)]
    pub(crate) const fn pending_saves(&self) -> usize {
        self.pending_saves
    }

    /// Saves the open build of the game that is not active as `path`, or at its own path with
    /// `None`, and calls `on_done` after. Only a save with a new path leaves the error to
    /// `on_done`.
    pub fn save_kept_build(
        &mut self,
        path: Option<String>,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.session_generation;
        self.run_serialized(
            path.is_none(),
            Some(generation),
            move |session| {
                if !session.save_kept_build(path.as_deref())? {
                    let message = "the build has no saved path".to_owned();
                    return Err(BuildError::InvalidInput(message).into());
                }
                Ok((
                    (),
                    Some(ActionOutcome {
                        saved: true,
                        ..ActionOutcome::default()
                    }),
                ))
            },
            on_done,
            cx,
        );
    }

    /// Saves the active build to its existing saved path and invokes `on_complete(saved, cx)`.
    pub fn save_active_build(
        &mut self,
        on_complete: Option<impl FnOnce(bool, &mut Context<Self>) + 'static>,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = self.session_generation;
        self.pending_saves += 1;
        self.enqueue(
            PendingOp {
                work: Box::new(|session| {
                    let saved = session.save_active_build()?;
                    let status = session.status()?;
                    let build = session.build_view()?;
                    let bloodlines = read_bloodlines(session, status.session_status.active_game);
                    let notice = saved.then(|| {
                        build
                            .as_ref()
                            .and_then(|b| b.session.active_build_name.as_deref())
                            .map_or_else(
                                || "Saved build.".to_owned(),
                                |name| format!("Saved build \"{name}\"."),
                            )
                    });
                    Ok(OpOutput::views(OpResult {
                        status,
                        build,
                        bloodlines,
                        notice,
                        replaces_build: false,
                        saved,
                        opened: None,
                        startup_error: None,
                        load_error: None,
                    }))
                }),
                on_complete: Some(Box::new(move |status, session, cx| {
                    session.pending_saves -= 1;
                    if let Some(cb) = on_complete {
                        cb(status.ok && status.saved, cx);
                    }
                })),
                clear_error: true,
                error_banner: true,
                expected_generation: Some(expected_generation),
                build_edit: false,
            },
            cx,
        );
    }

    /// Updates character level and bandit.
    pub fn set_build_header(
        &mut self,
        level: Option<u32>,
        bandit: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(move |session| session.set_build_header(level, bandit), cx);
    }

    /// Applies a passive tree class or ascendancy change.
    pub fn change_class(&mut self, change: ClassChange, cx: &mut Context<Self>) {
        let choice = TreeChoice::Class(change);
        self.run_edit(move |session| session.make_tree_choice(&choice), cx);
    }

    /// Selects a `PoE` 1 secondary ascendancy (bloodline). `0` clears it.
    pub fn set_secondary_ascendancy(&mut self, id: u32, cx: &mut Context<Self>) {
        self.set_secondary_ascendancy_with_node(id, None, cx);
    }

    /// Selects a `PoE` 1 secondary ascendancy (bloodline) and optionally allocates `node_id`.
    pub fn set_secondary_ascendancy_with_node(
        &mut self,
        id: u32,
        node_id: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let choice = TreeChoice::SecondaryAscendancy { id, node_id };
        self.run_edit(move |session| session.make_tree_choice(&choice), cx);
    }

    /// Applies any passive tree choice edit.
    pub fn make_tree_choice(&mut self, choice: TreeChoice, cx: &mut Context<Self>) {
        self.run_edit(move |session| session.make_tree_choice(&choice), cx);
    }

    /// Selects the 1-based main socket group.
    pub fn set_main_socket_group(&mut self, group: u32, cx: &mut Context<Self>) {
        self.run_edit(move |session| session.set_main_socket_group(group), cx);
    }

    /// Applies a patch to a socket group.
    pub fn update_skill_group(
        &mut self,
        group_index: usize,
        patch: SkillGroupUpdate,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.update_skill_group(group_index, patch),
            cx,
        );
    }

    /// Updates the main skill choices (stat set, part, stages, mines, minion).
    pub fn update_main_skill_choices(
        &mut self,
        choices: SkillChoicesUpdate,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| session.update_main_skill_choices(&choices),
            cx,
        );
    }
}

pub(super) fn read_bloodlines(session: &BuildSession, game: Game) -> Vec<BloodlineEntry> {
    session
        .with_game_tree(game, |_, tree| bloodlines_from_tree(tree))
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn bloodlines_from_tree(tree: &PassiveTreeData) -> Vec<BloodlineEntry> {
    let mut bloodlines: Vec<_> = tree
        .alternate_ascendancies
        .iter()
        .map(|asc| BloodlineEntry {
            id: asc.id,
            name: asc.name.clone(),
            legacy: asc.is_legacy(),
        })
        .collect();
    bloodlines.sort_by(|left, right| left.name.cmp(&right.name));
    bloodlines
}
