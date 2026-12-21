//! Conversion of tree specs to another passive tree version (upstream `TreeTab:ConvertToVersion`
//! and `TreeTab:ConvertAllToVersion`), and the tree versions of the version drop-down.

use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass};

use super::{spec_class, start_nodes, sync_active_spec_names};
use crate::build_state::BuildState;
use crate::build_state::passive::drop_disconnected_spec_nodes;
use crate::evaluate::{CLUSTER_NODE_ID_MIN, active_spec, active_spec_index};
use crate::game_data::normalize_version;
use crate::game_data::tree_versions::{compare_tree_versions, tree_version_label, with_variant_of};
use crate::{BuildError, GameData};

/// One entry of the tree version drop-down (upstream `treeVersionList` and
/// `treeVersions[version].display`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeVersionOption {
    /// Version, for example `3_29`.
    pub version: String,
    /// Display of the version, for example `3.29` or `3.25 (ruthless)`.
    pub label: String,
}

/// The passive tree versions of the game data of a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeVersions {
    /// The loaded trees, in the order of upstream `treeVersionList`.
    pub options: Vec<TreeVersionOption>,
    /// Version of the active spec.
    pub active: String,
    /// The target tree, which upstream offers in the bar above the tree bar for an older spec
    /// (upstream `latestTreeVersion`).
    pub target: String,
    /// The tree that the convert bar converts the active spec to: the target tree with the variant
    /// of the active spec when that tree is loaded, such as `3_30_ruthless` for `3_22_ruthless`.
    pub convert_target: String,
}

impl TreeVersions {
    /// Whether the active spec is of an older tree, for which upstream shows the convert bar: a
    /// version that is not the target tree or a variant of it, such as `3_30_ruthless`
    /// (upstream `TreeTab:SetActiveSpec`).
    #[must_use]
    pub fn is_older(&self) -> bool {
        is_older_version(&self.active, &self.target)
    }
}

/// Whether `version` is not `target` or a variant of it.
pub(crate) fn is_older_version(version: &str, target: &str) -> bool {
    version != target
        && version
            .strip_prefix(target)
            .is_none_or(|variant| !variant.starts_with('_'))
}

/// `target` with the variant of `version` when that tree is loaded, else `target` (upstream
/// `TreeTab:ConvertToVersion` without `ignoreTreeSubType`).
fn variant_target(target: &str, version: &str, game_data: &GameData) -> String {
    with_variant_of(target, version)
        .filter(|variant| game_data.trees.contains(variant))
        .unwrap_or_else(|| target.to_owned())
}

/// Version of `spec`. A spec without a version uses the target tree.
fn spec_version(spec: Option<&TreeSpec>, game_data: &GameData) -> String {
    let version = spec.and_then(|spec| spec.tree_version.as_deref());
    normalize_version(version.unwrap_or(&game_data.tree.tree_version))
}

/// The tree versions that `game_data` loaded, and the versions of the active spec and of new specs.
#[must_use]
pub fn tree_versions(doc: &BuildDocument, game_data: &GameData) -> TreeVersions {
    let mut versions: Vec<&String> = game_data.trees.versions().collect();
    versions.sort_by(|a, b| compare_tree_versions(a, b));
    let active = spec_version(active_spec(doc), game_data);
    let target = normalize_version(&game_data.tree.tree_version);
    TreeVersions {
        options: versions
            .into_iter()
            .map(|version| TreeVersionOption {
                version: version.clone(),
                label: tree_version_label(version),
            })
            .collect(),
        convert_target: variant_target(&target, &active, game_data),
        active,
        target,
    }
}

/// The tree of `version`. An empty version is not the target tree here.
fn loaded_tree<'a>(
    game_data: &'a GameData,
    version: &str,
) -> Result<(String, &'a PassiveTreeData), BuildError> {
    let version = normalize_version(version);
    if version.is_empty() {
        return Err(BuildError::UnknownTreeVersion {
            game: game_data.game,
            version,
            available: game_data.trees.versions().cloned().collect(),
        });
    }
    let tree = game_data.tree_for_version(Some(&version))?;
    Ok((version, tree))
}

