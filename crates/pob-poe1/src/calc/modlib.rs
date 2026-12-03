//! Helpers over `ModStore` queries (`calcLib` in `Modules/CalcTools.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};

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

/// Scales a modifier value by an effect multiplier (`ModList:ScaleAddMod`). Whole values stay
/// whole.
pub(super) fn scale_value(value: f64, scale: f64) -> f64 {
    if (scale - 1.0).abs() < f64::EPSILON {
        value
    } else if value.fract() == 0.0 {
        (round(value * scale * 100.0) / 100.0).trunc()
    } else {
        value * scale
    }
}

/// Scales a modifier's numeric value by `scale` unless tagged `Unscalable`.
pub(super) fn scale_mod_in_place(m: &mut Mod, scale: f64) {
    if !m.tags.iter().any(|t| matches!(t, ModTag::Unscalable))
        && let ModValue::Number(value) = m.value
    {
        m.value = ModValue::Number(scale_value(value, scale));
    }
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

/// Returns `true` when `SkillData` carries a truthy `key` entry in `skill_db`.
pub(super) fn skill_data_flag(skill_db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> bool {
    skill_db.list(&["SkillData"], cfg).iter().any(|v| match v {
        ModValue::ListEntry(entry) => {
            matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key)
                && entry.get("value").is_some_and(ModValue::is_truthy)
        }
        _ => false,
    })
}

/// Returns the last numeric `SkillData` entry matching `key` in `skill_db`.
pub(super) fn skill_data_num(skill_db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> Option<f64> {
    skill_db
        .list(&["SkillData"], cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => {
                matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key)
                    .then(|| entry.get("value").and_then(ModValue::as_number))
                    .flatten()
            }
            _ => None,
        })
        .next_back()
}
