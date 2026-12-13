//! The buffs, auras, curses, and debuffs that the skills of minions give to the player and the
//! enemy (`CalcPerform.lua:2675-2885`). Upstream builds the skills of each minion with an empty
//! modifier store (`CalcPerform.lua:1276-1283`), so only the skill and the supports of its
//! summoner scale them. The effects on the minions themselves are not here.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatTag};
use pob_data_gen::game_data::GameDataBundle;

use super::curses::Curse;
use super::{BuffCollector, merge_mod, scale_one, skill_cfg, stacks};
use crate::calc::setup::Env;
use crate::calc::skill::minions::{
    MinionKind, Origin, minion_level, minion_skills, stat_set_index,
};
use crate::calc::skill::{self, BuildOptions, GlobalMod, MainSkill, MinionUse, SkillSetup};

/// The skill that summons a minion: the skill, its setup, and its level.
pub(super) struct Summon<'a> {
    pub(super) main: &'a MainSkill<'a>,
    pub(super) setup: &'a SkillSetup,
    pub(super) level: u32,
}

/// A buff of a skill: its global modifiers of one type and name (`activeSkill.buffList`).
struct Buff {
    name: String,
    effect_type: String,
    mods: Vec<GlobalMod>,
}

impl Buff {
    /// The buffs of the global modifiers, in the order of their first modifier.
    fn group(globals: Vec<GlobalMod>) -> Vec<Self> {
        let mut buffs: Vec<Self> = Vec::new();
        for gm in globals {
            let same = |buff: &&mut Self| {
                buff.effect_type == gm.effect_type && buff.name == gm.effect_name
            };
            if let Some(buff) = buffs.iter_mut().find(same) {
                buff.mods.push(gm);
            } else {
                buffs.push(Self {
                    name: gm.effect_name.clone(),
                    effect_type: gm.effect_type.clone(),
                    mods: vec![gm],
                });
            }
        }
        buffs
    }

    /// The `GlobalEffect` tag of the first modifier.
    fn global_tag(&self) -> Option<&StatTag> {
        let first = self.mods.first()?;
        first
            .raw_tags
            .iter()
            .find(|tag| tag.tag_type == "GlobalEffect")
    }

    fn modifiers(&self) -> impl Iterator<Item = Mod> + '_ {
        self.mods.iter().map(|gm| gm.modifier.clone())
    }
}

/// A skill that a minion uses (`activeMinionSkill`).
struct Cast<'a> {
    player: &'a Env<'a>,
    skill_db: &'a ModDB<'a>,
    cfg: &'a EvalConfig,
    setup: &'a SkillSetup,
    /// The name of a spectre, which is the source of its auras (`setSpectreSource`).
    spectre: Option<&'a str>,
}

impl Cast<'_> {
    fn sum(&self, names: &[&str]) -> f64 {
        self.skill_db.sum(ModType::Inc, names, self.cfg)
    }

    fn more(&self, names: &[&str]) -> f64 {
        self.skill_db.more(names, self.cfg)
    }

    /// `(1 + inc / 100) * more` of `names`.
    fn effect(&self, names: &[&str]) -> f64 {
        (1.0 + self.sum(names) / 100.0) * self.more(names)
    }

    /// `calcLib.mod(skillModList, skillCfg, "Magnitude")`.
    fn magnitude(&self) -> f64 {
        self.effect(&["Magnitude"])
    }

    fn data(&self, key: &str) -> bool {
        self.setup.data.get(key).is_some_and(|value| *value != 0.0)
    }

    /// The source of the auras of a spectre.
    fn aura_source(&self, name: &str) -> Option<String> {
        self.spectre
            .map(|minion| format!("Spectre:{name} - {minion}"))
    }
}