/// Upstream ID of an ascendancy that stays the same across tree versions.
fn ascendancy_key(class: &TreeClass, ascend_class_id: Option<u32>) -> Option<&str> {
    let position = usize::try_from(ascend_class_id?.checked_sub(1)?).ok()?;
    let asc = class.ascendancies.get(position)?;
    Some(asc.internal_id.as_deref().unwrap_or(&asc.id))
}

/// The class and ascendancy of `spec` in the tree `to`. The class keeps its ID.
fn map_class(
    spec: &mut TreeSpec,
    game: Game,
    (from, to): (&PassiveTreeData, &PassiveTreeData),
) -> Result<(), BuildError> {
    let Some(old_class) = spec_class(from, spec) else {
        return Ok(());
    };
    let new_class = to
        .classes
        .iter()
        .find(|class| class.id == old_class.id)
        .ok_or_else(|| {
            BuildError::InvalidInput(format!(
                "the {} tree has no {} class",
                tree_version_label(&to.tree_version),
                old_class.name
            ))
        })?;
    match game {
        Game::Poe1 => map_poe1_ascendancy(spec, new_class),
        Game::Poe2 => map_poe2_class(spec, old_class, new_class),
    }
    Ok(())
}

/// The ascendancy of a `PoE` 1 spec in another tree. The ID stays, as upstream keeps it, so an
/// alternate tree gives the alternate ascendancy at the same position. An ascendancy that the
/// class does not have becomes none, as upstream `PassiveSpec:SelectAscendClass` shows.
fn map_poe1_ascendancy(spec: &mut TreeSpec, new_class: &TreeClass) {
    let has_ascendancy = spec
        .ascend_class_id
        .and_then(|id| usize::try_from(id).ok())
        .is_some_and(|id| id <= new_class.ascendancies.len());
    if !has_ascendancy {
        spec.ascend_class_id = Some(0);
    }
}

/// The class and ascendancy of a `PoE` 2 spec in another tree. Upstream `PoE` 2
/// `PassiveSpec:RestoreUndoState` finds them by `classInternalId` and `ascendancyInternalId`,
/// because their positions change between versions. Without a match, the spec has no ascendancy.
fn map_poe2_class(spec: &mut TreeSpec, old_class: &TreeClass, new_class: &TreeClass) {
    let old_ascendancy = ascendancy_key(old_class, spec.ascend_class_id);
    spec.class_id = Some(new_class.id);
    spec.class_internal_id = Some(new_class.id);
    let found = new_class
        .ascendancies
        .iter()
        .enumerate()
        .find(|(_, asc)| old_ascendancy == Some(asc.internal_id.as_deref().unwrap_or(&asc.id)));
    if let Some((position, asc)) = found {
        spec.ascend_class_id = u32::try_from(position + 1).ok();
        spec.ascendancy_internal_id.clone_from(&asc.internal_id);
    } else {
        spec.ascend_class_id = Some(0);
        spec.ascendancy_internal_id = None;
    }
}

