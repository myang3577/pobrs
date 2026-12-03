//! Totem limit, placement, and modifier outputs of the main skill (`CalcOffence.lua:1918`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

use super::SkillSetup;
use crate::calc::buffs::{merge_mod, scale_in};

/// `calcLib.mod` of one stat: increased and more modifiers as one factor.
fn stat_factor(db: &dyn ModStore, cfg: &EvalConfig, stat: &str) -> f64 {
    let inc = db.sum(ModType::Inc, &[stat], cfg);
    db.more(&[stat], cfg) * (1.0 + inc / 100.0)
}

/// Active totem limit of the skill.
pub(in crate::calc) fn active_limit(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let names = ["ActiveTotemLimit", "ActiveBallistaLimit"];
    match db.override_val(&names, cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &names, cfg),
    }
}

/// Number of summoned totems. The configuration input overrides the totem limit.
pub(in crate::calc) fn summoned(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    env.config
        .number("TotemsSummoned")
        .unwrap_or_else(|| active_limit(db, cfg))
}

/// Number of summoned totems of a totem skill, or `None` for any other skill.
pub(in crate::calc) fn active_count(
    env: &Env,
    setup: &SkillSetup,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    setup
        .skill_flags
        .contains("totem")
        .then(|| summoned(env, db, cfg))
}

/// Sets the `TotemsSummoned` stat of a totem skill, which `per Summoned Totem` mods read.
/// Returns whether the skill is a totem skill.
pub(in crate::calc) fn publish_summoned(
    env: &Env,
    setup: &SkillSetup,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
) -> bool {
    let is_totem = setup.skill_flags.contains("totem");
    if is_totem {
        let summoned = summoned(env, db, cfg);
        db.state.set_stat("TotemsSummoned", summoned);
    }
    is_totem
}

/// Writes the totem outputs of a totem skill.
pub(in crate::calc) fn record(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut CalcOutput,
) {
    let base_time = db.sum(ModType::Base, &["TotemPlacementTime"], cfg);
    let speed = if base_time > 0.0 {
        stat_factor(db, cfg, "TotemPlacementSpeed") / base_time
            * out.number("ActionSpeedMod").unwrap_or(1.0)
    } else {
        0.0
    };
    out.set("TotemPlacementSpeed", speed);
    if speed > 0.0 {
        out.set("TotemPlacementTime", 1.0 / speed);
    }
    out.set("ActiveTotemLimit", active_limit(db, cfg));
    out.set("TotemsSummoned", summoned(env, db, cfg));
    out.set("TotemLifeMod", stat_factor(db, cfg, "TotemLife"));
    for (key, stat) in [
        ("TotemEnergyShield", "TotemEnergyShield"),
        ("TotemBlockChance", "TotemBlockChance"),
        ("TotemArmour", "TotemArmour"),
    ] {
        out.set(key, db.sum(ModType::Base, &[stat], cfg));
    }
    let action_speed = 1.0
        + env
            .db
            .sum(ModType::Inc, &["TotemActionSpeed"], &EvalConfig::default())
            / 100.0;
    out.set("TotemActionSpeed", action_speed);
}

/// Scale of the totem copy of an aura: `AuraEffect`, `BuffEffect`, `AuraBuffEffect`, and
/// `Magnitude` of the skill, but not the effects on self (`CalcPerform.lua:2358-2361`).
fn aura_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let names = ["AuraEffect", "BuffEffect", "AuraBuffEffect"];
    let inc = skill_db.sum(ModType::Inc, &names, cfg);
    let scale =
        (1.0 + inc / 100.0) * skill_db.more(&names, cfg) * stat_factor(skill_db, cfg, "Magnitude");
    scale.max(0.0)
}

/// Adds the totem copy of an aura modifier to the merged totem buff of the aura
/// (`CalcPerform.lua:2366-2381`). The copy is the scaled defences and resistances of the aura,
/// renamed with the `Totem` prefix. The merge keeps the highest value of each modifier.
pub(in crate::calc) fn merge_totem_aura(
    player_db: &ModDB<'_>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    modifier: &Mod,
    dest: &mut Vec<Mod>,
) {
    let is_defence = matches!(
        modifier.name.as_str(),
        "EnergyShield" | "Armour" | "Evasion"
    ) || modifier.name.ends_with("Resist")
        || modifier.name.ends_with("ResistMax");
    if !is_defence {
        return;
    }
    let mut copy = scale_in(player_db, modifier.clone(), aura_scale(skill_db, cfg));
    copy.name = format!("Totem{}", modifier.name);
    merge_mod(dest, copy);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Merged totem copies of the given auras, as skills with the given modifiers cast them.
    fn totem_copies(skill_mods: &[Mod], auras: &[Mod]) -> Vec<Mod> {
        let player_db = ModDB::new();
        let mut skill_db = ModDB::with_parent(&player_db);
        skill_db.add_list(skill_mods);
        let mut dest = Vec::new();
        for aura in auras {
            merge_totem_aura(
                &player_db,
                &skill_db,
                &EvalConfig::default(),
                aura,
                &mut dest,
            );
        }
        dest
    }

    fn number(m: &Mod) -> f64 {
        match m.value {
            ModValue::Number(n) => n,
            _ => f64::NAN,
        }
    }

    #[test]
    fn totem_copy_scales_by_aura_effect_but_not_effect_on_self() {
        let aura = Mod::number("FireResist", ModType::Base, 20.0);
        let skill = [
            Mod::number("AuraEffect", ModType::Inc, 50.0),
            Mod::number("AuraEffectOnSelf", ModType::Inc, 100.0),
            Mod::number("BuffEffectOnSelf", ModType::Inc, 100.0),
            Mod::number("SkillAuraEffectOnSelf", ModType::Inc, 100.0),
        ];
        let copies = totem_copies(&skill, &[aura]);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].name, "TotemFireResist");
        assert_eq!(number(&copies[0]), 30.0);
    }

    #[test]
    fn totem_copy_scales_by_magnitude_and_ignores_other_modifiers() {
        let skill = [Mod::number("Magnitude", ModType::Inc, 100.0)];
        let auras = [
            Mod::number("Armour", ModType::Base, 10.0),
            Mod::number("Life", ModType::Base, 10.0),
        ];
        let copies = totem_copies(&skill, &auras);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].name, "TotemArmour");
        assert_eq!(number(&copies[0]), 20.0);
    }

    #[test]
    fn duplicate_totem_auras_merge_to_the_highest_value() {
        let auras = [
            Mod::number("ColdResist", ModType::Base, 20.0),
            Mod::number("ColdResist", ModType::Base, 35.0),
            Mod::number("ColdResist", ModType::Base, 10.0),
        ];
        let copies = totem_copies(&[], &auras);
        assert_eq!(copies.len(), 1);
        assert_eq!(number(&copies[0]), 35.0);
    }
}
