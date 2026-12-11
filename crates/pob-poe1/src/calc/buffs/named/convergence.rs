//! Convergence grants more elemental damage (`CalcPerform.lua:781-783`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::has_condition;
use crate::calc::setup::Env;

pub(super) fn apply(env: &mut Env<'_>, cfg: &EvalConfig) {
    if env.db.flag(&["Convergence"], cfg) || has_condition(env, "Convergence") {
        let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], cfg) / 100.0;
        env.db.add_mod(
            Mod::number("ElementalDamage", ModType::More, (30.0 * effect).floor())
                .with_source("Convergence"),
        );
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

    use super::super::apply_named_buffs;
    use crate::calc::output::Poe1CalcOutput;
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
        apply_named_buffs(&mut env, &mut Poe1CalcOutput::default());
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
