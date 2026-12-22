//! The gems of the socket groups that the environment counts.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::ModDB;
use pob_data_gen::game_data::{GameDataBundle, GemDef};

use super::gem_requirements::collect_gem_req;
use super::{Env, weapon_sets};
use crate::calc::skill;

fn record_group_gems(
    env: &mut Env,
    data: &GameDataBundle,
    group: &SkillGroup,
    counts: &mut [u32; 3],
    motes: &mut [u32; 3],
) {
    // Only the gem that the source grants is not socketed (`fromItem` and `fromTree`,
    // `CalcSetup.lua:2323`, `:2409`). The group can have socketed gems after it.
    let granted_gem = usize::from(group.source.as_deref().is_some_and(|source| {
        source.starts_with("Item:")
            || source.starts_with("Tree:")
            || source == weapon_sets::DEFAULT_ATTACK_SOURCE
    }));
    // Each socketed gem with an active skill counts its motes once, also a support gem that
    // grants a skill (`CalcSetup.lua:2319-2338`).
    let active: BTreeSet<usize> = skill::group_active_skill_entries(data, group)
        .into_iter()
        .map(|(index, _)| index)
        .collect();
    for (index, gem) in group.gems.iter().enumerate().filter(|(_, g)| g.enabled) {
        let Some(def) = skill::gem_def(data, gem) else {
            continue;
        };
        if group.enabled && def.is_support {
            let color = skill::gem_skill(data, gem).and_then(|skill| skill.color);
            if let Some(color) = skill::support_color(color) {
                counts[color] += 1;
            }
        } else if !def.is_support && index >= granted_gem {
            collect_gem_req(env, gem, def, skill::gem_skill(data, gem));
        }
        if active.contains(&index) && index >= granted_gem {
            count_motes(def, motes);
        }
    }
}

/// Adds the Virtuous Barrier motes of one active gem (`virtuousMoteSkillCount` upstream): two
/// per required attribute for a single-attribute gem, otherwise one per required attribute.
fn count_motes(def: &GemDef, motes: &mut [u32; 3]) {
    let required = [def.req_str, def.req_dex, def.req_int].map(|req| req > 0);
    let value = if required.iter().filter(|r| **r).count() == 1 {
        2
    } else {
        1
    };
    for (mote, needed) in motes.iter_mut().zip(required) {
        if needed {
            *mote += value;
        }
    }
}

/// Counts the different crossbow ammunition and grenade skills of the enabled socket groups
/// (`CalcPerform.lua:1399-1407`).
fn fired_skill_types(doc: &BuildDocument, data: &GameDataBundle) -> [f64; 2] {
    let mut kinds: [BTreeSet<&str>; 2] = [BTreeSet::new(), BTreeSet::new()];
    let Some(set) = skill::active_skill_set(doc) else {
        return [0.0; 2];
    };
    let main_idx = usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|v| v.checked_sub(1));
    for (idx, group) in set.groups.iter().enumerate() {
        if Some(idx) != main_idx && !group.enabled {
            continue;
        }
        for entry in skill::group_active_skills(group, data) {
            for (set, kind) in kinds.iter_mut().zip(["CrossbowAmmoSkill", "Grenade"]) {
                if entry.skill.skill_types.iter().any(|t| t == kind) {
                    set.insert(entry.skill.id.as_str());
                }
            }
        }
    }
    kinds.map(|set| f64::from(u32::try_from(set.len()).unwrap_or(u32::MAX)))
}

/// Removes the counts of [`apply_group_gems`].
fn clear_group_gems(env: &mut Env) {
    env.gem_reqs.clear();
    for color in ["Red", "Green", "Blue"] {
        for kind in ["Majority", "MostNumerous"] {
            env.db
                .state
                .conditions
                .remove(&format!("{kind}{color}SocketedSupports"));
        }
    }
}

