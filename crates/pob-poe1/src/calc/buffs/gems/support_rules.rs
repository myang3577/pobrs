//! Which supports support a skill (`calcLib.canGrantedEffectSupportActiveSkill`).

use std::collections::BTreeSet;

use pob_data_gen::game_data::SkillDef;

use super::GemEffect;
use crate::calc::gear::SlotItem;
use crate::calc::weapon::ONE_HANDED_MELEE;

/// Evaluates a type expression in reverse Polish notation (`doesTypeExpressionMatch`).
fn eval_type_expr(expr: &[String], has_type: impl Fn(&String) -> bool) -> bool {
    let mut stack: Vec<bool> = Vec::with_capacity(expr.len());
    for token in expr {
        match token.as_str() {
            "NOT" => {
                if let Some(top) = stack.last_mut() {
                    *top = !*top;
                }
            }
            "AND" | "OR" => {
                let (Some(rhs), Some(lhs)) = (stack.pop(), stack.pop()) else {
                    continue;
                };
                stack.push(if token == "AND" {
                    lhs && rhs
                } else {
                    lhs || rhs
                });
            }
            _ => stack.push(has_type(token)),
        }
    }
    stack.into_iter().any(std::convert::identity)
}

/// True when the weapons of a support match those of the skill. A support for one weapon type does
/// not support a skill without a weapon type.
fn weapon_types_match(
    support: &SkillDef,
    active: &SkillDef,
    types: &BTreeSet<String>,
    gear: &[SlotItem],
) -> bool {
    if support.weapon_types.is_empty() {
        return true;
    }
    let wielded = || {
        gear.iter()
            .filter(|item| matches!(item.slot.as_str(), "Weapon 1" | "Weapon 2"))
            .filter_map(|item| item.weapon.as_ref())
    };
    let granted_by_support = types.contains("SkillGrantedBySupport");
    let active_types: Vec<&str> = if active.weapon_types.is_empty() && granted_by_support {
        // Skills that supports grant have no weapon types of their own.
        wielded().map(|weapon| weapon.item_type.as_str()).collect()
    } else {
        active.weapon_types.iter().map(String::as_str).collect()
    };
    if active_types.is_empty() {
        return false;
    }
    let all_one_handed = wielded().any(|weapon| weapon.counts_as_all_1h);
    support.weapon_types.iter().any(|name| {
        let name = name.as_str();
        active_types.contains(&name) || (all_one_handed && ONE_HANDED_MELEE.contains(&name))
    })
}

/// True when `support` supports the skill `active` that has the skill types `types`, for a
/// character with the items `gear`.
pub(in crate::calc) fn can_support(
    support: &SkillDef,
    active: &SkillDef,
    types: &BTreeSet<String>,
    gear: &[SlotItem],
) -> bool {
    if active.cannot_be_supported || !weapon_types_match(support, active, types, gear) {
        return false;
    }
    let excluded = !support.exclude_skill_types.is_empty()
        && eval_type_expr(&support.exclude_skill_types, |name| types.contains(name));
    // The skills of the minions decide too, but only for the types that the support needs.
    let has_type = |name: &String| {
        types.contains(name)
            || (!support.ignore_minion_types && active.minion_skill_types.contains(name))
    };
    !excluded
        && (support.require_skill_types.is_empty()
            || eval_type_expr(&support.require_skill_types, has_type))
}

/// Whether `support` supports the skill `active` on its own, without the skill types that other
/// supports add and without the weapons of a character.
#[must_use]
pub fn supports_skill(support: &SkillDef, active: &SkillDef) -> bool {
    let types = active.skill_types.iter().cloned().collect();
    can_support(support, active, &types, &[])
}

/// Links compatible supports in a fixpoint loop (`CalcActiveSkill.lua`) and returns the linked
/// supports together with the active skill's effective `SkillType` set.
pub(in crate::calc) fn link_supports<'a>(
    candidates: &[GemEffect<'a>],
    active: &SkillDef,
    gear: &[SlotItem],
) -> (Vec<GemEffect<'a>>, BTreeSet<String>) {
    let mut types: BTreeSet<String> = active.skill_types.iter().cloned().collect();
    // Constriction prevents all other supports (`CalcActiveSkill.lua:114`).
    let constriction = candidates.iter().find(|support| {
        support.skill.id == "SupportConstriction"
            && can_support(support.skill, active, &types, gear)
    });
    let candidates = constriction.map_or(candidates, std::slice::from_ref);
    let mut seen = vec![false; candidates.len()];
    while candidates.iter().enumerate().any(|(i, s)| {
        if seen[i] || !can_support(s.skill, active, &types, gear) {
            return false;
        }
        seen[i] = true;
        types.extend(s.skill.add_skill_types.iter().cloned());
        true
    }) {}
    let linked = candidates
        .iter()
        .filter(|s| can_support(s.skill, active, &types, gear))
        .cloned()
        .collect();
    (linked, types)
}
