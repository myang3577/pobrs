//! The buffs of one active skill that the build exports (`CalcPerform.lua:2402-2850`).

use std::collections::BTreeSet;

use pob_core::build_xml::{ExportedBuff, PartyExports};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::lines::{buff_line, plain_line};
use super::{debuff_key, effect, insert_aura, merged_list};
use crate::calc::buffs::enemy::debuffs::stack_count;
use crate::calc::buffs::gems::buff_effect::{warcry_power, warcry_uptime};
use crate::calc::buffs::gems::{GemEffect, GlobalEffectMeta};
use crate::calc::buffs::same_mod_params;
use crate::calc::modlib::skill_data_flag;
use crate::calc::setup::Env;

/// One active skill and its modifiers.
pub(in crate::calc::buffs) struct SkillExport<'s, 'a> {
    pub(in crate::calc::buffs) env: &'s Env<'a>,
    pub(in crate::calc::buffs) active: &'s GemEffect<'a>,
    /// The supports of the skill.
    pub(in crate::calc::buffs) linked: &'s [GemEffect<'a>],
    pub(in crate::calc::buffs) types: &'s BTreeSet<String>,
    pub(in crate::calc::buffs) skill_db: &'s ModDB<'a>,
    pub(in crate::calc::buffs) cfg: &'s EvalConfig,
    /// The `GlobalEffect` modifiers of the supports and of the skill.
    pub(in crate::calc::buffs) globals: (Globals<'s>, Globals<'s>),
}

/// `GlobalEffect` modifiers with their tags.
type Globals<'s> = &'s [(Mod, GlobalEffectMeta)];

/// A buff of the skill: its `GlobalEffect` modifiers of one type and name
/// (`CalcActiveSkill.lua:840-903`).
struct SkillBuff {
    effect_type: String,
    name: String,
    /// The tag of the first modifier, which sets the buff.
    meta: GlobalEffectMeta,
    /// Whether the first modifier comes from the active skill (`activeSkillBuff`).
    from_active: bool,
    mods: Vec<(Mod, GlobalEffectMeta)>,
}

impl SkillBuff {
    fn lines(&self, power_bonus: Option<f64>) -> Vec<String> {
        self.mods
            .iter()
            .map(|(m, meta)| buff_line(m, meta, power_bonus))
            .collect()
    }
}

fn global(db: &dyn ModStore, name: &str) -> bool {
    db.flag(&[name], &EvalConfig::default())
}

impl SkillExport<'_, '_> {
    fn condition(&self, cond: Option<&str>) -> bool {
        cond.is_none_or(|name| {
            self.skill_db
                .flag(&[&format!("Condition:{name}")], self.cfg)
        })
    }