/// Counts the gems of the socket groups of `doc`: their attribute requirements, the motes of
/// Virtuous Barrier, the supports of each color, and the fired skill types. Only this step of the
/// environment reads the groups, so it can count them again after the groups change. Upstream
/// counts them after the items (`CalcSetup.lua:2319-2338`).
pub(super) fn apply_group_gems(env: &mut Env, doc: &BuildDocument, data: &GameDataBundle) {
    clear_group_gems(env);
    let Some(set) = skill::active_skill_set(doc) else {
        return;
    };
    let main_idx = usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|v| v.checked_sub(1));
    let mut counts = [0_u32; 3];
    // Every build starts with three motes of each attribute.
    let mut motes = [3_u32; 3];
    for (idx, group) in set.groups.iter().enumerate() {
        if group.enabled || Some(idx) == main_idx {
            record_group_gems(env, data, group, &mut counts, &mut motes);
        }
    }
    let [ammo, grenades] = fired_skill_types(doc, data);
    env.db.state.set_multiplier("AmmoTypes", ammo);
    env.db.state.set_multiplier("GrenadeTypes", grenades);
    for (name, count) in ["Strength", "Dexterity", "Intelligence"].iter().zip(motes) {
        env.db
            .state
            .set_multiplier(&format!("{name}MoteSkillCount"), f64::from(count));
    }
    let [red, green, blue] = counts;
    env.db
        .state
        .set_multiplier("RedSupportGems", f64::from(red));
    env.db
        .state
        .set_multiplier("GreenSupportGems", f64::from(green));
    env.db
        .state
        .set_multiplier("BlueSupportGems", f64::from(blue));
    env.support_gem_reqs = counts.map(|c| f64::from(c * 5));
    set_support_color_conditions(&mut env.db, counts);
}

/// Sets the conditions of the support colors that are most numerous (`CalcSetup.lua:2717-2731`).
/// Only a color that has more supports than each other color is the majority, and each of equally
/// numerous colors is most numerous.
fn set_support_color_conditions(db: &mut ModDB<'_>, counts: [u32; 3]) {
    let most = counts.into_iter().max().unwrap_or(0);
    for (color, count) in ["Red", "Green", "Blue"].into_iter().zip(counts) {
        if count != most {
            continue;
        }
        let only = counts.iter().filter(|other| **other == count).count() == 1;
        if only {
            db.state
                .set_condition(&format!("Majority{color}SocketedSupports"), true);
        }
        if most > 0 {
            db.state
                .set_condition(&format!("MostNumerous{color}SocketedSupports"), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

    use super::set_support_color_conditions;

    /// The colors whose `<kind><color>SocketedSupports` condition is set for `counts`.
    fn colors(counts: [u32; 3], kind: &str) -> Vec<&'static str> {
        let mut db = ModDB::new();
        set_support_color_conditions(&mut db, counts);
        let cfg = EvalConfig::default();
        ["Red", "Green", "Blue"]
            .into_iter()
            .filter(|color| db.get_condition(&format!("{kind}{color}SocketedSupports"), &cfg))
            .collect()
    }

    #[test]
    fn each_equally_numerous_color_is_most_numerous() {
        assert_eq!(colors([0, 0, 0], "MostNumerous"), [] as [&str; 0]);
        assert_eq!(colors([1, 0, 1], "MostNumerous"), ["Red", "Blue"]);
        assert_eq!(colors([1, 2, 1], "MostNumerous"), ["Green"]);
        assert_eq!(colors([1, 1, 1], "MostNumerous"), ["Red", "Green", "Blue"]);
    }

    #[test]
    fn only_a_color_with_more_supports_than_each_other_is_the_majority() {
        assert_eq!(colors([1, 0, 1], "Majority"), [] as [&str; 0]);
        assert_eq!(colors([0, 0, 2], "Majority"), ["Blue"]);
        assert_eq!(colors([0, 0, 0], "Majority"), [] as [&str; 0]);
    }
}