/// `spec` in the tree `to` of `version`, like upstream `PassiveSpec:ImportFromNodeList`: the nodes
/// that the tree does not have are de-allocated, and so is a mastery without a selected effect.
/// Cluster jewel nodes stay. The other spec data stays as upstream copies it.
fn converted_spec(
    spec: &TreeSpec,
    game: Game,
    (from, to): (&PassiveTreeData, &PassiveTreeData),
    version: String,
) -> Result<TreeSpec, BuildError> {
    let mut converted = spec.clone();
    converted.tree_version = Some(version);
    // The URL has the nodes of the old tree. The export writes a new one.
    converted.url = None;
    map_class(&mut converted, game, (from, to))?;
    let has_effect = |id: u32| spec.mastery_effects.iter().any(|&(node, _)| node == id);
    let kept = |id: u32| {
        id >= CLUSTER_NODE_ID_MIN
            || to
                .node(id)
                .is_some_and(|node| node.kind != NodeKind::Mastery || has_effect(id))
    };
    converted.nodes = spec.nodes.iter().copied().filter(|&id| kept(id)).collect();
    for start in start_nodes(to, &converted) {
        if !converted.nodes.contains(&start) {
            converted.nodes.push(start);
        }
    }
    for nodes in converted.weapon_sets.values_mut() {
        nodes.retain(|&id| kept(id));
    }
    Ok(converted)
}

/// The game data of the active build.
fn active_game_data(state: &BuildState) -> Result<Arc<GameData>, BuildError> {
    let game = state.active_build_ref()?.game;
    state
        .game_data_shared(game)
        .ok_or(BuildError::GameDataNotLoaded(game))
}

/// Spec `index` of `doc` converted to the tree of `version`.
fn convert_spec_at(
    doc: &BuildDocument,
    index: usize,
    game_data: &GameData,
    version: &str,
) -> Result<TreeSpec, BuildError> {
    let spec = &doc.specs[index];
    let from = game_data.tree_for_version(spec.tree_version.as_deref())?;
    let (version, to) = loaded_tree(game_data, version)?;
    converted_spec(spec, doc.game, (from, to), version)
}

impl BuildState {
    /// Converts the active spec to the tree of `version` itself, also for a variant spec (upstream
    /// `TreeTab:ConvertToVersion`). The converted spec goes after the active spec and becomes
    /// active. With `keep_original` false, it replaces the active spec ("Convert"); with true,
    /// the old spec stays ("Copy + Convert").
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the tree of
    /// `version` or of the active spec is not loaded, or the tree of `version` does not have the
    /// class of the spec. The build stays unchanged.
    pub fn convert_tree_spec(
        &mut self,
        version: &str,
        keep_original: bool,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = active_game_data(state)?;
            let doc = &mut state.build.as_mut().ok_or(BuildError::NoActiveBuild)?.0;
            let active = active_spec_index(doc)
                .ok_or_else(|| BuildError::InvalidInput("the build has no tree spec".to_owned()))?;
            let converted = convert_spec_at(doc, active, &game_data, version)?;
            let index = if keep_original {
                doc.specs.insert(active + 1, converted);
                active + 1
            } else {
                doc.specs[active] = converted;
                active
            };
            drop_disconnected_spec_nodes(doc, index, &game_data);
            doc.active_spec = u32::try_from(index + 1)
                .map_err(|_| BuildError::InvalidInput("tree spec ID overflow".to_owned()))?;
            sync_active_spec_names(state)
        })
    }

    /// Replaces each spec of another tree version with the spec converted to `version` (upstream
    /// `TreeTab:ConvertAllToVersion`). A spec of a variant, such as ruthless, converts to that
    /// variant of `version` when it is loaded, so a spec of that variant stays unchanged. The
    /// active spec stays active.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the tree of
    /// `version` or of a spec is not loaded, or the tree of `version` does not have the class of
    /// a spec. The build stays unchanged.
    pub fn convert_all_tree_specs(&mut self, version: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = active_game_data(state)?;
            let (target, _) = loaded_tree(&game_data, version)?;
            let doc = &mut state.build.as_mut().ok_or(BuildError::NoActiveBuild)?.0;
            for index in 0..doc.specs.len() {
                let version = spec_version(Some(&doc.specs[index]), &game_data);
                let target = variant_target(&target, &version, &game_data);
                if version != target {
                    doc.specs[index] = convert_spec_at(doc, index, &game_data, &target)?;
                    drop_disconnected_spec_nodes(doc, index, &game_data);
                }
            }
            sync_active_spec_names(state)
        })
    }
}
