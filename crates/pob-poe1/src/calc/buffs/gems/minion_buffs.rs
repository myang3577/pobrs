//! Skill buffs and auras of the player that also affect the player's minions (`minionBuffs`,
//! `CalcPerform.lua:2429-2437, 2576-2588`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::GlobalEffectMeta;
use crate::calc::modlib::skill_data_flag;
use crate::calc::setup::Env;

/// Modifier types of the skill side of a minion aura effect.
const AURA_EFFECT: [&str; 2] = ["AuraEffect", "BuffEffect"];
const BUFF_EFFECT: [&str; 1] = ["BuffEffect"];
/// Modifier types of the minion side of an aura effect.
pub(in crate::calc) const MINION_AURA_EFFECT: [&str; 2] = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
pub(in crate::calc) const MINION_BUFF_EFFECT: [&str; 1] = ["BuffEffectOnSelf"];

/// One buff or aura modifier for minions with the skill side of its effect multiplier. The
/// minion side (`BuffEffectOnSelf`) is added when the minion is known.
#[derive(Debug, Clone)]
pub(in crate::calc) struct MinionBuff {
    /// Buff name, such as `Hatred`.
    pub(in crate::calc) name: String,
    /// True for an aura, false for a skill buff.
    pub(in crate::calc) aura: bool,
    /// True when the modifier ignores aura and buff effect scaling (`unscalable = true`).
    pub(in crate::calc) unscalable: bool,
    pub(in crate::calc) m: Mod,
    /// `INC` effect from the skill.
    pub(in crate::calc) inc: f64,
    /// `MORE` effect from the skill.
    pub(in crate::calc) more: f64,
    /// Query of the skill, for the minion side of the effect.
    pub(in crate::calc) cfg: EvalConfig,
}

/// Collects the minion buffs during the buff pass.
#[derive(Default)]
pub(in crate::calc::buffs) struct MinionBuffs {
    entries: Vec<MinionBuff>,
    /// `SelfAurasCannotAffectAllies` and similar keep auras off minions.
    auras_blocked: bool,
}

impl MinionBuffs {
    pub(in crate::calc::buffs) fn new(env: &Env<'_>) -> Self {
        let flags = [
            "SelfAurasCannotAffectAllies",
            "SelfAurasOnlyAffectYou",
            "SelfAuraSkillsCannotAffectAllies",
        ];
        Self {
            entries: Vec::new(),
            auras_blocked: env.db.flag(&flags, &EvalConfig::default()),
        }
    }

    /// Adds `m` of the buff `name` when it reaches minions. `active_source` is the modifier
    /// source of the active skill (`buff.activeSkillBuff`).
    pub(in crate::calc::buffs) fn add(
        &mut self,
        (player_db, skill_db): (&ModDB<'_>, &ModDB<'_>),
        cfg: &EvalConfig,
        (m, meta, name): (&Mod, &GlobalEffectMeta, &str),
        active_source: &str,
    ) {
        let (aura, store, store_cfg, names): (bool, &dyn ModStore, EvalConfig, &[&str]) =
            match meta.effect_type.as_str() {
                "Aura" if !self.auras_blocked => (true, skill_db, cfg.clone(), &AURA_EFFECT),
                "Buff" => {
                    let from_active = m.source.as_deref() == Some(active_source);
                    let skill_applies = from_active
                        && (skill_data_flag(skill_db, cfg, "buffMinions")
                            || skill_data_flag(skill_db, cfg, "buffAllies"));
                    let global = EvalConfig::default();
                    if !(meta.apply_minions
                        || skill_applies
                        || skill_db.flag(&["BuffAppliesToAllies"], &global))
                    {
                        return;
                    }
                    if from_active {
                        (false, skill_db, cfg.clone(), &BUFF_EFFECT)
                    } else {
                        (false, player_db, global, &BUFF_EFFECT)
                    }
                }
                _ => return,
            };
        self.entries.push(MinionBuff {
            name: name.to_owned(),
            aura,
            unscalable: meta.unscalable,
            m: m.clone(),
            inc: store.sum(ModType::Inc, names, &store_cfg),
            more: store.more(names, &store_cfg),
            cfg: store_cfg,
        });
    }

    pub(in crate::calc::buffs) fn has_aura(&self, name: &str) -> bool {
        self.entries
            .iter()
            .any(|buff| buff.aura && buff.name == name)
    }

    /// Whether the minions have a buff or aura of the name.
    pub(in crate::calc::buffs) fn has_buff(&self, name: &str) -> bool {
        self.entries.iter().any(|buff| buff.name == name)
    }

    /// Adds a buff that a minion casts.
    pub(in crate::calc::buffs) fn push(&mut self, buff: MinionBuff) {
        self.entries.push(buff);
    }

    /// Stores the collected buffs for the minion calculations.
    pub(in crate::calc::buffs) fn commit(self, env: &mut Env<'_>) {
        env.minion_buffs = self.entries;
    }
}
