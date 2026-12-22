//! Effects of the minions of the player on the player, on its minions, and on the enemy
//! (`CalcPerform.lua:2299-2361` and `2875-3092`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::super::{MainSkill, build_active_skill};
use super::Minion;
use crate::calc::buffs::decode_aura_entry;
use crate::calc::buffs::gems::minion_buffs::MinionBuff;
use crate::calc::buffs::gems::{self, ActiveGem, GemGroup, GlobalEffectMeta};
use crate::calc::buffs::stat_map::convert_static_mods;
use crate::calc::modlib::skill_data_flag;
use crate::calc::offense::skill_misc::enabled_skills_where;
use crate::calc::setup::Env;

/// The effects of a skill that a minion uses.
pub(in crate::calc) struct MinionCast<'c> {
    /// Modifiers of the minion.
    pub(in crate::calc) minion_db: &'c ModDB<'c>,
    pub(in crate::calc) skill_db: &'c ModDB<'c>,
    pub(in crate::calc) cfg: &'c EvalConfig,
    pub(in crate::calc) types: &'c BTreeSet<String>,
    effects: Vec<(Mod, GlobalEffectMeta)>,
    /// Modifier source of the skill.
    source: String,
    pub(in crate::calc) skill_id: &'c str,
    skill_name: &'c str,
    /// The sources `Skill:<name>` of the skill and its supports, with upstream's `Skill:<id>`
    /// (`grantedEffect.modSource`).
    pub(in crate::calc) skill_ids: Vec<(String, String)>,
    /// The name of the minion when the player raises it as a specter (`skillFlags.spectre`).
    pub(in crate::calc) specter: Option<&'c str>,
}

impl MinionCast<'_> {
    fn has_data(&self, key: &str) -> bool {
        skill_data_flag(self.skill_db, self.cfg, key)
    }

    /// The effects, with their names.
    pub(in crate::calc) fn effects(&self) -> impl Iterator<Item = (&str, &Mod, &GlobalEffectMeta)> {
        self.effects.iter().map(|(m, meta)| {
            let name = meta.effect_name.as_deref().unwrap_or(self.skill_name);
            (name, m, meta)
        })
    }

    fn is_from_skill(&self, m: &Mod) -> bool {
        m.source.as_deref() == Some(self.source.as_str())
    }

    /// Whether the player gets the buff that `m` belongs to.
    pub(in crate::calc) fn affects_player(&self, m: &Mod) -> bool {
        self.is_from_skill(m) && self.has_data("buffAllies")
    }

    /// `(1 + inc / 100) * more` of `BuffEffect` of a buff that the player gets: that of the
    /// skill for a buff of the skill, else that of the minion (`CalcPerform.lua:2894-2914`).
    pub(in crate::calc) fn ally_buff_effect(&self, m: &Mod) -> f64 {
        let global = EvalConfig::default();
        let (store, cfg) = if self.is_from_skill(m) {
            (self.skill_db, self.cfg)
        } else {
            (self.minion_db, &global)
        };
        let names = ["BuffEffect"];
        (1.0 + store.sum(ModType::Inc, &names, cfg) / 100.0) * store.more(&names, cfg)
    }

    /// Whether every minion gets the buff that `m` belongs to.
    pub(in crate::calc) fn affects_minions(&self, m: &Mod, meta: &GlobalEffectMeta) -> bool {
        meta.apply_minions
            || self.affects_player(m)
            || self.is_from_skill(m) && self.has_data("buffMinions")
    }

    /// The auras of the minion reach its allies.
    pub(in crate::calc) fn shares_auras(&self) -> bool {
        let global = EvalConfig::default();
        let kept = [
            "SelfAurasCannotAffectAllies",
            "SelfAurasOnlyAffectYou",
            "SelfAuraSkillsCannotAffectAllies",
        ];
        !self.skill_db.flag(&kept, &global)
            && !self
                .skill_db
                .flag(&["SelfAurasAffectYouAndLinkedTarget"], self.cfg)
    }

    /// The buff or the aura that `m` gives to a minion.
    pub(in crate::calc) fn minion_buff(
        &self,
        name: &str,
        m: &Mod,
        meta: &GlobalEffectMeta,
    ) -> MinionBuff {
        let aura = meta.effect_type == "Aura";
        let names: &[&str] = if aura {
            &["AuraEffect", "BuffEffect"]
        } else {
            &["BuffEffect"]
        };
        // A buff that a support gives scales with the effect of all buffs of the minion.
        let global = EvalConfig::default();
        let (store, cfg) = if aura || self.is_from_skill(m) {
            (self.skill_db, self.cfg)
        } else {
            (self.minion_db, &global)
        };
        MinionBuff {
            cfg: EvalConfig::default(),
            name: name.to_owned(),
            aura,
            unscalable: meta.unscalable,
            m: m.clone(),
            inc: store.sum(ModType::Inc, names, cfg),
            more: store.more(names, cfg),
        }
    }
}

