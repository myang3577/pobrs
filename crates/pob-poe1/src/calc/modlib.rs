//! Helpers over `ModStore` queries (`calcLib` in `Modules/CalcTools.lua`).

use std::collections::BTreeMap;

use crate::mod_parser::wrap_aura_mod;

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue, SkillNameTag, StoreState,
};

/// Wraps `inner` in a `MinionModifier` list entry for the player's minions.
pub(super) fn minion_modifier(inner: Mod, source: &str) -> Mod {
    wrap_aura_mod(inner, "MinionModifier", false, Vec::new()).with_source(source)
}

/// `calcLib.mod`: `(1 + INC / 100) * MORE`.
pub(super) fn modifier(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// `calcLib.val`: base value scaled by [`modifier`]. Zero when there is no base.
pub(super) fn value(db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> f64 {
    let base = db.sum(ModType::Base, &[name], cfg);
    if base == 0.0 {
        0.0
    } else {
        base * modifier(db, cfg, &[name])
    }
}

/// Rounds half away from zero like the upstream `round`.
pub(super) fn round(value: f64) -> f64 {
    value.round()
}

/// Product of the support gem and `SupportManaMultiplier` factors, floored at four places like the
/// upstream `floor` (`Common.lua`), which adds `0.0001` before flooring.
pub(super) fn support_cost_multiplier(value: f64) -> f64 {
    (value * 10_000.0 + 0.0001).floor() / 10_000.0
}

/// Decimal places kept when a fractional value is scaled (`data.defaultHighPrecision`).
const DEFAULT_HIGH_PRECISION: i32 = 1;

/// Scales one number. A high-precision value, or a fractional one, is floored to its places.
fn scale_number(value: f64, scale: f64, places: Option<i32>) -> f64 {
    if (scale - 1.0).abs() < f64::EPSILON {
        return value;
    }
    let places = places.or_else(|| (value.fract() != 0.0).then_some(DEFAULT_HIGH_PRECISION));
    match places {
        Some(places) => {
            let power = 10_f64.powi(places);
            (value * scale * power).floor() / power
        }
        None => (round(value * scale * 100.0) / 100.0).trunc(),
    }
}

/// Scales a modifier's numeric value, and the value of the modifier that it wraps, by `scale`
/// unless tagged `Unscalable` (`ModStore:ScaleAddMod`). `state` gives the high-precision places.
pub(super) fn scale_mod_with(m: &mut Mod, scale: f64, state: &StoreState) {
    if m.tags.iter().any(|t| matches!(t, ModTag::Unscalable)) {
        return;
    }
    let places = state
        .high_precision
        .get(&m.name)
        .and_then(|by_type| by_type.get(&m.mod_type))
        .copied();
    match &mut m.value {
        ModValue::Number(value) => *value = scale_number(*value, scale, places),
        ModValue::ListEntry(entry) => {
            if !scale_keyed_value(entry, scale) {
                scale_wrapped(entry, scale, state);
            }
        }
        _ => {}
    }
}

/// Scales the entry value that `keyOfScaledMod` names, rounded to two places (`ModStore.lua:67`).
/// Returns `false` when the entry has no such key.
fn scale_keyed_value(entry: &mut BTreeMap<String, ModValue>, scale: f64) -> bool {
    if entry.contains_key("mod") {
        return false;
    }
    let Some(ModValue::Text(key)) = entry.get("keyOfScaledMod") else {
        return false;
    };
    let key = key.clone();
    if (scale - 1.0).abs() >= f64::EPSILON
        && let Some(ModValue::Number(value)) = entry.get_mut(&key)
    {
        *value = round(*value * scale * 100.0) / 100.0;
    }
    true
}

/// Scales the modifier inside a `MinionModifier`, `EnemyModifier`, or `ExtraAura` entry.
fn scale_wrapped(entry: &mut BTreeMap<String, ModValue>, scale: f64, state: &StoreState) {
    let Some(ModValue::Text(json)) = entry.get("mod") else {
        return;
    };
    let Ok(mut inner) = serde_json::from_str::<Mod>(json) else {
        return;
    };
    if !matches!(inner.value, ModValue::Number(_)) {
        return;
    }
    scale_mod_with(&mut inner, scale, state);
    if let Ok(encoded) = serde_json::to_string(&inner) {
        entry.insert("mod".to_owned(), ModValue::Text(encoded));
        entry.insert("value".to_owned(), inner.value);
    }
}

/// Scales a modifier's numeric value by `scale` unless tagged `Unscalable`.
pub(super) fn scale_mod_in_place(m: &mut Mod, scale: f64) {
    scale_mod_with(m, scale, &StoreState::default());
}

/// `calcs.hitChance`: chance of a hit with `accuracy` against `evasion`.
pub(super) fn hit_chance(evasion: f64, accuracy: f64) -> f64 {
    if accuracy <= 0.0 {
        return 5.0;
    }
    let raw = accuracy / (accuracy + (evasion.max(0.0) / 5.0).powf(0.9)) * 125.0;
    if raw.is_nan() {
        5.0
    } else {
        round(raw).clamp(5.0, 100.0)
    }
}

/// Adds the `ExtraSkillMod` entries that match the skill to its own modifier store
/// (`CalcActiveSkill.lua` "Add extra modifiers from other sources").
pub(super) fn add_extra_skill_mods(skill_db: &mut ModDB<'_>, cfg: &EvalConfig) {
    // Upstream moves `Global` effects to a buff list that only minions read
    // (`CalcActiveSkill.lua:840-880`, `CalcPerform.lua:1237-1239`).
    for m in extra_skill_mods(skill_db, cfg) {
        if !m.tags.iter().any(
            |tag| matches!(tag, ModTag::GlobalEffect { effect_type, .. } if effect_type == "Global"),
        ) {
            skill_db.add_mod(m);
        }
    }
}

/// The modifiers of the `ExtraSkillMod` lists that apply to a skill (`extraSkillModList`).
pub(super) fn extra_skill_mods(skill_db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    skill_db
        .list(&["ExtraSkillMod"], cfg)
        .iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(entry) => match entry.get("mod")? {
                ModValue::Text(json) => serde_json::from_str(json).ok(),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `ExtraSkillMod` that gives `Aspect of the Spider` its web stacks (`ConfigOptions.lua`).
pub(super) fn spider_web_stacks_mod(stacks: f64) -> Option<Mod> {
    let inner = Mod::number("Multiplier:SpiderWebApplyStack", ModType::Base, stacks);
    let entry = BTreeMap::from([
        (
            "mod".to_owned(),
            ModValue::Text(serde_json::to_string(&inner).ok()?),
        ),
        ("value".to_owned(), inner.value),
    ]);
    Some(
        Mod::new("ExtraSkillMod", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::SkillName(SkillNameTag {
                skill_names: vec!["Aspect of the Spider".to_owned()],
                neg: false,
                summon_skill: false,
                include_transfigured: false,
            }))
            .with_source("Config"),
    )
}

/// Stat name that holds a skill data value that the calculation set.
fn skill_data_stat(key: &str) -> String {
    format!("SkillData:{key}")
}

/// Sets a skill data value (`activeSkill.skillData[key] = value`). It replaces the `SkillData`
/// entries. A flag is `1` or `0`.
pub(super) fn set_skill_data(skill_db: &mut ModDB<'_>, key: &str, value: f64) {
    skill_db.state.set_stat(&skill_data_stat(key), value);
}

/// A `SkillData` modifier that sets a skill data value.
pub(super) fn skill_data(key: &str, value: f64) -> Mod {
    let entry = BTreeMap::from([
        ("key".to_owned(), ModValue::from(key)),
        ("value".to_owned(), ModValue::Number(value)),
    ]);
    Mod::new("SkillData", ModType::List, ModValue::ListEntry(entry))
}

/// Values of the `SkillData` entries for `key` in `skill_db`, in order.
fn skill_data_values(skill_db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> Vec<ModValue> {
    if let Some(&value) = skill_db.state().stats.get(&skill_data_stat(key)) {
        return vec![ModValue::Number(value)];
    }
    skill_db
        .list(&["SkillData"], cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => {
                matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key)
                    .then(|| entry.get("value").cloned().unwrap_or(ModValue::Bool(false)))
            }
            _ => None,
        })
        .collect()
}

/// Returns `true` when the last `SkillData` entry for `key` in `skill_db` is truthy.
pub(super) fn skill_data_flag(skill_db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> bool {
    skill_data_values(skill_db, cfg, key)
        .last()
        .is_some_and(|value| value.is_truthy() && value.as_number() != Some(0.0))
}

/// Returns the last numeric `SkillData` entry matching `key` in `skill_db`.
pub(super) fn skill_data_num(skill_db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> Option<f64> {
    skill_data_values(skill_db, cfg, key)
        .iter()
        .filter_map(ModValue::as_number)
        .next_back()
}

/// Returns the last text `SkillData` entry matching `key` in `skill_db`.
pub(super) fn skill_data_text(
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    key: &str,
) -> Option<String> {
    skill_data_values(skill_db, cfg, key)
        .into_iter()
        .filter_map(|value| match value {
            ModValue::Text(text) => Some(text),
            _ => None,
        })
        .next_back()
}

/// Scales the cap of a `limit_total` tag of a converted modifier (`calcLib.getConvertedModTags`).
pub(super) fn scale_limit_tag(tag: &mut ModTag, multiplier: f64) {
    let (limit, limit_total) = match tag {
        ModTag::Multiplier(t) => (&mut t.limit, t.limit_total),
        ModTag::PerStat(t) => (&mut t.limit, t.limit_total),
        ModTag::PercentStat(t) => (&mut t.limit, t.limit_total),
        _ => return,
    };
    if limit_total && let Some(cap) = limit {
        *cap *= multiplier;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn scaled(mut m: Mod, scale: f64, state: &StoreState) -> Mod {
        scale_mod_with(&mut m, scale, state);
        m
    }

    #[test]
    fn whole_values_stay_whole_and_fractions_floor_to_one_place() {
        let state = StoreState::default();
        let whole = scaled(Mod::number("A", ModType::Base, 11.0), 1.5, &state);
        assert_eq!(whole.value, ModValue::Number(16.0));
        let fraction = scaled(Mod::number("A", ModType::Base, 7.5), 1.5, &state);
        assert_eq!(fraction.value, ModValue::Number(11.2));
    }

    #[test]
    fn high_precision_modifier_floors_to_its_places() {
        let mut state = StoreState::default();
        state.set_high_precision_mod("CritChance", ModType::Base, 2);
        let crit = scaled(Mod::number("CritChance", ModType::Base, 1.0), 1.234, &state);
        assert_eq!(crit.value, ModValue::Number(1.23));
        // Without the entry, a whole value rounds to a whole value.
        let plain = scaled(
            Mod::number("CritChance", ModType::Base, 1.0),
            1.234,
            &StoreState::default(),
        );
        assert_eq!(plain.value, ModValue::Number(1.0));
    }

    #[test]
    fn wrapped_modifier_is_scaled_with_its_entry_value() {
        let inner = Mod::number("Damage", ModType::Inc, 11.0);
        let entry = BTreeMap::from([
            (
                "mod".to_owned(),
                ModValue::Text(serde_json::to_string(&inner).unwrap_or_default()),
            ),
            ("value".to_owned(), inner.value.clone()),
        ]);
        let wrapped = Mod::new("MinionModifier", ModType::List, ModValue::ListEntry(entry));
        let ModValue::ListEntry(out) = scaled(wrapped, 1.5, &StoreState::default()).value else {
            return;
        };
        assert_eq!(out.get("value"), Some(&ModValue::Number(16.0)));
        let Some(ModValue::Text(json)) = out.get("mod") else {
            return;
        };
        assert!(json.contains("16.0") || json.contains("16"), "{json}");
        assert!(!json.contains("11"), "{json}");
    }

    #[test]
    fn key_of_scaled_mod_entry_value_rounds_to_two_places() {
        let entry = BTreeMap::from([
            ("key".to_owned(), ModValue::Text("level".to_owned())),
            ("value".to_owned(), ModValue::Number(3.0)),
            (
                "keyOfScaledMod".to_owned(),
                ModValue::Text("value".to_owned()),
            ),
        ]);
        let m = Mod::new("GemProperty", ModType::List, ModValue::ListEntry(entry));
        let ModValue::ListEntry(out) = scaled(m, 1.256, &StoreState::default()).value else {
            return;
        };
        // round(3 * 1.256, 2) keeps the fraction, unlike a whole-value mod.
        assert_eq!(out.get("value"), Some(&ModValue::Number(3.77)));
        assert_eq!(out.get("key"), Some(&ModValue::Text("level".to_owned())));
    }

    #[test]
    fn support_cost_multiplier_floor_adds_the_upstream_epsilon() {
        // 1.15 * 1.2 is 1.3799999999999999 in floating point; upstream gives 1.38.
        assert_eq!(support_cost_multiplier(1.15 * 1.2), 1.38);
        assert_eq!(support_cost_multiplier(1.15 * 1.3), 1.495);
        assert_eq!(support_cost_multiplier(1.0), 1.0);
    }

    fn skill_data_mod(key: &str, value: bool) -> Mod {
        let entry = BTreeMap::from([
            ("key".to_owned(), ModValue::Text(key.to_owned())),
            ("value".to_owned(), ModValue::Bool(value)),
        ]);
        Mod::new("SkillData", ModType::List, ModValue::ListEntry(entry))
    }

    #[test]
    fn skill_data_flag_takes_the_last_entry() {
        let cfg = EvalConfig::default();
        let mut db = ModDB::new();
        db.add_mod(skill_data_mod("showAverage", true));
        assert!(skill_data_flag(&db, &cfg, "showAverage"));
        // A later `skill("showAverage", false)` base mod overrides the stat-map `true`.
        db.add_mod(skill_data_mod("showAverage", false));
        assert!(!skill_data_flag(&db, &cfg, "showAverage"));
        assert!(!skill_data_flag(&db, &cfg, "other"));
    }
}
