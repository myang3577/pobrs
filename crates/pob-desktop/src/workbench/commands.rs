//! Shell build edit commands and passive-tree ascendancy lookup for [`WorkbenchStore`].

use gpui::Context;
use pob_build::{SkillChoicesUpdate, SkillGroupUpdate};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_workbench::Workbench;
use pob_workbench::edit::tree_choices::TreeChoice;

use super::queue::{OpCallback, OpOutput, OpResult, PendingOp};
use super::{ActionOutcome, AscendancyEntry, AscendancyKind, WorkbenchStore};

/// Bloodlines that players cannot obtain any more; upstream lists them only while selected.
const LEGACY_BLOODLINES: [&str; 3] = ["Warden", "Warlock", "Primalist"];

impl WorkbenchStore {
    /// Re-evaluates the active build and refreshes cached status on the background executor.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.run_action(|_| Ok(ActionOutcome::default()), cx);
    }

    /// Undoes the last build edit when history is available; an empty stack is a no-op.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.enqueue_history_step(Workbench::can_undo, Workbench::undo_build, cx);
    }

    /// Reapplies the last undone build edit when history is available; an empty stack is a no-op.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.enqueue_history_step(Workbench::can_redo, Workbench::redo_build, cx);
    }

    fn enqueue_history_step(
        &mut self,
        available: fn(&Workbench) -> bool,
        apply: fn(&Workbench) -> Result<pob_workbench::BuildView, pob_workbench::WorkbenchError>,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = self.build_generation();
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    if !available(workbench) {
                        return Ok(OpOutput::Unchanged);
                    }
                    let build = apply(workbench)?;
                    OpOutput::edited(workbench, build, None, false)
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
            move |workbench| {
                let build = workbench.new_build(game)?;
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
            move |workbench| {
                let status = workbench.switch_game(game)?;
                Ok(ActionOutcome {
                    status: Some(status),
                    replaces_build: true,
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Saves the active build to its existing saved path and invokes `on_complete(saved, cx)`.
    pub fn save_active_build(
        &mut self,
        on_complete: Option<impl FnOnce(bool, &mut Context<Self>) + 'static>,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = self.build_generation();
        self.enqueue(
            PendingOp {
                work: Box::new(|workbench| {
                    let saved = workbench.save_active_build()?;
                    let status = workbench.status()?;
                    let build = workbench.build_view()?;
                    let ascendancies =
                        read_ascendancies(workbench, status.session_status.active_game);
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
                    }))
                }),
                on_complete: on_complete.map(|cb| -> OpCallback {
                    Box::new(move |status, _, cx| cb(status.ok && status.saved, cx))
                }),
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
            move |workbench| {
                workbench.set_build_header(level, &class_name, ascendancy_name.as_deref(), bandit)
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
        self.run_edit(move |workbench| workbench.make_tree_choice(&choice), cx);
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
        self.run_edit(move |workbench| workbench.make_tree_choice(&choice), cx);
    }

    /// Applies any passive tree choice edit.
    pub fn make_tree_choice(&mut self, choice: TreeChoice, cx: &mut Context<Self>) {
        self.run_edit(move |workbench| workbench.make_tree_choice(&choice), cx);
    }

    /// Selects the 1-based main socket group.
    pub fn set_main_socket_group(&mut self, group: u32, cx: &mut Context<Self>) {
        self.run_edit(move |workbench| workbench.set_main_socket_group(group), cx);
    }

    /// Applies a patch to a socket group.
    pub fn update_skill_group(
        &mut self,
        group_index: usize,
        patch: SkillGroupUpdate,
        cx: &mut Context<Self>,
    ) {
        self.run_edit(
            move |workbench| workbench.update_skill_group(group_index, patch),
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
            move |workbench| workbench.update_main_skill_choices(&choices),
            cx,
        );
    }
}

pub(super) fn read_ascendancies(workbench: &Workbench, game: Game) -> Vec<AscendancyEntry> {
    workbench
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
