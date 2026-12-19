//! Edit of the character header: level, class, ascendancy, and bandit.

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::PassiveTreeData;

use super::BuildState;
use super::character_choices::sync_text_config;
use super::edit::{active_spec_mut, trim_non_empty};
use super::passive::{OldClassState, cluster_subgraphs_for, migrate_class_nodes};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildSummary};

#[cfg(test)]
mod tests;

fn normalize_ascendancy(value: Option<&str>) -> Option<String> {
    trim_non_empty(value.map(str::to_owned)).filter(|name| name != "None")
}

fn normalize_bandit(game: Game, value: Option<String>) -> Result<Option<String>, BuildError> {
    if game != Game::Poe1 {
        return Ok(None);
    }
    let Some(trimmed) = trim_non_empty(value) else {
        return Ok(None);
    };
    match trimmed.as_str() {
        "None" | "Eramir" => Ok(None),
        "Alira" | "Kraityn" | "Oak" => Ok(Some(trimmed)),
        other => Err(BuildError::InvalidInput(format!(
            "unknown bandit '{other}'"
        ))),
    }
}

struct ResolvedHeaderClass {
    class_name: String,
    ascendancy_name: Option<String>,
    class_id: u32,
    ascend_class_id: u32,
}

fn resolve_header_class(
    tree: &PassiveTreeData,
    class_name: &str,
    ascendancy: Option<&str>,
) -> Result<ResolvedHeaderClass, BuildError> {
    let cls = tree
        .classes
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(class_name))
        .ok_or_else(|| BuildError::InvalidInput(format!("unknown class '{class_name}'")))?;
    let (ascendancy_name, ascend_class_id) = match ascendancy {
        Some(name) => {
            let (pos, asc) = cls
                .ascendancies
                .iter()
                .enumerate()
                .find(|(_, a)| a.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    BuildError::InvalidInput(format!(
                        "unknown ascendancy '{name}' for class '{}'",
                        cls.name
                    ))
                })?;
            let id = u32::try_from(pos + 1).unwrap_or(0);
            (Some(asc.name.clone()), id)
        }
        None => (None, 0),
    };
    Ok(ResolvedHeaderClass {
        class_name: cls.name.clone(),
        ascendancy_name,
        class_id: cls.id,
        ascend_class_id,
    })
}

fn apply_header_spec_ids(
    spec: &mut TreeSpec,
    game: Game,
    resolved: Option<&ResolvedHeaderClass>,
    class_changed: bool,
    asc_changed: bool,
) {
    if let Some(info) = resolved {
        spec.class_id = Some(info.class_id);
        spec.ascend_class_id = Some(info.ascend_class_id);
        if game == Game::Poe2 {
            spec.class_internal_id = Some(info.class_id);
            if info.ascendancy_name.is_none() || class_changed || asc_changed {
                spec.ascendancy_internal_id = None;
            }
        }
    } else if class_changed {
        spec.class_id = None;
        spec.ascend_class_id = None;
        spec.class_internal_id = None;
        spec.ascendancy_internal_id = None;
    } else if asc_changed {
        spec.ascend_class_id = None;
        spec.ascendancy_internal_id = None;
    }
}

impl BuildState {
    /// Selects a class and ascendancy inside a recorded edit. Moves the start nodes and prunes
    /// the nodes that lose their link. Without loaded game data the names are not checked.
    pub(super) fn select_class(
        &mut self,
        class_name: &str,
        ascendancy_name: Option<&str>,
    ) -> Result<(), BuildError> {
        let trimmed_class = class_name.trim();
        if trimmed_class.is_empty() {
            return Err(BuildError::InvalidInput("class name is empty".to_owned()));
        }
        let doc_ref = self.active_build_ref()?;
        let game = doc_ref.game;
        let ascendancy = normalize_ascendancy(ascendancy_name);
        let spec_version = active_spec(doc_ref)
            .and_then(|s| s.tree_version.as_deref())
            .map(str::to_owned);
        let game_data = self.game_data_shared(game);
        let tree = game_data
            .as_ref()
            .map(|b| b.tree_for_version(spec_version.as_deref()))
            .transpose()?;
        let resolved = tree
            .map(|t| resolve_header_class(t, trimmed_class, ascendancy.as_deref()))
            .transpose()?;
        let old_class = tree.map(|t| OldClassState::capture(doc_ref, t));
        let subgraphs = tree.and_then(|t| cluster_subgraphs_for(doc_ref, t));

        let (doc, summary) = self.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        let canon_class = resolved
            .as_ref()
            .map_or_else(|| trimmed_class.to_owned(), |r| r.class_name.clone());
        let canon_asc = resolved
            .as_ref()
            .map_or(ascendancy, |r| r.ascendancy_name.clone());
        let class_changed = doc.meta.class_name.as_deref() != Some(canon_class.as_str());
        let asc_changed = doc.meta.ascend_class_name != canon_asc;

        doc.meta.class_name = Some(canon_class);
        doc.meta.ascend_class_name = canon_asc;
        if let Some(spec) = active_spec_mut(doc) {
            apply_header_spec_ids(spec, game, resolved.as_ref(), class_changed, asc_changed);
            if let (Some(t), Some(old)) = (tree, old_class.as_ref()) {
                migrate_class_nodes(spec, t, subgraphs.as_ref(), old, class_changed, asc_changed);
            }
        }
        *summary = BuildSummary::from_document(doc);
        Ok(())
    }

    /// Updates character level, class, ascendancy, and `PoE` 1 bandit choice.
    ///
    /// Without `level`, the level follows the allocated points (`characterLevelAutoMode`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the tree version of the active spec is not
    /// loaded, `class_name` is empty or unknown in the loaded tree, `ascendancy_name` is unknown
    /// for the class, or `bandit` is invalid.
    pub fn set_build_header(
        &mut self,
        level: Option<u32>,
        class_name: &str,
        ascendancy_name: Option<&str>,
        bandit: Option<String>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let bandit_val = normalize_bandit(game, bandit)?;
            state.select_class(class_name, ascendancy_name)?;
            let (doc, summary) = state.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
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
