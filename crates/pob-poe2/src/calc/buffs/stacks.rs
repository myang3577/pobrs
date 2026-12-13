//! The number of stacks of a debuff (`CalcPerform.lua:2479-2489` and `2837-2847`).

use pob_data_gen::constants::StatTag;
use serde_json::Value;

/// The stacks of a debuff whose first modifier has the `GlobalEffect` tag `tag`: the multiplier
/// `effectStackVar` up to its limit, else `skillData.stackCount`, else 1. `multiplier` reads the
/// value of a `Multiplier:<var>` of the skill.
pub(super) fn stack_count(
    tag: Option<&StatTag>,
    data_count: Option<f64>,
    multiplier: impl Fn(&str) -> f64,
) -> f64 {
    let field = |name: &str| tag.and_then(|tag| tag.fields.get(name));
    let text = |name: &str| field(name).and_then(Value::as_str);
    let Some(var) = text("effectStackVar") else {
        return data_count.unwrap_or(1.0);
    };
    let count = multiplier(var);
    if let Some(limit) = field("effectStackLimit").and_then(Value::as_f64) {
        count.min(limit)
    } else if let Some(limit_var) = text("effectStackLimitVar") {
        count.min(multiplier(limit_var))
    } else {
        count
    }
}
