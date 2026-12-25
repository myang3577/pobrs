//! Skills that inflict Withered (`CalcPerform.lua:2652-2655`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType, ModValue};

use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::skill::minions::minion_modifiers;

const CAN_WITHER: &str = "Condition:CanWither";

/// Increased damage over time that one Withered stack of minions gives.
const BASE_EFFECT: f64 = 5.0;

/// Strongest Withered stacks from any source and from the player's skills.
#[derive(Default)]
pub(super) struct Effects {
    all: Option<f64>,
    player: Option<f64>,
}

pub(in crate::calc) fn apply_debuff(env: &mut Env, cfg: &EvalConfig) {
    let stacks = env
        .enemy_db
        .get_multiplier("WitheredStack", cfg)
        .clamp(0.0, 10.0);
    if stacks <= 0.0 {
        return;
    }
    let Some(per_stack) = env.db.max_val(&["WitherEffectStack"], cfg) else {
        return;
    };
    env.enemy_db.add_mod(
        Mod::number("DamageTakenOverTime", ModType::Inc, per_stack * stacks)
            .with_source("Withered"),
    );
    if let Some(per_stack) = env.db.max_val(&["WitherPlayerEffectStack"], cfg) {
        let player_limit = match env.enemy_db.override_val(&["WitheredStacksFromYou"], cfg) {
            Some(ModValue::Number(limit)) => limit.max(0.0),
            _ => 10.0,
        };
        let bonus = per_stack * stacks.min(player_limit);
        for (flag, stat) in [
            ("WitheredAddsChaosHitDamageTaken", "ChaosDamageTaken"),
            ("WitheredAddsFireHitDamageTaken", "FireDamageTaken"),
        ] {
            if env.db.flag(&[flag], cfg) {
                env.enemy_db.add_mod(
                    Mod::number(stat, ModType::Inc, bonus)
                        .with_flags(ModFlags::HIT)
                        .with_source("Withered"),
                );
            }
        }
    }
}

impl Effects {
    pub(super) fn record(
        &mut self,
        env: &Env,
        minion_id: Option<&str>,
        setup: &SkillSetup,
        skill_db: &ModDB<'_>,
        skill_cfg: &EvalConfig,
    ) {
        if let Some(effect) = effect(env, minion_id, setup, skill_db, skill_cfg) {
            self.all = Some(self.all.map_or(effect, |current| current.max(effect)));
            if minion_id.is_none() {
                self.player = Some(self.player.map_or(effect, |current| current.max(effect)));
            }
        }
    }

    pub(super) fn apply(self, env: &mut Env) {
        if let Some(effect) = self.all {
            env.db.add_list(&[
                Mod::number("WitherEffectStack", ModType::Max, effect).with_source("Withered"),
                Mod::flag(CAN_WITHER).with_source("Withered"),
            ]);
        }
        if let Some(effect) = self.player {
            env.db.add_mod(
                Mod::number("WitherPlayerEffectStack", ModType::Max, effect)
                    .with_source("Withered"),
            );
        }
    }
}

/// Effect of one Withered stack of a skill that summons the minion `minion_id`, if any. `None` when
/// the skill cannot inflict Withered.
fn effect(
    env: &Env,
    minion_id: Option<&str>,
    setup: &SkillSetup,
    skill_db: &ModDB<'_>,
    skill_cfg: &EvalConfig,
) -> Option<f64> {
    let cfg = EvalConfig::default();
    let minion_withers = || {
        minion_id.is_some_and(|id| {
            minion_modifiers(env, id, setup, skill_cfg)
                .iter()
                .any(|modifier| modifier.name == CAN_WITHER)
        })
    };
    if !skill_db.flag(&[CAN_WITHER], &cfg) && !minion_withers() {
        return None;
    }
    if minion_id.is_some() {
        return Some(BASE_EFFECT);
    }
    let increased = env.db.sum(ModType::Inc, &["WitherEffect"], &cfg);
    Some((BASE_EFFECT * (1.0 + increased / 100.0)).floor())
}

#[cfg(test)]
mod tests {
    use super::{Effects, Env, EvalConfig, Mod, ModFlags, ModStore, ModType, apply_debuff};
    use crate::calc::tests::constants;

    fn eval_wither(
        flag: &str,
        total: f64,
        player_limit: Option<f64>,
    ) -> Result<(f64, f64, f64), String> {
        let constants = constants()?;
        let cfg = EvalConfig::default();
        let hit_cfg = EvalConfig {
            flags: ModFlags::HIT,
            ..EvalConfig::default()
        };
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        env.db.add_mod(Mod::flag(flag));
        Effects {
            all: Some(6.0),
            player: Some(6.0),
        }
        .apply(&mut env);
        env.enemy_db.state.set_multiplier("WitheredStack", total);
        if let Some(limit) = player_limit {
            env.enemy_db.add_mod(Mod::number(
                "WitheredStacksFromYou",
                ModType::Override,
                limit,
            ));
        }
        apply_debuff(&mut env, &cfg);
        Ok((
            env.enemy_db
                .sum(ModType::Inc, &["ChaosDamageTaken"], &hit_cfg),
            env.enemy_db
                .sum(ModType::Inc, &["FireDamageTaken"], &hit_cfg),
            env.enemy_db
                .sum(ModType::Inc, &["DamageTakenOverTime"], &cfg),
        ))
    }

    #[test]
    fn player_stack_override_limits_only_the_chaos_hit_bonus() -> Result<(), String> {
        for (total, player_limit, bonus) in [(10.0, 4.0, 24.0), (1.0, 4.0, 6.0), (10.0, 0.0, 0.0)] {
            let (chaos_hit, fire_hit, dot) =
                eval_wither("WitheredAddsChaosHitDamageTaken", total, Some(player_limit))?;
            assert!((chaos_hit - bonus).abs() < f64::EPSILON);
            assert_eq!(fire_hit, 0.0);
            assert!((dot - total * 6.0).abs() < f64::EPSILON);
        }
        Ok(())
    }

    #[test]
    fn blackflame_adds_fire_hit_damage_taken_without_affecting_chaos_hits() -> Result<(), String> {
        let (chaos_hit, fire_hit, dot) = eval_wither("WitheredAddsFireHitDamageTaken", 10.0, None)?;
        assert_eq!(chaos_hit, 0.0);
        assert_eq!(fire_hit, 60.0);
        assert_eq!(dot, 60.0);
        Ok(())
    }
}
