//! Effects of the buffs of the party members: the Party tab of upstream and the party code of
//! `CalcPerform.lua`.

use pob_core::Game;
use pob_core::build_xml::{self, FormattedMod, PartySection};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType};
use pob_data_gen::constants::FormattedTemplate;

use super::BuffCollector;
use super::curses::Curse;
use super::modifier_scaling::{merge_mod, scale_one};
use crate::calc::config::curses::scale_curse_mod;
use crate::calc::config::effects::{convert, depends_on_player};
use crate::calc::setup::Env;
use crate::calc::skill::minions::{PartyMinionBuff, PartyMinionBuffs, PartyRule};

/// A buff of a party member.
type AllyBuff = build_xml::AllyBuff<Mod>;
/// The buffs of the party members, as engine modifiers.
pub(super) type PartyEffects = build_xml::AllyEffects<Mod>;

/// The engine modifier of a party modifier. `None` for a type that the engine does not read, such
/// as `LIST`, whose value upstream reads as 0.
fn party_mod(m: &FormattedMod) -> Option<Mod> {
    if m.mod_type == "LIST" {
        return None;
    }
    let formatted = FormattedTemplate::new(m, Game::Poe2);
    let mut converted = convert(&formatted.template, 0.0)?;
    converted.flags = formatted.mod_flags;
    if formatted.unscalable {
        converted.tags.push(ModTag::Unscalable);
    }
    Some(converted.with_source(&m.source))
}

/// The effects of the party section, or none when its effects are disabled.
pub(super) fn party_effects(party: &PartySection) -> PartyEffects {
    party.buffs().ally_effects(party_mod)
}

/// Adds the modifiers of the Enemy Conditions and Enemy Modifiers boxes to the enemy, after those
/// of the config (`CalcSetup.lua:1052`). Those that depend on the player wait for its buffs.
pub(in crate::calc) fn add_enemy_mods(env: &mut Env, party: &PartySection) {
    for m in party.buffs().enemy_mods.iter().filter_map(party_mod) {
        if m.tags.iter().any(depends_on_player) {
            env.deferred_enemy_mods.push(m);
        } else {
            env.enemy_db.add_mod(m);
        }
    }
}

fn scaled(env: &Env, buff: &AllyBuff, scale: f64) -> Vec<Mod> {
    buff.mods
        .iter()
        .map(|(m, factor)| scale_one(env, m.clone(), scale * factor))
        .collect()
}

fn compressed(name: &str) -> String {
    name.replace(' ', "")
}

impl BuffCollector {
    /// Whether the player has `AffectedBy<name>`, from a skill or from the setup.
    fn affected_by(&self, env: &Env, name: &str) -> bool {
        self.affected.contains(name)
            || env.db.state.conditions.get(&format!("AffectedBy{name}")) == Some(&true)
    }

    fn add_buff(&mut self, name: &str, mods: Vec<Mod>) {
        let entry = self.by_name.entry(name.to_owned()).or_default();
        for m in mods {
            merge_mod(entry, m);
        }
    }

    /// Applies the buffs of the party members after those of the skills
    /// (`CalcPerform.lua:2888-3010`).
    pub(super) fn apply_party(&mut self, env: &Env) {
        let party = std::mem::take(&mut self.party);
        let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
        let cfg = EvalConfig::default();
        let (inc, more) = (
            env.db.sum(ModType::Inc, &names, &cfg),
            env.db.more(&names, &cfg),
        );
        for buff in &party.other_effects {
            self.affected.insert(compressed(&buff.name));
            self.add_buff(
                &buff.name,
                scaled(env, buff, (buff.effect + inc) / 100.0 * more),
            );
        }
        if !env.db.flag(&["AlliesAurasCannotAffectSelf"], &cfg) {
            for (aura, vaal) in party
                .auras
                .iter()
                .map(|a| (a, false))
                .chain(party.vaal_auras.iter().map(|a| (a, true)))
            {
                self.party_aura(env, aura, vaal);
            }
        }
        if env.mode.effective() {
            for debuff in party.aura_debuffs.iter().chain(&party.vaal_aura_debuffs) {
                self.party_debuff(env, debuff);
            }
        }
        for (kind, buff) in party
            .warcries
            .iter()
            .map(|b| ("Warcry", b))
            .chain(party.links.iter().map(|b| ("Link", b)))
        {
            if !self.affected_by(env, &compressed(&buff.name)) {
                self.affected.insert(kind.to_owned());
                self.affected.insert(compressed(&buff.name));
                self.add_buff(&buff.name, scaled(env, buff, buff.effect / 100.0));
                // The merge compares the tags that read the party member, so resolve them after it.
                if kind == "Link"
                    && let Some(mods) = self.by_name.get_mut(&buff.name)
                {
                    *mods = std::mem::take(mods)
                        .into_iter()
                        .filter_map(|m| env.party_member.resolve_link_stats(m))
                        .collect();
                }
            }
        }
        self.party_curses(env, &party.curses);
        self.party = party;
    }

