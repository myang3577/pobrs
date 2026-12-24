//! Import of parts of a build into the active build. Each part becomes a new set of the active
//! build, which shows it. The sets that the build has stay as they are.

mod links;
#[cfg(test)]
mod links_tests;
mod merge;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigSet, SkillGroup};

use super::SetKind;
use crate::build_state::edit::active_skill_set_ref;
use crate::build_state::items::active_item_set_ref;
use crate::build_state::passive::{drop_disconnected_nodes, start_nodes};
use crate::evaluate::active_spec;
use crate::import::{convert_legacy_formats, is_url_only};
use crate::{BuildError, BuildInput, BuildState, GameData};

/// What the build in import text has, read before the import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPreview {
    /// Game of the build.
    pub game: Game,
    /// Name of a build planner file. The other formats have no name.
    pub name: Option<String>,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Character level. A build planner file has none.
    pub level: Option<u32>,
    /// Number of items in the slots of the active item set.
    pub item_count: usize,
    /// The parts that have content, in the order of [`PART_KINDS`].
    pub parts: Vec<SetKind>,
}

/// The parts of a build in the order that the app shows them.
const PART_KINDS: [SetKind; 4] = [
    SetKind::TreeSpec,
    SetKind::SkillSet,
    SetKind::ItemSet,
    SetKind::ConfigSet,
];

/// The active config set. An unknown ID selects the first set.
fn active_config_set(doc: &BuildDocument) -> Option<&ConfigSet> {
    doc.config_sets
        .iter()
        .find(|set| set.id == doc.active_config_set)
        .or_else(|| doc.config_sets.first())
}

/// Whether the user made `group`, and not an item or the passive tree.
fn is_user_group(group: &SkillGroup) -> bool {
    group.source.is_none() && !group.gems.is_empty()
}

/// The number of items in the slots of the active item set.
fn item_count(doc: &BuildDocument) -> usize {
    active_item_set_ref(doc).map_or(0, |set| {
        let is_item = |id| id != 0 && doc.items.iter().any(|item| item.id == id);
        set.slots
            .iter()
            .filter(|slot| is_item(slot.item_id))
            .count()
    })
}

/// Whether the active set of `kind` of `doc` has content.
fn has_part(doc: &BuildDocument, kind: SetKind, game_data: Option<&GameData>) -> bool {
    match kind {
        SetKind::TreeSpec => active_spec(doc).is_some_and(|spec| {
            let tree =
                game_data.and_then(|data| data.tree_for_version(spec.tree_version.as_deref()).ok());
            let starts = tree.map_or_else(Vec::new, |tree| start_nodes(tree, spec));
            is_url_only(spec) || spec.nodes.iter().any(|node| !starts.contains(node))
        }),
        SetKind::SkillSet => {
            active_skill_set_ref(doc).is_some_and(|set| set.groups.iter().any(is_user_group))
        }
        SetKind::ItemSet => item_count(doc) != 0,
        SetKind::ConfigSet => active_config_set(doc).is_some_and(|set| {
            !set.inputs.is_empty()
                || set
                    .effective_custom_mods()
                    .is_some_and(|text| !text.is_empty())
        }),
    }
}

impl BuildState {
    /// Reads what the build in `input` has, without an import.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::read_build_input`].
    pub fn preview_build_input(&self, input: &str) -> Result<BuildPreview, BuildError> {
        let is_planner = super::is_json(input);
        let BuildInput { doc, .. } = self.read_build_input(input)?;
        let game_data = self.game_data(doc.game);
        // The notes of a build planner file start with its name.
        let name = doc.notes.as_deref().and_then(|notes| notes.lines().next());
        Ok(BuildPreview {
            game: doc.game,
            name: name.filter(|_| is_planner).map(str::to_owned),
            level: (!is_planner).then_some(doc.meta.level),
            item_count: item_count(&doc),
            parts: PART_KINDS
                .into_iter()
                .filter(|&kind| has_part(&doc, kind, game_data))
                .collect(),
            class_name: doc.meta.class_name,
            ascend_class_name: doc.meta.ascend_class_name,
        })
    }

    /// Adds the active set of each kind in `parts` of the build in `input` to the active build as
    /// a new set, and selects it. The passive tree comes with its jewels. All sets are one undo
    /// step. The loadouts of the active build keep their sets: a set that all of them share gets
    /// their tags, or the name of the only one. Returns what the import could not take of these
    /// parts, and the loadouts that the build lost.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not a build, or if it is a build of the other game. The
    /// active build then stays as it is.
    pub fn import_build_parts(
        &mut self,
        input: &str,
        parts: &[SetKind],
    ) -> Result<Vec<String>, BuildError> {
        let open = self.active_build_ref()?;
        let class = active_spec(open).and_then(|spec| spec.class_internal_id.or(spec.class_id));
        let BuildInput {
            doc: mut source,
            warnings,
        } = self.read_input_of_class(input, class)?;
        if source.game != open.game {
            return Err(BuildError::InvalidInput(
                "the build is for the other game".to_owned(),
            ));
        }
        if let Some(game_data) = self.game_data(source.game) {
            convert_legacy_formats(&mut source, game_data);
            drop_disconnected_nodes(&mut source, game_data);
        }
        let lost = self.recorded(|state| merge::merge_parts(state, &source, parts))?;
        Ok(warnings
            .into_iter()
            .filter(|warning| parts.contains(&warning.part))
            .map(|warning| warning.text)
            .chain(lost)
            .collect())
    }
}