/// Calls `visit` for each skill of `minion` that has effects.
fn visit_minion(minion: &Minion<'_>, visit: &mut dyn FnMut(&MinionCast<'_>)) {
    let env = &minion.env;
    for skill in &minion.casts {
        let db = skill.mod_db_with_parent(env, &env.db);
        let cfg = skill.config();
        let enabled = skill_data_flag(&db, &cfg, "enable");
        let holds = |condition: Option<&str>| {
            condition.is_none_or(|name| db.flag(&[&format!("Condition:{name}")], &cfg))
        };
        let source = format!("Skill:{}", skill.skill.name);
        let skill_ids = std::iter::once(skill.skill)
            .chain(skill.supports.iter().map(|support| support.skill))
            .map(|def| (format!("Skill:{}", def.name), format!("Skill:{}", def.id)))
            .collect();
        let effects = global_effects(env, skill, &source)
            .into_iter()
            .filter(|(_, meta)| {
                let is_debuff = matches!(meta.effect_type.as_str(), "Debuff" | "AuraDebuff");
                (enabled || is_debuff) && holds(meta.mod_cond.as_deref())
            })
            .collect();
        visit(&MinionCast {
            minion_db: &env.db,
            skill_db: &db,
            cfg: &cfg,
            types: &skill.skill_types,
            effects,
            source,
            skill_id: &skill.skill.id,
            skill_name: &skill.skill.name,
            skill_ids,
            specter: minion
                .kind
                .is_specter
                .then_some(minion.kind.def.name.as_str()),
        });
    }
}

fn global_effects(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    source: &str,
) -> Vec<(Mod, GlobalEffectMeta)> {
    let constants = env.constants;
    let supports = skill.supports.iter().flat_map(|support| {
        let stats = gems::level_stats(support, constants);
        let source = format!("Skill:{}", support.skill.name);
        gems::stat_map_entries(support.skill, &stats, constants, &source)
    });
    let own = gems::stat_map_entries(skill.skill, &skill.stats(env), constants, source);
    supports
        .chain(own)
        .filter_map(|(m, meta)| Some((m, meta?)))
        .collect()
}

/// Whether the skill `skill` of a minion of `summon` can have effects.
pub(super) fn can_cast(summon: &MainSkill<'_>, skill: &SkillDef) -> bool {
    let supports = summon.supports.iter().map(|support| support.skill);
    std::iter::once(skill)
        .chain(supports)
        .any(gems::has_global_effect)
}

/// Whether the skill itself summons minions. The minions that supports add have no effects.
fn summons(skill: &SkillDef) -> bool {
    let set = skill.stat_sets.first();
    !skill.minion_list.is_empty()
        || set.is_some_and(|set| set.base_flags.iter().any(|flag| flag == "spectre"))
}

/// Calls `visit` for the minion casts of one active skill.
pub(in crate::calc) fn visit_skill_casts<'a>(
    env: &Env<'a>,
    group: &GemGroup<'a>,
    active: &ActiveGem<'a>,
    visit: &mut dyn FnMut(&MinionCast<'_>),
) {
    let skill = active.effect.skill;
    if !summons(skill) {
        return;
    }
    let summon = build_active_skill(env, group.spec, active.spec, skill, &group.supports);
    let casts = summon.enabled()
        && summon.minion_kind(env).is_some_and(|kind| {
            kind.def
                .skill_list
                .iter()
                .filter_map(|id| env.data.skill_by_id(id))
                .any(|skill| can_cast(&summon, skill))
        });
    if casts && let Some(minion) = Minion::new(env, &env.db, &summon) {
        visit_minion(&minion, visit);
    }
}

/// The buffs that `minion` gives only to itself.
pub(super) fn own_buffs(minion: &Minion<'_>) -> Vec<MinionBuff> {
    let mut buffs = Vec::new();
    visit_minion(minion, &mut |cast| {
        for (name, m, meta) in cast.effects() {
            if meta.effect_type == "Buff" && !cast.affects_minions(m, meta) {
                buffs.push(cast.minion_buff(name, m, meta));
            }
        }
    });
    buffs
}

/// Modifiers that the specters of the player give to their allies.
#[derive(Default)]
pub(in crate::calc) struct SpecterMods {
    pub(in crate::calc) player: Vec<Mod>,
    pub(in crate::calc) minions: Vec<Mod>,
    /// Additional curses that the minions of the player can apply.
    pub(in crate::calc) curse_limit: f64,
    pub(in crate::calc) has_beast: bool,
}

/// The modifiers of the specters that the player raises.
pub(in crate::calc) fn specter_mods(env: &Env<'_>) -> SpecterMods {
    let mut mods = SpecterMods::default();
    let mut seen = BTreeSet::new();
    for (summon, _) in enabled_skills_where(env, summons) {
        let kind = summon.minion_kind(env);
        let Some(kind) = kind.filter(|kind| kind.is_specter && seen.insert(kind.id)) else {
            continue;
        };
        mods.has_beast |= kind.def.monster_tags.iter().any(|tag| tag == "beast");
        let source = format!("Spectre:{}", kind.def.name);
        for listed in convert_static_mods(&kind.def.mod_list, &source) {
            if listed.name == "EnemyCurseLimit" {
                mods.curse_limit = listed.value.as_number().unwrap_or(0.0);
                break;
            }
            let Some((m, _, _)) = decode_aura_entry(&listed.value) else {
                continue;
            };
            let m = m.with_source(&source);
            match listed.name.as_str() {
                "AllyModifier" => {
                    mods.player.push(m.clone());
                    mods.minions.push(m);
                }
                "PlayerModifier" => mods.player.push(m),
                "MinionModifier" => mods.minions.push(m),
                _ => {}
            }
        }
    }
    mods
}
