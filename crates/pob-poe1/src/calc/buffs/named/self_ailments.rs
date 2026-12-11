//! Chill, shock, and scorch of the actor (`doActorMisc`, `CalcPerform.lua:884-918`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::has_condition;
use crate::calc::modlib::modifier;
use crate::calc::setup::Env;

/// An ailment, with the condition of an actor that has it. The flag `name` also gives it.
struct SelfAilment {
    name: &'static str,
    condition: &'static str,
    max: f64,
}

const AILMENTS: [SelfAilment; 3] = [
    SelfAilment {
        name: "Chill",
        condition: "Chilled",
        max: 30.0,
    },
    SelfAilment {
        name: "Shock",
        condition: "Shocked",
        max: 50.0,
    },
    SelfAilment {
        name: "Scorch",
        condition: "Scorched",
        max: 30.0,
    },
];

impl SelfAilment {
    /// Chance in percent to avoid the ailment.
    fn avoid_chance(&self, env: &Env<'_>) -> f64 {
        let cfg = EvalConfig::default();
        let immune = format!("{}Immune", self.name);
        if env.db.flag(&[&immune, "ElementalAilmentImmune"], &cfg) {
            return 100.0;
        }
        let sum = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
        let own = format!("Avoid{}", self.name);
        let mut chance = sum(&[&own, "AvoidAilments", "AvoidElementalAilments"]);
        if self.name != "Shock" && env.db.flag(&["ShockAvoidAppliesToElementalAilments"], &cfg) {
            chance += sum(&["AvoidShock"]);
        }
        if env
            .db
            .flag(&["SpellSuppressionAppliesToAilmentAvoidance"], &cfg)
        {
            chance += sum(&["SpellSuppressionChance"]) / 2.0;
        }
        chance.min(100.0).floor()
    }

    /// Effect of the ailment in percent. An ailment without a configured effect has none.
    fn effect(&self, env: &Env<'_>) -> f64 {
        if self.avoid_chance(env) >= 100.0 {
            return 0.0;
        }
        let cfg = EvalConfig::default();
        let replaced = |name: String| {
            env.db
                .override_val(&[&name], &cfg)
                .and_then(|value| value.as_number())
        };
        let base = format!("Self{}Override", self.name);
        let value = replaced(format!("{}Val", self.name)).unwrap_or(0.0);
        let value = env.db.sum(ModType::Base, &[&base], &cfg).max(value);
        let scale = modifier(&env.db, &cfg, &[&format!("Self{}Effect", self.name)]);
        let max = replaced(format!("{}Max", self.name)).unwrap_or(self.max);
        (value * scale).floor().max(0.0).min(max)
    }

    fn mods(&self, env: &Env<'_>) -> Vec<Mod> {
        let has_flag = env.db.flag(&[self.name], &EvalConfig::default());
        if !has_flag && !has_condition(env, self.condition) {
            return Vec::new();
        }
        let effect = self.effect(env);
        match self.name {
            "Chill" => {
                let global = EvalConfig::default();
                let sign = if env.db.flag(&["SelfChillEffectIsReversed"], &global) {
                    -1.0
                } else {
                    1.0
                };
                let mut mods = vec![Mod::number("ActionSpeed", ModType::Inc, -effect * sign)];
                if env.db.flag(&["SkitterbotBonechill"], &global) {
                    mods.push(Mod::number("ColdDamageTaken", ModType::Inc, effect * sign));
                }
                mods
            }
            "Shock" => vec![Mod::number("DamageTaken", ModType::Inc, effect)],
            _ => vec![Mod::number("ElementalResist", ModType::Base, -effect)],
        }
    }
}

pub(super) fn apply(env: &mut Env<'_>) {
    for ailment in &AILMENTS {
        for m in ailment.mods(env) {
            env.db.add_mod(m.with_source(ailment.name));
        }
    }
}
