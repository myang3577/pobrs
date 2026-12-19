//! The number of summoned totems (`CalcPerform.lua:1410-1415`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::enabled_skills;
use crate::calc::offense::skill::MainSkill;
use crate::calc::setup::Env;

const LIMIT: &str = "ActiveTotemLimit";
const SUMMONED: &str = "TotemsSummoned";

/// The `ActiveTotemLimit` and `TotemsSummoned` outputs, set when any active skill summons a
/// totem (`CalcPerform.lua:1410`). The limit is the one of the main skill. `None` without a
/// totem skill.
pub(in crate::calc) fn totems_summoned(env: &Env<'_>) -> Option<(f64, f64)> {
    if !has_totem_skill(env) {
        return None;
    }
    MainSkill::resolve(env).map(|main| summoned_by(env, &main))
}

fn has_totem_skill(env: &Env<'_>) -> bool {
    enabled_skills(env).any(|(skill, _)| skill.has_flag("totem"))
}

/// The totem limit of `skill`, and the number of summoned totems.
fn summoned_by(env: &Env<'_>, skill: &MainSkill<'_>) -> (f64, f64) {
    let limit = skill.mod_db(env).sum(
        ModType::Base,
        &[LIMIT, "ActiveBallistaLimit"],
        &skill.config(),
    );
    (limit, configured_totems(env).unwrap_or(limit))
}

/// The number of summoned totems that the config sets.
pub(in crate::calc::offense) fn configured_totems(env: &Env<'_>) -> Option<f64> {
    env.db
        .override_val(&[SUMMONED], &EvalConfig::default())?
        .as_number()
}

/// Totem counts of the Full DPS pass. Upstream runs `perform` for each skill of Full DPS, as the
/// main skill, on one environment (`Calcs.lua:180-181`). So the player has the totems of that
/// skill, and the enemy keeps the highest number so far.
pub(in crate::calc::offense) struct FullDpsTotems {
    /// Values of the main skill: the player limit and number, and the enemy multiplier.
    saved: [Option<f64>; 3],
    /// Highest number of summoned totems of the skills so far.
    enemy: f64,
}

impl FullDpsTotems {
    /// `None` without a totem skill.
    pub(in crate::calc::offense) fn new(env: &Env<'_>) -> Option<Self> {
        has_totem_skill(env).then(|| Self {
            saved: [
                env.db.state.stats.get(LIMIT).copied(),
                env.db.state.stats.get(SUMMONED).copied(),
                env.enemy_db.state.multipliers.get(SUMMONED).copied(),
            ],
            enemy: 0.0,
        })
    }

    /// Gives the player and the enemy the totems of `skill`.
    pub(in crate::calc::offense) fn apply(&mut self, env: &mut Env<'_>, skill: &MainSkill<'_>) {
        let (limit, summoned) = summoned_by(env, skill);
        self.enemy = self.enemy.max(summoned);
        env.db.state.set_stat(LIMIT, limit);
        env.db.state.set_stat(SUMMONED, summoned);
        env.enemy_db.state.set_multiplier(SUMMONED, self.enemy);
    }

    /// Gives the player and the enemy the totems of the main skill again.
    pub(in crate::calc::offense) fn restore(self, env: &mut Env<'_>) {
        let [limit, summoned, enemy] = self.saved;
        let stats = &mut env.db.state.stats;
        for (name, value) in [(LIMIT, limit), (SUMMONED, summoned)] {
            match value {
                Some(value) => stats.insert(name.to_owned(), value),
                None => stats.remove(name),
            };
        }
        let multipliers = &mut env.enemy_db.state.multipliers;
        match enemy {
            Some(value) => multipliers.insert(SUMMONED.to_owned(), value),
            None => multipliers.remove(SUMMONED),
        };
    }
}
