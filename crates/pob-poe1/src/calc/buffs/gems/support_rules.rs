//! Which supports support a skill (`calcLib.canGrantedEffectSupportActiveSkill`).

use std::collections::BTreeSet;

use pob_data_gen::game_data::SkillDef;

use super::GemEffect;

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
fn weapon_types_match(support: &SkillDef, active: &SkillDef, types: &BTreeSet<String>) -> bool {
    if support.weapon_types.is_empty() {
        return true;
    }
    if active.weapon_types.is_empty() {
        // Skills that supports grant have no weapon types of their own.
        return types.contains("SkillGrantedBySupport");
    }
    let matches = |name: &String| active.weapon_types.contains(name);
    support.weapon_types.iter().any(matches)
}

/// True when `support` supports the skill `active` that has the skill types `types`.
pub(in crate::calc) fn can_support(
    support: &SkillDef,
    active: &SkillDef,
    types: &BTreeSet<String>,
) -> bool {
    if active.cannot_be_supported || !weapon_types_match(support, active, types) {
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

/// Links compatible supports in a fixpoint loop (`CalcActiveSkill.lua`) and returns the linked
/// supports together with the active skill's effective `SkillType` set.
pub(in crate::calc) fn link_supports<'a>(
    candidates: &[GemEffect<'a>],
    active: &SkillDef,
) -> (Vec<GemEffect<'a>>, BTreeSet<String>) {
    let mut types: BTreeSet<String> = active.skill_types.iter().cloned().collect();
    let mut seen = vec![false; candidates.len()];
    while candidates.iter().enumerate().any(|(i, s)| {
        if seen[i] || !can_support(s.skill, active, &types) {
            return false;
        }
        seen[i] = true;
        types.extend(s.skill.add_skill_types.iter().cloned());
        true
    }) {}
    let linked = candidates
        .iter()
        .filter(|s| can_support(s.skill, active, &types))
        .cloned()
        .collect();
    (linked, types)
}
