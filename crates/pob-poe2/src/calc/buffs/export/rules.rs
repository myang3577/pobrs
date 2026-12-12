//! What each type of buff of a skill exports (`CalcPerform.lua:2202-2640`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::lines::ExportMod;
use super::skill_buffs::SkillBuff;
use super::warcry;
use super::{Exported, SkillExports};
use crate::calc::buffs::{meets_effect_condition, scale_one};
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::skill::minions::list_entry_mod;

/// The modifiers of the list `name` of the player, read for a skill (`modDB:List(skillCfg)`).
fn listed(env: &Env<'_>, name: &str, cfg: &EvalConfig) -> Vec<pob_core::mod_db::Mod> {
    let db = env.with_enemy();
    db.tabulate(Some(ModType::List), &[name], cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&db, entry.source_mod, cfg, ""))
        .collect()
}

/// A skill whose buffs export.
pub(super) struct SkillContext<'a> {
    pub(super) env: &'a Env<'a>,
    pub(super) skill_db: &'a ModDB<'a>,
    pub(super) cfg: &'a EvalConfig,
    pub(super) setup: &'a SkillSetup,
    pub(super) level_def: Option<&'a pob_data_gen::game_data::SkillLevelDef>,
}

/// `calcLib.mod`: `(1 + inc / 100) * more` of the named stats.
pub(super) fn calc_mod(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

impl SkillContext<'_> {
    fn data_set(&self, key: &str) -> bool {
        self.setup.data.get(key).is_some_and(|value| *value != 0.0)
    }

    fn player_flag(&self, names: &[&str]) -> bool {
        self.env.db.flag(names, &EvalConfig::default())
    }

    fn magnitude(&self) -> f64 {
        calc_mod(self.skill_db, self.cfg, &["Magnitude"])
    }

    /// `(1 + inc / 100) * more * magnitude` of the named stats of the skill.
    fn skill_mult(&self, names: &[&str]) -> f64 {
        calc_mod(self.skill_db, self.cfg, names) * self.magnitude()
    }

    /// The modifiers of the list `name` of the player for the skill, with the same parameters
    /// added together.
    fn extra_mods(&self, name: &str) -> Vec<ExportMod> {
        let mut extra: Vec<ExportMod> = Vec::new();
        for m in listed(self.env, name, self.cfg) {
            let same = extra.iter_mut().find(|e| {
                e.m.name == m.name
                    && e.m.mod_type == m.mod_type
                    && e.m.flags == m.flags
                    && e.m.keyword_flags == m.keyword_flags
                    && e.m.tags == m.tags
            });
            match (same, &m.value) {
                (Some(e), pob_core::mod_db::ModValue::Number(add)) => {
                    if let pob_core::mod_db::ModValue::Number(old) = &mut e.m.value {
                        *old += add;
                    }
                }
                _ => extra.push(ExportMod::typed(m)),
            }
        }
        extra
    }
}