    /// Groups the modifiers into buffs. Equal `BASE` and `INC` modifiers add up.
    fn buffs<'m>(
        &self,
        globals: impl Iterator<Item = &'m (Mod, GlobalEffectMeta)>,
    ) -> Vec<SkillBuff> {
        let active_source = format!("Skill:{}", self.active.skill.name);
        let mut buffs: Vec<SkillBuff> = Vec::new();
        for (m, meta) in globals {
            if !self.condition(meta.mod_cond.as_deref()) {
                continue;
            }
            let name = meta
                .effect_name
                .as_deref()
                .unwrap_or(&self.active.skill.name);
            let index = buffs
                .iter()
                .position(|b| b.effect_type == meta.effect_type && b.name == name)
                .unwrap_or_else(|| {
                    buffs.push(SkillBuff {
                        effect_type: meta.effect_type.clone(),
                        name: name.to_owned(),
                        meta: meta.clone(),
                        from_active: m.source.as_deref() == Some(active_source.as_str()),
                        mods: Vec::new(),
                    });
                    buffs.len() - 1
                });
            add_mod(&mut buffs[index].mods, &self.with_skill_id(m), meta);
        }
        buffs
    }

    /// Exports the buffs of the skill.
    fn export(&self, buffs: &[SkillBuff], exports: &mut PartyExports) {
        let has_aura_debuff = buffs.iter().any(|b| b.effect_type == "AuraDebuff");
        for buff in buffs {
            if !self.condition(buff.meta.effect_cond.as_deref()) || !self.enemy_condition(buff) {
                continue;
            }
            match buff.effect_type.as_str() {
                "Buff" => self.buff(buff, exports),
                "Warcry" => self.warcry(buff, exports),
                "Aura" => self.aura(buff, has_aura_debuff, exports),
                "AuraDebuff" => self.aura_debuff(buff, exports),
                "Curse" => self.curse(buff, exports),
                "Link" => self.link(buff, exports),
                _ => {}
            }
        }
    }

    /// The modifier with the source of upstream, `Skill:<id>` (`grantedEffect.modSource`).
    fn with_skill_id(&self, m: &Mod) -> Mod {
        let mut m = m.clone();
        let skill = std::iter::once(self.active)
            .chain(self.linked)
            .map(|gem| gem.skill)
            .find(|skill| m.source.as_deref() == Some(format!("Skill:{}", skill.name).as_str()));
        if let Some(skill) = skill {
            m.source = Some(format!("Skill:{}", skill.id));
        }
        m
    }

    fn enemy_condition(&self, buff: &SkillBuff) -> bool {
        buff.meta
            .fields
            .get("effectEnemyCond")
            .and_then(serde_json::Value::as_str)
            .is_none_or(|cond| global(&self.env.enemy_db, &format!("Condition:{cond}")))
    }

    /// A buff that also affects allies goes to `otherEffects` (`CalcPerform.lua:2438`).
    fn buff(&self, buff: &SkillBuff, exports: &mut PartyExports) {
        let allow_totem = if buff.from_active {
            skill_data_flag(self.skill_db, self.cfg, "allowTotemBuff")
        } else {
            buff.meta.fields.contains_key("allowTotemBuff")
        };
        if !self.env.mode.buffs() || (self.types.contains("SummonsTotem") && !allow_totem) {
            return;
        }
        let allies = buff.from_active && skill_data_flag(self.skill_db, self.cfg, "buffAllies");
        if !(allies
            || global(self.skill_db, "BuffAppliesToAllies")
            || global(self.skill_db, "BuffAppliesToPartyMembers"))
        {
            return;
        }
        let none = EvalConfig::default();
        let (store, cfg): (&ModDB<'_>, &EvalConfig) = if buff.from_active {
            (self.skill_db, self.cfg)
        } else {
            (&self.env.db, &none)
        };
        let own = format!("{}Effect", buff.name.replace(' ', ""));
        let inc = store.sum(ModType::Inc, &["BuffEffect"], cfg)
            + self.skill_db.sum(ModType::Inc, &[own.as_str()], self.cfg);
        let more = store.more(&["BuffEffect"], cfg);
        exports.other_effects.insert(
            buff.name.clone(),
            exported((1.0 + inc / 100.0) * more, buff.lines(None)),
        );
    }

    /// `CalcPerform.lua:2532-2538`. The tag of a modifier with `div` gets `warcryPowerBonus`.
    fn warcry(&self, buff: &SkillBuff, exports: &mut PartyExports) {
        if !self.env.mode.buffs() || global(self.skill_db, "CannotShareWarcryBuffs") {
            return;
        }
        let power = warcry_power(&self.env.db);
        let lines = buff
            .mods
            .iter()
            .map(|(m, meta)| {
                let bonus = meta
                    .div
                    .filter(|_| starts_with_global_effect(m))
                    .map(|div| (meta.limit.map_or(power, |limit| power.min(limit)) / div).floor());
                buff_line(m, meta, bonus)
            })
            .collect();
        let uptime = warcry_uptime(&self.env.db, self.skill_db, self.active, self.cfg);
        let mult = effect(self.skill_db, self.cfg, &["BuffEffect"]) * uptime;
        exports
            .warcries
            .insert(buff.name.clone(), exported(mult, lines));
    }

    /// `CalcPerform.lua:2543-2678`.
    fn aura(&self, buff: &SkillBuff, has_aura_debuff: bool, exports: &mut PartyExports) {
        if !self.env.mode.buffs() {
            return;
        }
        let db = &self.env.db;
        let shares = !(global(db, "SelfAurasCannotAffectAllies")
            || global(db, "SelfAurasOnlyAffectYou")
            || global(db, "SelfAuraSkillsCannotAffectAllies"));
        if shares {
            let extra = merged_list(db, self.cfg, "ExtraAuraEffect");
            let mut lines = buff.lines(None);
            lines.extend(extra.iter().map(plain_line));
            let mult = effect(self.skill_db, self.cfg, &["AuraEffect", "BuffEffect"]);
            insert_aura(
                &mut exports.auras,
                &buff.name,
                exported(mult, lines.clone()),
            );
            if global(db, "AurasAffectEnemies")
                && !self
                    .skill_db
                    .flag(&["SelfAurasAffectYouAndLinkedTarget"], self.cfg)
            {
                let key = debuff_key(&exports.auras, &buff.name);
                exports.auras.insert(key, exported(mult, lines));
            }
        }
        let extra = merged_list(db, self.cfg, "ExtraAuraDebuffEffect");
        if self.env.mode.effective()
            && !extra.is_empty()
            && !has_aura_debuff
            && !global(db, "SelfAurasOnlyAffectYou")
            && !self
                .skill_db
                .flag(&["SelfAurasAffectYouAndLinkedTarget"], self.cfg)
        {
            let mult = effect(
                self.skill_db,
                self.cfg,
                &["AuraEffect", "BuffEffect", "DebuffEffect"],
            );
            let key = debuff_key(&exports.auras, &buff.name);
            let lines = extra.iter().map(plain_line).collect();
            exports.auras.insert(key, exported(mult, lines));
        }
    }

    /// `CalcPerform.lua:2700-2735`.
    fn aura_debuff(&self, buff: &SkillBuff, exports: &mut PartyExports) {
        let (stacks, _) = stack_count(self.skill_db, self.cfg, &buff.meta);
        if !self.env.mode.effective()
            || stacks <= 0.0
            || global(&self.env.db, "SelfAurasOnlyAffectYou")
        {
            return;
        }
        let mut lines = buff.lines(None);
        let extra = merged_list(&self.env.db, self.cfg, "ExtraAuraDebuffEffect");
        lines.extend(extra.iter().map(plain_line));
        let mult = effect(
            self.skill_db,
            self.cfg,
            &["AuraEffect", "BuffEffect", "DebuffEffect"],
        );
        let key = debuff_key(&exports.auras, &buff.name);
        exports.auras.insert(key, exported(mult, lines));
    }

    /// `CalcPerform.lua:2754-2788`.
    fn curse(&self, buff: &SkillBuff, exports: &mut PartyExports) {
        let mark = self.active.skill.skill_types.iter().any(|t| t == "Mark");
        let self_only = self.env.config.flag(&format!(
            "balanceOfTerrorSelfCast{}",
            buff.name.replace(' ', "")
        ));
        let enemy = &self.env.enemy_db;
        let reaches = !global(enemy, "Hexproof")
            || global(&self.env.db, "CursesIgnoreHexproof")
            || skill_data_flag(self.skill_db, self.cfg, "ignoreHexLimit")
            || skill_data_flag(self.skill_db, self.cfg, "ignoreHexproof");
        if !mark && (self_only || !(self.env.mode.effective() && reaches)) {
            return;
        }
        let none = EvalConfig::default();
        let mut inc = self.skill_db.sum(ModType::Inc, &["CurseEffect"], self.cfg)
            + enemy.sum(ModType::Inc, &["CurseEffectOnSelf"], &none);
        if self.types.contains("Aura") && !self.types.contains("RemoteMined") {
            inc += self.skill_db.sum(ModType::Inc, &["AuraEffect"], self.cfg);
        }
        let more = self.skill_db.more(&["CurseEffect"], self.cfg);
        let only_you = global(&self.env.db, "SelfAurasOnlyAffectYou")
            || self
                .skill_db
                .flag(&["SelfAurasAffectYouAndLinkedTarget"], self.cfg);
        let mult = if only_you && self.types.contains("Aura") {
            0.0
        } else {
            (1.0 + inc / 100.0) * more
        };
        let effect_mult = if mark {
            mult
        } else {
            (1.0 + inc / 100.0) * more
        };
        exports.curses.insert(
            buff.name.clone(),
            ExportedBuff {
                effect_mult,
                is_mark: mark,
                mods: buff.lines(None),
            },
        );
    }

    /// `CalcPerform.lua:2806-2836`.
    fn link(&self, buff: &SkillBuff, exports: &mut PartyExports) {
        if !self.env.mode.buffs() {
            return;
        }
        let mut lines = buff.lines(None);
        let extra = merged_list(&self.env.db, self.cfg, "ExtraLinkEffect");
        lines.extend(extra.iter().map(plain_line));
        let mult = effect(self.skill_db, self.cfg, &["LinkEffect", "BuffEffect"]);
        exports
            .links
            .insert(buff.name.clone(), exported(mult, lines));
    }
}

