//! Hit damage of the main skill.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::modlib::modifier;
use super::super::setup::Env;
use super::super::weapon::DAMAGE_TYPES;
use super::skill::MainSkill;

const ELEMENTAL: [&str; 3] = ["Lightning", "Cold", "Fire"];

fn type_keyword(kind: &str) -> KeywordFlags {
    match kind {
        "Physical" => KeywordFlags::PHYSICAL,
        "Lightning" => KeywordFlags::LIGHTNING,
        "Cold" => KeywordFlags::COLD,
        "Fire" => KeywordFlags::FIRE,
        _ => KeywordFlags::CHAOS,
    }
}

/// Spell base damage from the skill stat set at the gem level (`spell_minimum_base_*_damage`).
fn spell_base(skill: &MainSkill<'_>, kind: &str) -> (f64, f64) {
    let Some(set) = skill.skill.stat_sets.first() else {
        return (0.0, 0.0);
    };
    let Some(level) = set.levels.iter().find(|l| l.level == skill.gem_level) else {
        return (0.0, 0.0);
    };
    let value = |prefix: &str| {
        let key = format!("{prefix}_{}_damage", kind.to_lowercase());
        set.stat_keys
            .iter()
            .position(|k| *k == key)
            .and_then(|i| level.values.get(i))
            .copied()
            .unwrap_or(0.0)
    };
    (value("spell_minimum_base"), value("spell_maximum_base"))
}

fn base_range(skill: &MainSkill<'_>, kind: &str, index: usize) -> (f64, f64) {
    if skill.is_attack() {
        let scale = skill.level.and_then(|l| l.base_multiplier).unwrap_or(1.0);
        let (min, max) = skill
            .weapon
            .as_ref()
            .map_or((0.0, 0.0), |w| w.damage[index]);
        (min * scale, max * scale)
    } else {
        spell_base(skill, kind)
    }
}

/// Average damage of one hit, including critical strikes. Zero for skills without damage.
pub(super) fn average_hit(env: &Env<'_>, skill: &MainSkill<'_>, crit: f64, crit_mult: f64) -> f64 {
    let base_cfg = skill.config();
    let mut total = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let cfg = EvalConfig {
            keyword_flags: base_cfg.keyword_flags | type_keyword(kind),
            ..base_cfg.clone()
        };
        let (min, max) = base_range(skill, kind, index);
        let added_min = env.db.sum(ModType::Base, &[&format!("{kind}Min")], &cfg);
        let added_max = env.db.sum(ModType::Base, &[&format!("{kind}Max")], &cfg);
        let scale = skill
            .level
            .and_then(|l| l.damage_effectiveness)
            .unwrap_or(1.0);
        let average = f64::midpoint(min, max) + f64::midpoint(added_min, added_max) * scale;
        let mut names = vec!["Damage".to_owned(), format!("{kind}Damage")];
        if ELEMENTAL.contains(kind) {
            names.push("ElementalDamage".to_owned());
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        total += average * modifier(&env.db, &cfg, &names);
    }
    total * (1.0 + crit.min(100.0) / 100.0 * (crit_mult - 1.0))
}
