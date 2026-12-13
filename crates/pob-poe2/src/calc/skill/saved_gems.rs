//! The skills and levels of saved gems, as upstream reads them (`SkillsTab.lua:310-331` and
//! `SkillsTab:ProcessSocketGroup`).

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillOrigin};

use super::{gem_def, gem_skill};

/// The gem of a saved gem that has only a name (`SkillsTab:FindSkillGem`): the one socketable gem
/// with the name, or `None` when two gems have it, such as the active and the support Unleash.
/// Skills granted by items or the passive tree do not count.
pub(super) fn gem_of_name<'a>(data: &'a GameDataBundle, name: &str) -> Option<&'a GemDef> {
    let socketable = |def: &GemDef| {
        data.skill_for_gem(def)
            .is_some_and(|skill| skill.origin == SkillOrigin::Gem)
    };
    let mut found = data
        .gems
        .iter()
        .filter(|def| def.name.eq_ignore_ascii_case(name) && socketable(def));
    match (found.next(), found.next()) {
        (Some(def), None) => Some(def),
        _ => None,
    }
}

/// Returns `doc` without the skill of each gem whose game ID no gem has, or `None` when no gem
/// changes. Upstream reads the skill ID of a gem only when the gem has no game ID. So an item or
/// passive skill that the build saved with an unknown game ID falls back to name lookup, which
/// excludes item- and passive-granted skills (`SkillsTab.lua:329-351`, `:1266`).
pub(in crate::calc) fn with_known_gems(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let unknown = |gem: &GemSpec| {
        let Some(gem_id) = gem.gem_id.as_deref() else {
            return false;
        };
        if data.gems.iter().any(|def| def.game_id == gem_id) {
            return false;
        }
        let skill_origin = gem
            .skill_id
            .as_deref()
            .and_then(|id| data.skill_by_id(id))
            .or_else(|| {
                data.gem_by_id(gem_id)
                    .and_then(|def| data.skill_for_gem(def))
            })
            .map(|skill| skill.origin);
        if skill_origin.is_some_and(|origin| origin != SkillOrigin::Gem) {
            return true;
        }
        let Some(skill_id) = gem.skill_id.as_deref() else {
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
        gem.gem_id = None;
        gem.skill_id = None;
    }
    Some(doc)
}

/// The level of `gem` that upstream keeps when it loads the gem: a level that its skill has
/// (`calcLib.validateGemLevel`). `None` when the gem has no level or no known skill.
fn valid_gem_level(gem: &GemSpec, data: &GameDataBundle) -> Option<u32> {
    let level = gem.level?;
    let skill = gem_skill(data, gem)?;
    let natural_max = gem_def(data, gem).map(|def| def.natural_max_level);
    Some(skill.valid_level(natural_max, level))
}

/// Returns `doc` with each gem at a level that its skill has, or `None` when no gem changes.
/// Upstream sets the levels when it loads a build and after each change of a group
/// (`SkillsTab:ProcessSocketGroup`).
pub(in crate::calc) fn with_valid_gem_levels(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let changes = |gem: &GemSpec| valid_gem_level(gem, data).is_some_and(|l| Some(l) != gem.level);
    let gems = || {
        doc.skill_sets
            .iter()
            .flat_map(|set| &set.groups)
            .flat_map(|group| &group.gems)
    };
    if !gems().any(changes) {
        return None;
    }
    let mut doc = doc.clone();
    let groups = doc.skill_sets.iter_mut().flat_map(|set| &mut set.groups);
    for gem in groups.flat_map(|group| &mut group.gems) {
        if let Some(level) = valid_gem_level(gem, data) {
            gem.level = Some(level);
        }
    }
    Some(doc)
}