fn exported(effect_mult: f64, mods: Vec<String>) -> ExportedBuff {
    ExportedBuff {
        effect_mult,
        is_mark: false,
        mods,
    }
}

/// Whether the first tag of the modifier is its `GlobalEffect` tag, which upstream reads as
/// `warcryBuff[1]`.
fn starts_with_global_effect(m: &Mod) -> bool {
    matches!(
        m.tags.first(),
        Some(pob_core::mod_db::ModTag::GlobalEffect { .. })
    )
}

fn add_mod(mods: &mut Vec<(Mod, GlobalEffectMeta)>, m: &Mod, meta: &GlobalEffectMeta) {
    let addable = matches!(m.mod_type, ModType::Base | ModType::Inc);
    if addable
        && let Some((own, _)) = mods.iter_mut().find(|(own, _)| same_mod_params(own, m))
        && let (ModValue::Number(a), ModValue::Number(b)) = (&own.value, &m.value)
    {
        own.value = ModValue::Number(a + b);
        return;
    }
    mods.push((m.clone(), meta.clone()));
}

/// Exports the buffs of one active skill. `globals` are its `GlobalEffect` modifiers, those of the
/// supports first.
pub(in crate::calc::buffs) fn collect_skill(
    skill: &SkillExport<'_, '_>,
    exports: Option<&mut PartyExports>,
) {
    let Some(exports) = exports else {
        return;
    };
    let (supports, actives) = skill.globals;
    // Only a gem with its global effect on gives the buffs of its skill.
    let actives = actives.iter().filter(|_| skill.active.enable_global);
    let buffs = skill.buffs(supports.iter().chain(actives));
    skill.export(&buffs, exports);
}