/// Adds the effects of the skills of the minion `kind` of `summon`.
pub(super) fn collect(
    env: &Env,
    summon: &Summon<'_>,
    kind: &MinionKind<'_>,
    (data, constants): (&GameDataBundle, &Poe2Constants),
    collector: &mut BuffCollector,
) {
    let level = minion_level(env, summon.setup, summon.level, constants);
    let choice = summon.main.gem.map(|gem| &gem.minion);
    let spectre = (kind.origin == Origin::Spectre).then_some(kind.def.name.as_str());
    let skills = minion_skills(kind, summon.setup, data);
    for (index, minion_skill) in skills.into_iter().enumerate() {
        let minion = MinionUse {
            summon: summon.main.skill,
            summon_types: &summon.setup.types,
            level,
            stat_set_index: stat_set_index(summon.main.skill, (index, minion_skill), choice),
        };
        let options = BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: Some(minion),
            granted_by_support: false,
            level_db: &env.db,
        };
        let group_gems = summon.main.group_gems;
        let mut setup = skill::build_skill(
            minion_skill,
            None,
            group_gems,
            data,
            constants,
            0.0,
            options,
        );
        let buffs = Buff::group(std::mem::take(&mut setup.global_mods));
        if buffs.is_empty() {
            continue;
        }
        let cfg = EvalConfig {
            summon_skill_name: setup.summon_name.clone(),
            ..skill_cfg(minion_skill, &setup.types)
        };
        let mut db = ModDB::new();
        db.add_list(&setup.mods);
        // The skill data of the player comes first (`CalcActiveSkill.lua:921-926`).
        setup.apply_skill_data(&env.db, &cfg);
        setup.apply_skill_data(&db, &cfg);
        let cast = Cast {
            player: env,
            skill_db: &db,
            cfg: &cfg,
            setup: &setup,
            spectre,
        };
        let enabled = cast.data("enable");
        for buff in &buffs {
            match buff.effect_type.as_str() {
                "Buff" if enabled && cast.data("buffAllies") => ally_buff(&cast, buff, collector),
                "Aura" if enabled => aura(&cast, buff, collector),
                "Curse" if enabled => curse(&cast, buff, collector),
                "Debuff" | "AuraDebuff" => debuff(&cast, buff, collector),
                _ => {}
            }
        }
    }
}

/// A buff that the skill gives to the allies of the minion (`buff.applyAllies`,
/// `CalcPerform.lua:2680-2697`). The empty store of the minion does not change its effect.
fn ally_buff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let player = cast.player;
    if !player.mode.buffs() {
        return;
    }
    let none = EvalConfig::default();
    let active = buff.mods.first().is_some_and(|gm| gm.from_active_skill);
    let names = ["BuffEffect", "BuffEffectOnPlayer"];
    let own = ["BuffEffectOnSelf"];
    let (inc, more) = if active {
        (cast.sum(&names), cast.more(&names))
    } else {
        (0.0, 1.0)
    };
    let inc = inc + player.db.sum(ModType::Inc, &own, &none);
    let more = more * player.db.more(&own, &none) * cast.magnitude();
    let mult = (1.0 + inc / 100.0) * more;
    let entry = collector.by_name.entry(buff.name.clone()).or_default();
    for m in buff.modifiers() {
        merge_mod(entry, scale_one(player, m, mult));
    }
    // Upstream merges the modifiers without the effect as well.
    for m in buff.modifiers() {
        merge_mod(entry, m);
    }
    collector.affected.insert(buff.name.replace(' ', ""));
}