impl SkillExports {
    /// Exports the buffs of a skill, in the order of its buff list.
    pub(super) fn add_buffs(&mut self, ctx: &SkillContext<'_>, buffs: &[SkillBuff<'_>]) {
        for buff in buffs {
            if !meets_effect_condition(ctx.env, buff.first, ctx.cfg) || !enemy_cond_holds(ctx, buff)
            {
                continue;
            }
            match buff.effect_type {
                "Buff" => self.buff(ctx, buff),
                "Warcry" => warcry::export(self, ctx, buff),
                "Aura" => self.aura(ctx, buff, buffs),
                "AuraDebuff" => self.aura_debuff(ctx, buff),
                "Curse" => self.curse(ctx, buff),
                "Link" => self.link(ctx, buff),
                _ => {}
            }
        }
    }

    /// A buff that also affects allies: `otherEffects` (`CalcPerform.lua:2231-2245`).
    fn buff(&mut self, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) {
        let active = buff.first.from_active_skill;
        let allow_totem = if active {
            ctx.data_set("allowTotemBuff")
        } else {
            buff.has("allowTotemBuff")
        };
        if !ctx.env.mode.buffs() || (ctx.setup.skill_flags.contains("totem") && !allow_totem) {
            return;
        }
        let remnants = buff.has("remnant") && ctx.skill_db.flag(&["RemnantsAffectAllies"], ctx.cfg);
        let allies = active && ctx.data_set("buffAllies");
        let shared = ["BuffAppliesToAllies", "BuffAppliesToPartyMembers"]
            .iter()
            .any(|flag| ctx.skill_db.flag(&[flag], &EvalConfig::default()));
        if !(remnants || allies || shared) {
            return;
        }
        let none = EvalConfig::default();
        let (store, cfg): (&dyn ModStore, &EvalConfig) = if active {
            (ctx.skill_db, ctx.cfg)
        } else {
            (&ctx.env.db, &none)
        };
        let own = format!("{}Effect", buff.name.replace(' ', ""));
        let inc = store.sum(ModType::Inc, &["BuffEffect"], cfg)
            + ctx.skill_db.sum(ModType::Inc, &[own.as_str()], ctx.cfg);
        let more = store.more(&["BuffEffect"], cfg) * calc_mod(store, cfg, &["Magnitude"]);
        let effect_mult = (1.0 + inc / 100.0) * more;
        if !remnants {
            let exported = Exported::new(effect_mult, buff.mods.clone());
            self.other_effects.insert(buff.name.to_owned(), exported);
            return;
        }
        // Merge at full export strength so duplicates use their strongest modifier.
        let entry = self
            .other_effects
            .entry(buff.name.to_owned())
            .or_insert_with(|| Exported::new(1.0, Vec::new()));
        for mut m in buff.mods.clone() {
            m.m = scale_one(ctx.env, m.m, effect_mult);
            entry.merge(m);
        }
    }

    /// An aura, and the debuff of an aura that its modifiers add (`CalcPerform.lua:2350-2477`).
    fn aura(&mut self, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>, all: &[SkillBuff<'_>]) {
        if !ctx.env.mode.buffs() {
            return;
        }
        let blocked = [
            "SelfAurasCannotAffectAllies",
            "SelfAurasOnlyAffectYou",
            "SelfAuraSkillsCannotAffectAllies",
        ];
        if !ctx.player_flag(&blocked) {
            let mut mods = buff.mods.clone();
            mods.extend(ctx.extra_mods("ExtraAuraEffect"));
            let mult = ctx.skill_mult(&["AuraEffect", "BuffEffect"]);
            if let Some(old) = self.auras.remove(buff.name) {
                self.auras.insert(format!("{}_Debuff", buff.name), old);
            }
            self.auras
                .insert(buff.name.to_owned(), Exported::new(mult, mods));
        }
        let extra = ctx.extra_mods("ExtraAuraDebuffEffect");
        if ctx.env.mode.effective()
            && !extra.is_empty()
            && !ctx.player_flag(&["SelfAurasOnlyAffectYou"])
            && !all.iter().any(|b| b.effect_type == "AuraDebuff")
        {
            let mult = ctx.skill_mult(&["AuraEffect", "BuffEffect", "DebuffEffect"]);
            self.insert_debuff(buff.name, Exported::new(mult, extra));
        }
    }

    /// The debuff of an aura (`CalcPerform.lua:2490-2535`).
    fn aura_debuff(&mut self, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) {
        if !ctx.env.mode.effective()
            || stack_count(ctx, buff) <= 0.0
            || ctx.player_flag(&["SelfAurasOnlyAffectYou"])
        {
            return;
        }
        let mut mods = buff.mods.clone();
        mods.extend(ctx.extra_mods("ExtraAuraDebuffEffect"));
        let mult = ctx.skill_mult(&["AuraEffect", "BuffEffect", "DebuffEffect"]);
        self.insert_debuff(buff.name, Exported::new(mult, mods));
    }

    /// An aura debuff goes to `<name>_Debuff` when an aura of the name exports.
    fn insert_debuff(&mut self, name: &str, exported: Exported) {
        let key = if self.auras.contains_key(name) {
            format!("{name}_Debuff")
        } else {
            name.to_owned()
        };
        self.auras.insert(key, exported);
    }

    /// A curse or a mark (`CalcPerform.lua:2555-2586`).
    fn curse(&mut self, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) {
        let mark = ctx.setup.types.contains("Mark");
        let hexproof = ctx.env.enemy_db.flag(&["Hexproof"], &EvalConfig::default());
        let ignores = ctx.player_flag(&["CursesIgnoreHexproof"])
            || ctx.data_set("ignoreCurseLimit")
            || ctx.data_set("ignoreHexproof");
        if !(mark || ctx.env.mode.effective() && (!hexproof || ignores)) {
            return;
        }
        let none = EvalConfig::default();
        let mut inc = ctx.skill_db.sum(ModType::Inc, &["CurseEffect"], ctx.cfg)
            + ctx
                .env
                .enemy_db
                .sum(ModType::Inc, &["CurseEffectOnSelf"], &none);
        let aura = ctx.setup.types.contains("Aura");
        if aura {
            inc += ctx.skill_db.sum(ModType::Inc, &["AuraEffect"], ctx.cfg);
        }
        let more = ctx.skill_db.more(&["CurseEffect"], ctx.cfg) * ctx.magnitude();
        let effect_mult = if !mark {
            (1.0 + inc / 100.0) * more
        } else if aura && ctx.player_flag(&["SelfAurasOnlyAffectYou"]) {
            0.0
        } else {
            (1.0 + inc / 100.0) * more
        };
        let mut exported = Exported::new(effect_mult, buff.mods.clone());
        exported.is_mark = mark;
        self.curses.insert(buff.name.to_owned(), exported);
    }

    /// A link (`CalcPerform.lua:2604-2634`).
    fn link(&mut self, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) {
        if !ctx.env.mode.buffs() {
            return;
        }
        let mut mods = buff.mods.clone();
        mods.extend(ctx.extra_mods("ExtraLinkEffect"));
        let mult = ctx.skill_mult(&["LinkEffect", "BuffEffect"]);
        self.links
            .insert(buff.name.to_owned(), Exported::new(mult, mods));
    }
}

/// `effectEnemyCond`: a condition that the enemy must have.
fn enemy_cond_holds(ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) -> bool {
    buff.field("effectEnemyCond")
        .and_then(serde_json::Value::as_str)
        .is_none_or(|cond| ctx.env.enemy_db.get_condition(cond, &EvalConfig::default()))
}

/// The number of stacks of a debuff (`CalcPerform.lua:2479-2489`).
fn stack_count(ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) -> f64 {
    let text = |name: &str| buff.field(name).and_then(serde_json::Value::as_str);
    let Some(var) = text("effectStackVar") else {
        return ctx.setup.data.get("stackCount").copied().unwrap_or(1.0);
    };
    let multiplier = |var: &str| {
        let name = format!("Multiplier:{var}");
        ctx.skill_db.sum(ModType::Base, &[name.as_str()], ctx.cfg)
    };
    let count = multiplier(var);
    if let Some(limit) = buff
        .field("effectStackLimit")
        .and_then(serde_json::Value::as_f64)
    {
        count.min(limit)
    } else if let Some(limit_var) = text("effectStackLimitVar") {
        count.min(multiplier(limit_var))
    } else {
        count
    }
}
