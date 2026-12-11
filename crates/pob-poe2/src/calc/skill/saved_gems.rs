//! The skills of saved gems, as upstream reads them (`SkillsTab.lua:310-331`).

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::GameDataBundle;

/// Returns `doc` without the skill of each gem whose game ID no gem has, or `None` when no gem
/// changes. Upstream reads the skill ID of a gem only when the gem has no game ID. So an item
/// skill that the build saved with a game ID has no skill: no gem grants it.
pub(in crate::calc) fn with_known_gems(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let unknown = |gem: &GemSpec| {
        let (Some(gem_id), Some(skill_id)) = (gem.gem_id.as_deref(), gem.skill_id.as_deref())
        else {
            return false;
        };
        // A gem of a variant has the game ID of another gem, which the data does not keep.
        data.gem_by_id(gem_id).is_none()
            && !data
                .gems
                .iter()
                .any(|def| def.granted_effect_id == skill_id)
    };
    let gems = || {
        doc.skill_sets
            .iter()
            .flat_map(|set| &set.groups)
            .flat_map(|group| &group.gems)
    };
    if !gems().any(unknown) {
        return None;
    }
    let mut doc = doc.clone();
    let gems = doc.skill_sets.iter_mut().flat_map(|set| &mut set.groups);
    for gem in gems
        .flat_map(|group| &mut group.gems)
        .filter(|gem| unknown(gem))
    {
        gem.skill_id = None;
    }
    Some(doc)
}