    /// An aura debuff of a party member, unless the enemy has a debuff of the name.
    fn party_debuff(&mut self, env: &Env, debuff: &AllyBuff) {
        if self.debuffs.contains_key(&debuff.name) {
            return;
        }
        self.affected.insert(compressed(&debuff.name));
        let entry = self.debuffs.entry(debuff.name.clone()).or_default();
        for m in scaled(env, debuff, debuff.effect / 100.0) {
            merge_mod(entry, m);
        }
    }

    fn party_aura(&mut self, env: &Env, aura: &AllyBuff, vaal: bool) {
        let name = compressed(&aura.name);
        if self.affected_by(env, &name) {
            return;
        }
        self.auras.insert(aura.name.clone());
        if vaal && let Some(rest) = aura.name.get(5..) {
            self.affected.insert(compressed(rest));
        }
        self.affected.insert(name);
        self.add_buff(&aura.name, scaled(env, aura, aura.effect / 100.0));
    }

    /// The curses of the party members take a free slot of the limits of the player
    /// (`CalcPerform.lua:3067-3088`).
    fn party_curses(&mut self, env: &Env, curses: &[AllyBuff]) {
        let more = env
            .enemy_db
            .more(&["CurseEffectOnSelf"], &EvalConfig::default());
        for curse in curses {
            let mult = curse.effect / 100.0 * if curse.is_mark { 1.0 } else { more };
            // Upstream rounds the values of curses to the nearest integer.
            let mods = curse
                .mods
                .iter()
                .map(|(m, _)| scale_curse_mod(env, m.clone(), mult))
                .collect();
            self.curses
                .push(Curse::of_party(&curse.name, curse.is_mark, mods));
        }
    }
}

/// The buffs of the party members for the minions of the player (`CalcPerform.lua:2888-2995`).
pub(super) fn minion_buffs(env: &Env, party: &PartyEffects) -> PartyMinionBuffs {
    let shared = party.other_effects.iter().map(|buff| PartyMinionBuff {
        name: buff.name.clone(),
        rule: PartyRule::Shared {
            effect: buff.effect,
            remnant: buff.remnant,
        },
        mods: buff.mods.iter().map(|(m, _)| m.clone()).collect(),
    });
    let scaled_buff = |rule: PartyRule| {
        move |buff: &AllyBuff| PartyMinionBuff {
            name: buff.name.clone(),
            rule,
            mods: scaled(env, buff, buff.effect / 100.0),
        }
    };
    let auras = party.auras.iter().chain(&party.vaal_auras);
    PartyMinionBuffs {
        buffs: shared
            .chain(auras.map(scaled_buff(PartyRule::Aura)))
            .chain(party.warcries.iter().map(scaled_buff(PartyRule::Warcry)))
            .collect(),
        extra_auras: party.extra_auras.clone(),
    }
}

/// Applies the `extraAura` modifiers of the party members, scaled by the effect of buffs on the
/// player (`applyAlliedExtraAura`).
pub(in crate::calc) fn apply_party_extra_auras(env: &mut Env, party: &PartySection) {
    let mods = party_effects(party).extra_auras;
    let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
    let cfg = EvalConfig::default();
    let scale = (1.0 + env.db.sum(ModType::Inc, &names, &cfg) / 100.0) * env.db.more(&names, &cfg);
    for m in mods {
        let m = scale_one(env, m, scale);
        env.db.add_mod(m);
    }
}
