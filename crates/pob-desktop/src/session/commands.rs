//! Shell build edit commands and passive-tree ascendancy lookup for [`SessionController`].

use gpui::Context;
use pob_build::{SkillChoicesUpdate, SkillGroupUpdate};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_session::BuildSession;
use pob_session::edit::tree_choices::TreeChoice;

use super::queue::{OpOutput, OpResult, PendingOp};
use super::{ActionOutcome, AscendancyEntry, AscendancyKind, SessionController, SessionEvent};

/// Bloodlines that players cannot obtain any more; upstream lists them only while selected.
const LEGACY_BLOODLINES: [&str; 3] = ["Warden", "Warlock", "Primalist"];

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
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Switches the active game, starting a clean build when the active build belongs to the other
    /// game.
    pub fn switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        self.run_action(
            move |session| {
                let status = session.switch_game(game)?;
                Ok(ActionOutcome {
                    status: Some(status),
                    replaces_build: true,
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
                    let ascendancies =
                        read_ascendancies(session, status.session_status.active_game);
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
                        ascendancies,
                        notice,
                        replaces_build: false,
                        saved,
                        imported: None,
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

    /// Updates character level, class, ascendancy, and bandit.
    pub fn set_build_header(
        &mut self,
        level: Option<u32>,
        class_name: String,
        ascendancy_name: Option<String>,
        bandit: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |session| {
                session.set_build_header(level, &class_name, ascendancy_name.as_deref(), bandit)
            },
            cx,
        );
    }

    /// Applies a passive tree class or ascendancy change.
    pub fn change_class(
        &mut self,
        class_name: String,
        ascendancy_name: Option<String>,
        connect: bool,
        node_id: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let choice = TreeChoice::Class {
            class_name,
            ascendancy_name,
            connect,
            node_id,
        };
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

pub(super) fn read_ascendancies(session: &BuildSession, game: Game) -> Vec<AscendancyEntry> {
    session
        .with_game_tree(game, |_, tree| ascendancies_from_tree(tree))
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn ascendancies_from_tree(tree: &PassiveTreeData) -> Vec<AscendancyEntry> {
    let mut bloodlines: Vec<_> = tree
        .alternate_ascendancies
        .iter()
        .map(|asc| AscendancyEntry {
            name: asc.name.clone(),
            kind: AscendancyKind::Bloodline {
                id: asc.id,
                legacy: LEGACY_BLOODLINES.contains(&asc.upstream_id.as_str()),
            },
        })
        .collect();
    bloodlines.sort_by(|left, right| left.name.cmp(&right.name));

    tree.classes
        .iter()
        .flat_map(|class| {
            class.ascendancies.iter().map(|asc| AscendancyEntry {
                name: asc.name.clone(),
                kind: AscendancyKind::Class {
                    class_name: class.name.clone(),
                },
            })
        })
        .chain(bloodlines)
        .collect()
}
