//! Base flags of a skill before support gems add their flags and skill types.

use std::collections::BTreeSet;

use pob_data_gen::game_data::SkillDef;

pub(in crate::calc) fn base_flags(skill: &SkillDef, stat_set_index: usize) -> BTreeSet<String> {
    let stat_set = skill.stat_sets.get(stat_set_index);
    let mut flags: BTreeSet<_> =
        stat_set.map_or_default(|set| set.base_flags.iter().cloned().collect());
    if !stat_set.is_some_and(|set| set.cannot_hit)
        && skill
            .skill_types
            .iter()
            .any(|kind| matches!(kind.as_str(), "Attack" | "Damage" | "Projectile"))
    {
        flags.insert("hit".to_owned());
    }
    flags
}
