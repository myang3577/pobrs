//! Warcries of the player that also affect its minions (`CalcPerform.lua:2502-2531`).

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType};

use super::BuffPass;
use crate::calc::buffs::gems::buff_effect::{warcry_power, warcry_uptime};
use crate::calc::buffs::gems::minion_buffs::MinionBuff;
use crate::calc::buffs::gems::{GemEffect, GlobalEffectMeta};
use crate::calc::offence::skill::main_hand;
use crate::calc::setup::Env;

/// Highest power that Rallying Cry counts, and the power for each bonus.
const RALLYING_POWER: (f64, f64) = (30.0, 5.0);

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Number of times that a warcry modifier counts for the power of the warcry.
pub(super) fn power_bonus(player_db: &ModDB<'_>, meta: &GlobalEffectMeta) -> f64 {
    match meta.div {
        Some(div) if div > 0.0 => {
            let power = warcry_power(player_db);
            (meta.limit.map_or(power, |limit| power.min(limit)) / div).floor()
        }
        _ => 1.0,
    }
}

impl BuffPass {
    /// Gives a modifier of a warcry to the minions.
    pub(super) fn add_minion_warcry(
        &mut self,
        active: &GemEffect<'_>,
        (player_db, skill_db): (&ModDB<'_>, &ModDB<'_>),
        cfg: &EvalConfig,
        (m, meta, name): (&Mod, &GlobalEffectMeta, &str),
    ) {
        if skill_db.flag(&["CannotShareWarcryBuffs"], &EvalConfig::default()) {
            return;
        }
        let effect = power_bonus(player_db, meta) * warcry_uptime(player_db, skill_db, active, cfg);
        self.minion_buffs.push(MinionBuff {
            cfg: EvalConfig::default(),
            name: name.to_owned(),
            aura: false,
            unscalable: false,
            m: m.clone(),
            inc: skill_db.sum(ModType::Inc, &["BuffEffect"], cfg),
            more: skill_db.more(&["BuffEffect"], cfg) * effect,
        });
    }

    /// Gives the minions a share of the weapon damage of the player, for Rallying Cry.
    pub(super) fn add_rallying_damage(
        &mut self,
        env: &Env<'_>,
        active: &GemEffect<'_>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
    ) {
        let name = active.skill.name.as_str();
        if name != "Rallying Cry"
            || skill_db.flag(&["CannotShareWarcryBuffs"], &EvalConfig::default())
        {
            return;
        }
        let Some(weapon) = main_hand(env) else {
            return;
        };
        let base = |name: &str| skill_db.sum(ModType::Base, &[name], cfg);
        let (limit, per) = RALLYING_POWER;
        let bonus = (warcry_power(&env.db).min(limit) / per).floor();
        let share = (base("RallyingCryAllyDamageBonusPer5Power") * bonus).floor() / 100.0;
        let more = (1.0 + base("RallyingCryMinionDamageBonusMultiplier"))
            * warcry_uptime(&env.db, skill_db, active, cfg);
        for (kind, (min, max)) in DAMAGE_TYPES.iter().zip(weapon.damage) {
            for (bound, damage) in [("Min", min), ("Max", max)] {
                let m = Mod::number(&format!("{kind}{bound}"), ModType::Base, damage * share)
                    .with_source(name)
                    .with_keyword_flags(KeywordFlags::ATTACK);
                self.minion_buffs.push(MinionBuff {
                    cfg: EvalConfig::default(),
                    name: name.to_owned(),
                    aura: false,
                    unscalable: false,
                    m,
                    inc: skill_db.sum(ModType::Inc, &["BuffEffect"], cfg),
                    more,
                });
            }
        }
    }
}
