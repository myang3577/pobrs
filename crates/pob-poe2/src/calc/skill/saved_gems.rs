//! The skills and levels of saved gems, as upstream reads them (`SkillsTab.lua:310-331` and
//! `SkillsTab:ProcessSocketGroup`).

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillOrigin};

/// The gem with the game ID of a gem instance. It has priority over the saved skill, which can have
/// an older ID (`SkillsTab.lua:329-351`). The skill only selects between variants with the same
/// game ID.
///
/// `pobrs` saves the ID of the gem instead, and it can be the game ID of another gem: Artillery
/// Ballista has the ID that is the game ID of Siege Ballista. So a gem with the ID and the skill
/// comes first.
fn gem_of_game_id<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    let id = gem.gem_id.as_deref()?;
    let has_skill = |def: &&GemDef| gem.skill_id.as_ref() == Some(&def.granted_effect_id);
    let mut variants = data.gems.iter().filter(|def| def.game_id == id);
    data.gem_by_id(id)
        .filter(has_skill)
        .or_else(|| variants.clone().find(has_skill))
        .or_else(|| variants.next())
}

/// Resolves the gem definition of a gem instance, if available.
pub(in crate::calc) fn gem_def<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    if let Some(def) = gem_of_game_id(data, gem) {
        return Some(def);
    }
    let by_id = gem.gem_id.as_deref().and_then(|id| data.gem_by_id(id));
    let has_skill = |def: &&GemDef| {
        gem.skill_id
            .as_ref()
            .is_none_or(|id| *id == def.granted_effect_id)
    };
    by_id.filter(has_skill).or_else(|| {
        let named = data.gem_by_name(&gem.name_spec);
        let Some(skill_id) = gem.skill_id.as_deref() else {
            return match gem.gem_id {
                Some(_) => named,
                None => gem_of_name(data, &gem.name_spec),
            };
        };
        // An active gem and a support gem can have the same name. A known skill without a gem has
        // no `gemData` (`SkillsTab.lua:1359-1370`).
        named
            .filter(|def| def.granted_effect_id == skill_id)
            .or_else(|| {
                data.gems
                    .iter()
                    .find(|def| def.granted_effect_id == skill_id)
            })
            .or_else(|| {
                (gem.gem_id.is_some() || data.skill_by_id(skill_id).is_none())
                    .then_some(named)
                    .flatten()
            })
    })
}

/// Resolves the skill of a gem instance.
pub(in crate::calc) fn gem_skill<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
) -> Option<&'a SkillDef> {
    if let Some(def) = gem_of_game_id(data, gem) {
        return data.skill_for_gem(def);
    }
    let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    by_id.or_else(|| data.skill_for_gem(gem_def(data, gem)?))
}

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
