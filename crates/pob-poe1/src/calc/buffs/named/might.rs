//! Buffs that only change damage and speed (`CalcPerform.lua:760-811`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use super::has_condition;
use crate::calc::setup::Env;

fn is_active(env: &Env<'_>, name: &str) -> bool {
    env.db.flag(&[name], &EvalConfig::default()) || has_condition(env, name)
}

/// Adds the modifiers of the active buffs, scaled by the effect of buffs on the actor.
pub(super) fn apply(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    let whole = |value: f64| (value * effect).floor();
    let mut mods = Vec::new();
    if is_active(env, "UnholyMight") {
        let source = "Unholy Might";
        let penetration = env
            .db
            .sum(ModType::Base, &["UnholyMightAlsoChaosPenetration"], &cfg);
        mods.extend([
            Mod::number("PhysicalDamageConvertToChaos", ModType::Base, whole(100.0))
                .with_source(source),
            Mod::flag("Condition:CanWither").with_source(source),
            Mod::number("ChaosPenetration", ModType::Base, penetration * effect)
                .with_source(source),
        ]);
    }
    if is_active(env, "ChaoticMight") {
        mods.push(
            Mod::number("PhysicalDamageGainAsChaos", ModType::Base, whole(30.0))
                .with_source("Chaotic Might"),
        );
    }
    if is_active(env, "Convergence") {
        mods.push(
            Mod::number("ElementalDamage", ModType::More, whole(30.0)).with_source("Convergence"),
        );
    }
    if is_active(env, "Adrenaline") {
        let number = |name: &str, kind: ModType, value: f64| {
            Mod::number(name, kind, whole(value)).with_source("Adrenaline")
        };
        mods.extend([
            number("Damage", ModType::Inc, 100.0),
            number("Speed", ModType::Inc, 25.0).with_flags(ModFlags::ATTACK),
            number("Speed", ModType::Inc, 25.0).with_flags(ModFlags::CAST),
            number("MovementSpeed", ModType::Inc, 25.0),
            number("PhysicalDamageReduction", ModType::Base, 10.0),
        ]);
    }
    env.db.add_list(&mods);
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

    use super::apply;
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn the_effect_of_buffs_scales_might_and_adrenaline() -> Result<(), Box<dyn std::error::Error>> {
        let inputs = empty_inputs()?;
        let mut env = inputs.env()?;
        for name in ["UnholyMight", "ChaoticMight", "Convergence", "Adrenaline"] {
            env.db.state.set_condition(name, true);
        }
        env.db
            .add_mod(Mod::number("BuffEffectOnSelf", ModType::Inc, 10.0));
        apply(&mut env);
        let cfg = EvalConfig::default();
        let base = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
        assert_eq!(base("PhysicalDamageConvertToChaos"), 110.0);
        assert_eq!(base("PhysicalDamageGainAsChaos"), 33.0);
        assert_eq!(base("PhysicalDamageReduction"), 11.0);
        assert_eq!(env.db.sum(ModType::Inc, &["Damage"], &cfg), 110.0);
        assert!((env.db.more(&["ElementalDamage"], &cfg) - 1.33).abs() < 1e-9);
        Ok(())
    }
}
