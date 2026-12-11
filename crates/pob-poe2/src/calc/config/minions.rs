//! Config options and buff effects of minions (`ConfigOptions.lua` and `doActorMisc`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::{ConfigView, enemy, enemy_modifiers, has_condition};
use crate::calc::setup::Env;

/// Options that set conditions of the minions.
const CONDITIONS: [(&str, &[&str]); 7] = [
    ("minionsConditionFullLife", &["FullLife"]),
    ("minionsConditionFullEnergyShield", &["FullEnergyShield"]),
    (
        "minionsConditionLeechingEnergyShield",
        &["LeechingEnergyShield", "Leeching"],
    ),
    ("minionBuffOnslaught", &["Onslaught"]),
    ("minionbuffUnholyMight", &["UnholyMight"]),
    ("minionbuffChaoticMight", &["ChaoticMight"]),
    ("conditionOnConsecratedGround", &["OnConsecratedGround"]),
];

/// Condition modifiers that the config options give to the minions.
pub(in crate::calc) fn minion_conditions(config: &ConfigView) -> Vec<Mod> {
    CONDITIONS
        .iter()
        .filter(|(option, _)| config.flag(option) == Some(true))
        .flat_map(|(_, conditions)| *conditions)
        .map(|condition| Mod::flag(&format!("Condition:{condition}")).with_source("Config"))
        .collect()
}

/// Applies the buff effects of a minion.
pub(in crate::calc) fn apply_minion_effects(env: &mut Env) {
    super::apply_onslaught(env);
    super::apply_unholy_might(env);
    apply_chaotic_might(env);
    super::apply_rage(env);
    enemy_modifiers::add_enemy_modifiers(env);
    // `CalcPerform.lua:794` runs for the player and again for the minion, so the minion fights an
    // enemy with two Fully Broken Armour effects.
    enemy::apply_armour_break(env, &EvalConfig::default());
}

fn apply_chaotic_might(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !has_condition(env, "ChaoticMight", &cfg) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    env.db.add_mod(
        Mod::number(
            "PhysicalDamageGainAsChaos",
            ModType::Base,
            (30.0 * effect).floor(),
        )
        .with_source("Chaotic Might"),
    );
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

    use super::{ConfigView, apply_minion_effects, enemy, minion_conditions};
    use crate::calc::setup::Env;

    #[test]
    fn might_options_give_minions_chaos_damage() -> Result<(), serde_json::Error> {
        let mut config = ConfigView::default();
        config.bools.insert("minionbuffChaoticMight".into(), true);
        config.bools.insert("minionbuffUnholyMight".into(), true);
        config.bools.insert("minionBuffOnslaught".into(), false);
        let mut env = Env::new(&pob_fixtures::poe2_constants()?);
        env.is_minion = true;
        env.db.add_list(&minion_conditions(&config));
        apply_minion_effects(&mut env);
        let cfg = EvalConfig::default();
        let gain = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
        assert_eq!(gain("PhysicalDamageGainAsChaos"), 30.0);
        assert_eq!(gain("DamageGainAsChaos"), 30.0);
        assert_eq!(env.db.sum(ModType::Inc, &["MovementSpeed"], &cfg), 0.0);
        Ok(())
    }

    #[test]
    fn fully_broken_armour_counts_for_the_player_and_for_the_minion()
    -> Result<(), serde_json::Error> {
        // `CalcPerform.lua:794`: 25% for the player, and 25% x (1 + 20%) for the minion.
        let constants = pob_fixtures::poe2_constants()?;
        let mut env = Env::new(&constants);
        env.enemy_db.state.set_condition("ArmourFullyBroken", true);
        enemy::apply_armour_break(&mut env, &EvalConfig::default());
        let mut minion = Env {
            enemy_db: env.enemy_db,
            is_minion: true,
            ..Env::new(&constants)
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
