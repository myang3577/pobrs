//! Character choice, config option, and numeric stat comparison.

use std::collections::{BTreeMap, BTreeSet};

use super::types::{ConfigInputDiff, DiffKind, StatDelta};
use crate::build_xml::{BuildDocument, BuildMeta};

/// Config input name of the custom modifier text.
const CUSTOM_MODS_KEY: &str = "customMods";

/// Character choices of the `<Build>` element, by XML attribute name, in display order.
fn character_choices(meta: &BuildMeta) -> [(&'static str, Option<&str>); 5] {
    [
        ("className", meta.class_name.as_deref()),
        ("ascendClassName", meta.ascend_class_name.as_deref()),
        ("bandit", meta.bandit.as_deref()),
        ("pantheonMajorGod", meta.pantheon_major_god.as_deref()),
        ("pantheonMinorGod", meta.pantheon_minor_god.as_deref()),
    ]
}

/// Values of the active config set by option name. The custom modifier text is the text that
/// calculations use.
fn config_values(doc: &BuildDocument) -> BTreeMap<String, String> {
    let Some(set) = doc
        .config_sets
        .iter()
        .find(|set| set.id == doc.active_config_set)
        .or_else(|| doc.config_sets.first())
    else {
        return BTreeMap::new();
    };
    let mut values: BTreeMap<String, String> = set
        .inputs
        .iter()
        .map(|input| (input.name().to_owned(), input.value_text()))
        .collect();
    values.remove(CUSTOM_MODS_KEY);
    if let Some(mods) = set.effective_custom_mods().filter(|mods| !mods.is_empty()) {
        values.insert(CUSTOM_MODS_KEY.to_owned(), mods);
    }
    values
}

fn value_diff(key: &str, base: Option<&str>, target: Option<&str>) -> Option<ConfigInputDiff> {
    if base == target {
        return None;
    }
    Some(ConfigInputDiff {
        key: key.to_owned(),
        kind: DiffKind::of(base.is_some(), target.is_some())?,
        base_value: base.map(str::to_owned),
        target_value: target.map(str::to_owned),
    })
}

/// Compares character choices, then the options of the active config sets by name.
pub(super) fn config_diffs(base: &BuildDocument, target: &BuildDocument) -> Vec<ConfigInputDiff> {
    let choices = character_choices(&base.meta)
        .into_iter()
        .zip(character_choices(&target.meta))
        .filter_map(|((key, a), (_, b))| value_diff(key, a, b));
    let base_values = config_values(base);
    let target_values = config_values(target);
    let keys: BTreeSet<&String> = base_values.keys().chain(target_values.keys()).collect();
    let options = keys.into_iter().filter_map(|key| {
        value_diff(
            key,
            base_values.get(key).map(String::as_str),
            target_values.get(key).map(String::as_str),
        )
    });
    choices.chain(options).collect()
}

/// Maps `-0.0` to `+0.0` so that zero values serialize and compare the same.
fn normalize_zero(value: f64) -> f64 {
    // IEEE 754 addition gives `+0.0` for `-0.0 + 0.0`.
    value + 0.0
}

/// Returns the change from `base_value` to `target_value`. `None` when a value is not finite or
/// the values are equal.
#[must_use]
pub fn stat_delta(key: &str, base_value: f64, target_value: f64) -> Option<StatDelta> {
    if !base_value.is_finite() || !target_value.is_finite() {
        return None;
    }
    let delta = normalize_zero(target_value - base_value);
    if delta == 0.0 || !delta.is_finite() {
        return None;
    }
    let ratio = delta / base_value;
    let relative_delta = (base_value > 0.0 && ratio.is_finite()).then(|| normalize_zero(ratio));
    Some(StatDelta {
        key: key.to_owned(),
        base_value: normalize_zero(base_value),
        target_value: normalize_zero(target_value),
        delta,
        relative_delta,
    })
}

/// Compares two stat maps by name. A stat missing on one side is 0 there.
pub(super) fn stat_deltas(
    base: &BTreeMap<String, f64>,
    target: &BTreeMap<String, f64>,
) -> Vec<StatDelta> {
    let keys: BTreeSet<&String> = base.keys().chain(target.keys()).collect();
    keys.into_iter()
        .filter_map(|key| {
            stat_delta(
                key,
                base.get(key).copied().unwrap_or(0.0),
                target.get(key).copied().unwrap_or(0.0),
            )
        })
        .collect()
}
