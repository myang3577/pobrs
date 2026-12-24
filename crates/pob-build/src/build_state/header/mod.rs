//! Edit of the character header: level, class, ascendancy, and bandit.

use pob_core::Game;
use pob_data_gen::tree::{PassiveTreeData, TreeAscendancy, TreeClass};

use super::BuildState;
use super::character_choices::{is_bandit, sync_text_config};
use super::edit::{active_spec_mut, not_found, trim_non_empty};
use super::passive::{
    ClassPick, OldClassState, cluster_subgraphs_for, migrate_class_nodes, spec_class,
};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildSummary};

#[cfg(test)]
mod tests;

fn normalize_bandit(game: Game, value: Option<String>) -> Result<Option<String>, BuildError> {
    if game != Game::Poe1 {
        return Ok(None);
    }
    let Some(trimmed) = trim_non_empty(value) else {
        return Ok(None);
    };
    match trimmed.as_str() {
        "None" | "Eramir" => Ok(None),
        bandit if is_bandit(bandit) => Ok(Some(trimmed)),
        other => Err(BuildError::InvalidInput(format!(
            "unknown bandit '{other}'"
        ))),
    }
}

/// The class and ascendancy of `pick` in `tree`.
fn resolve_class(
    tree: &PassiveTreeData,
    pick: ClassPick,
) -> Result<(&TreeClass, Option<&TreeAscendancy>), BuildError> {
    let class = tree
        .classes
        .iter()
        .find(|class| class.id == pick.class_id)
        .ok_or_else(|| {
            BuildError::InvalidInput(format!(
                "the {} tree has no class ID {}",
                tree.tree_version, pick.class_id
            ))
        })?;
    let ascendancy = match pick.ascend_class_id.checked_sub(1) {
        Some(position) => Some(
            usize::try_from(position)
                .ok()
                .and_then(|position| class.ascendancies.get(position))
                .ok_or_else(|| {
                    BuildError::InvalidInput(format!(
                        "the {} class has no ascendancy ID {}",
                        class.name, pick.ascend_class_id
                    ))
                })?,
        ),
        None => None,
    };
    Ok((class, ascendancy))
}

impl BuildState {
    /// Selects a class and ascendancy inside a recorded edit (upstream `PassiveSpec:SelectClass`
    /// and `SelectAscendClass`). Moves the start nodes and prunes the nodes that lose their link.
    pub(super) fn select_class(&mut self, pick: ClassPick) -> Result<(), BuildError> {
        let game_data = self.active_game_data()?;
        let doc_ref = self.active_build_ref()?;
        let game = doc_ref.game;
        let spec_version = active_spec(doc_ref).and_then(|s| s.tree_version.as_deref());
        let tree = game_data.tree_for_version(spec_version)?;
        let (class, ascendancy) = resolve_class(tree, pick)?;
        let old_class = OldClassState::capture(doc_ref, tree);
        let subgraphs = cluster_subgraphs_for(doc_ref, tree, Some(&game_data));

        let (doc, summary) = self.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        let spec = active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
        let class_changed = spec_class(tree, spec).map(|class| class.id) != Some(pick.class_id);
        let asc_changed =
            class_changed || spec.ascend_class_id.unwrap_or(0) != pick.ascend_class_id;
        spec.class_id = Some(pick.class_id);
        spec.ascend_class_id = Some(pick.ascend_class_id);
        if game == Game::Poe2 {
            spec.class_internal_id = Some(pick.class_id);
            spec.ascendancy_internal_id = ascendancy.and_then(|asc| asc.internal_id.clone());
        }
        migrate_class_nodes(
            spec,
            tree,
            subgraphs.as_ref(),
            &old_class,
            class_changed,
            asc_changed,
        );
        doc.meta.class_name = Some(class.name.clone());
        doc.meta.ascend_class_name = ascendancy.map(|asc| asc.name.clone());
        *summary = BuildSummary::from_document(doc);
        Ok(())
    }

    /// Updates the character level and the `PoE` 1 bandit choice.
    ///
    /// Without `level`, the level follows the allocated points (`characterLevelAutoMode`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `bandit` is invalid.
    pub fn set_build_header(
        &mut self,
        level: Option<u32>,
        bandit: Option<String>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let bandit_val = normalize_bandit(game, bandit)?;
            let (doc, summary) = state.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
            doc.meta.character_level_auto_mode = level.is_none();
            if let Some(level) = level {
                doc.meta.level = level.clamp(1, 100);
            }
            doc.meta.bandit.clone_from(&bandit_val);
            if game == Game::Poe1 {
                sync_text_config(doc, "bandit", bandit_val.as_deref());
            }
            *summary = BuildSummary::from_document(doc);
            Ok(())
        })
    }
}
