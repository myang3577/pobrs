//! Buff effects of minions (`doActorMisc`).

use pob_core::mod_db::EvalConfig;

use super::combat_buffs;
use super::enemy::{self, modifiers};
use crate::calc::setup::Env;

/// Applies the buff effects of a minion.
pub(in crate::calc) fn apply_minion_effects(env: &mut Env) {
    if env.mode.combat() {
        super::apply_fortification(env);
    }
    super::apply_onslaught(env);
    super::apply_unholy_might(env);
    combat_buffs::apply(env);
    super::apply_rage(env);
    modifiers::add_enemy_modifiers(env);
    // `CalcPerform.lua:794` runs for the player and again for the minion, so the minion fights an
    // enemy with two Fully Broken Armor effects.
    enemy::apply_armor_break(env, &EvalConfig::default());
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

    use super::{apply_minion_effects, enemy};
    use crate::calc::setup::Env;

    #[test]
    fn might_gives_minions_chaos_damage() -> Result<(), serde_json::Error> {
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        env.is_minion = true;
        env.db.add_list(&[
            Mod::flag("Condition:ChaoticMight"),
            Mod::flag("Condition:UnholyMight"),
        ]);
        apply_minion_effects(&mut env);
        let cfg = EvalConfig::default();
        let gain = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
        assert_eq!(gain("PhysicalDamageGainAsChaos"), 30.0);
        assert_eq!(gain("DamageGainAsChaos"), 30.0);
        Ok(())
    }

    #[test]
    fn fully_broken_armor_counts_for_the_player_and_for_the_minion() -> Result<(), serde_json::Error>
    {
        // `CalcPerform.lua:794`: 25% for the player, and 25% x (1 + 20%) for the minion.
        let constants = pob_fixtures::poe2_constants()?;
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        env.enemy_db.state.set_condition("ArmourFullyBroken", true);
        enemy::apply_armor_break(&mut env, &EvalConfig::default());
        let mut minion = Env {
            enemy_db: env.enemy_db,
            is_minion: true,
            ..Env::new(&constants, &parser)
        };
        minion
            .db
            .add_mod(Mod::number("FullyBrokenArmourEffect", ModType::Inc, 20.0));
        apply_minion_effects(&mut minion);
        let hit = EvalConfig {
            flags: ModFlags::HIT,
            ..EvalConfig::default()
        };
        assert_eq!(
            minion
                .enemy_db
                .sum(ModType::Inc, &["PhysicalDamageTaken"], &hit),
            55.0
        );
        Ok(())
    }
}