/// An aura of the minion on the player, and its export (`CalcPerform.lua:2723-2784`).
fn aura(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let player = cast.player;
    if !player.mode.buffs() {
        return;
    }
    let name = &buff.name;
    let affected = name.replace(' ', "");
    let none = EvalConfig::default();
    let takes = !player.db.flag(&["AlliesAurasCannotAffectSelf"], &none)
        && !collector.affected.contains(&affected);
    let source = cast.aura_source(name);
    let with_source = |m: Mod| match &source {
        Some(source) => m.with_source(source),
        None => m,
    };
    if takes {
        let own = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
        let names = [
            "AuraEffect",
            "BuffEffect",
            "BuffEffectOnPlayer",
            "AuraBuffEffect",
        ];
        let inc = cast.sum(&names) + player.db.sum(ModType::Inc, &own, cast.cfg);
        let more = cast.more(&["AuraEffect", "BuffEffect", "AuraBuffEffect"])
            * player.db.more(&own, cast.cfg)
            * cast.magnitude();
        let mult = (1.0 + inc / 100.0) * more;
        let ally = collector.party.aura_effect(name);
        if ally.is_none_or(|effect| effect / 100.0 <= mult) {
            let entry = collector.by_name.entry(name.clone()).or_default();
            for m in buff.modifiers() {
                merge_mod(entry, with_source(scale_one(player, m, mult)));
            }
            collector.affected.insert(affected);
            collector.auras.insert(name.clone());
        }
    }
    if let Some(exports) = &mut collector.exports {
        let mult = cast.effect(&["AuraEffect", "BuffEffect"]) * cast.magnitude();
        exports.add_minion_aura(name, mult, (&buff.mods, source.as_deref()));
    }
}

/// A curse of the minion (`CalcPerform.lua:2824-2836`).
fn curse(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let player = cast.player;
    let none = EvalConfig::default();
    let types = &cast.setup.types;
    let hexproof = player.enemy_db.flag(&["Hexproof"], &none);
    if !player.mode.effective() || hexproof && !types.contains("Mark") {
        return;
    }
    let enemy = &player.enemy_db;
    let inc = cast.sum(&["CurseEffect"]) + enemy.sum(ModType::Inc, &["CurseEffectOnSelf"], &none);
    let more =
        cast.more(&["CurseEffect"]) * enemy.more(&["CurseEffectOnSelf"], &none) * cast.magnitude();
    let mult = (1.0 + inc / 100.0) * more;
    let mods = buff.modifiers().map(|m| scale_one(player, m, mult));
    let curse = Curse::of_minion(&buff.name, types.contains("Aura"), mods.collect());
    collector.minion_curses.push(curse);
}

/// A debuff or an aura debuff of the minion on the enemy (`CalcPerform.lua:2837-2883`).
fn debuff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let data_count = cast.setup.data.get("stackCount").copied();
    let stacks = stacks::stack_count(buff.global_tag(), data_count, |var| {
        let name = format!("Multiplier:{var}");
        cast.skill_db.sum(ModType::Base, &[name.as_str()], cast.cfg)
    });
    if !cast.player.mode.effective() || stacks <= 0.0 {
        return;
    }
    let name = &buff.name;
    let mult = if buff.effect_type == "AuraDebuff" {
        aura_debuff_mult(cast, buff, collector)
    } else {
        cast.effect(&["DebuffEffect"])
    };
    collector.enemy_affected.insert(name.replace(' ', ""));
    let entry = collector.debuffs.entry(name.clone()).or_default();
    for m in buff.modifiers() {
        merge_mod(entry, scale_one(cast.player, m, mult * stacks));
    }
    if let Some(count) = data_count {
        let stack = Mod::number(&format!("Multiplier:{name}Stack"), ModType::Base, count);
        merge_mod(entry, stack.with_source(name));
    }
}

/// The effect of an aura debuff. 0 when the auras of the minion only affect it, when the enemy
/// already has the debuff, or when a party member has a stronger one.
fn aura_debuff_mult(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) -> f64 {
    if cast
        .skill_db
        .flag(&["SelfAurasOnlyAffectYou"], &EvalConfig::default())
    {
        return 0.0;
    }
    let mult = cast.effect(&["AuraEffect", "BuffEffect", "DebuffEffect"]) * cast.magnitude();
    let name = &buff.name;
    if collector.enemy_affected.contains(&name.replace(' ', "")) {
        return 0.0;
    }
    if let Some(exports) = &mut collector.exports {
        exports.add_minion_aura_debuff(name, mult, &buff.mods);
    }
    let ally = collector
        .party
        .aura_debuffs
        .iter()
        .find(|a| a.name == *name);
    if ally.is_some_and(|ally| ally.effect / 100.0 > mult) {
        return 0.0;
    }
    mult
}
