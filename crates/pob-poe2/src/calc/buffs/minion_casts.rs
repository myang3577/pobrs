//! Buffs, auras, curses, and debuffs of the skills that the minions of the player use
//! (`CalcPerform.lua:2675-2890`). The effects on the main minion are not here.

use std::collections::BTreeSet;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatTag};
use pob_data_gen::game_data::GameDataBundle;

use super::curses::Curse;
use super::{BuffCollector, BuffEnvs, merge_mod, scale_one, stacks};
use crate::calc::offence::resolve_skill;
use crate::calc::setup::Env;
use crate::calc::skill::minions::{Minion, Origin};
use crate::calc::skill::{self, GlobalMod, MainSkill, SkillSetup};

/// Modifiers of the minion that keep its auras from its allies.
const KEEPS_AURAS: [&str; 3] = [
    "SelfAurasCannotAffectAllies",
    "SelfAurasOnlyAffectYou",
    "SelfAuraSkillsCannotAffectAllies",
];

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

    /// Whether the buff belongs to the active skill, not to a support (`buff.activeSkillBuff`).
    fn is_active_skill_buff(&self) -> bool {
        self.mods.first().is_some_and(|gm| gm.from_active_skill)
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
    minion: &'a Env<'a>,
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

    /// `calcLib.mod(skillModList, skillCfg, "Magnitude")`.
    fn magnitude(&self) -> f64 {
        (1.0 + self.sum(&["Magnitude"]) / 100.0) * self.more(&["Magnitude"])
    }

    fn data(&self, key: &str) -> bool {
        self.setup.data.get(key).is_some_and(|value| *value != 0.0)
    }

    /// A modifier of an aura, with the source that upstream gives the auras of a spectre.
    fn aura_source(&self, name: &str, m: Mod) -> Mod {
        match self.spectre {
            Some(minion) => m.with_source(&format!("Spectre:{name} - {minion}")),
            None => m,
        }
    }
}

/// Adds the effects of the skills of the minion that `main` summons.
pub(super) fn collect(
    envs: BuffEnvs<'_>,
    (main, slot): (&MainSkill<'_>, Option<&str>),
    doc: &BuildDocument,
    (data, constants): (&GameDataBundle, &Poe2Constants),
    collector: &mut BuffCollector,
) {
    let player = envs.skill;
    let Some(minion) = Minion::new((player, player), main, main.gem, slot, doc, data, constants)
    else {
        return;
    };
    let spectre = (minion.kind.origin == Origin::Spectre).then_some(minion.kind.def.name.as_str());
    for used in minion.active_skills() {
        let buffs = Buff::group(global_mods(&minion.env, &used, data, constants));
        if buffs.is_empty() {
            continue;
        }
        let resolved = resolve_skill(&minion.env, &used, None, data, constants);
        let mut skill_db = ModDB::with_parent(&minion.env.db);
        skill_db.add_list(&resolved.setup.mods);
        let cast = Cast {
            player: envs.apply,
            minion: &minion.env,
            skill_db: &skill_db,
            cfg: &resolved.cfg,
            setup: &resolved.setup,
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

/// The global modifiers of a skill of a minion.
fn global_mods(
    minion: &Env,
    used: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Vec<GlobalMod> {
    let mut setup = skill::build_skill(
        used.skill,
        None,
        used.group_gems,
        data,
        constants,
        f64::from(used.default_level.saturating_sub(1)),
        skill::BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: used.minion,
            granted_by_support: false,
            level_db: &minion.db,
        },
    );
    setup.apply_scalars(&minion.db);
    setup.global_mods
}

/// A buff that the skill gives to the allies of the minion (`buff.applyAllies`,
/// `CalcPerform.lua:2685-2696`).
fn ally_buff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let player = cast.player;
    if !player.mode.buffs() {
        return;
    }
    // The buff of the active skill reads the modifiers of the skill, else those of the minion.
    let none = EvalConfig::default();
    let (store, cfg): (&dyn ModStore, &EvalConfig) = if buff.is_active_skill_buff() {
        (cast.skill_db, cast.cfg)
    } else {
        (&cast.minion.db, &none)
    };
    let names = ["BuffEffect", "BuffEffectOnPlayer"];
    let inc = store.sum(ModType::Inc, &names, cfg)
        + player.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &none);
    let more =
        store.more(&names, cfg) * player.db.more(&["BuffEffectOnSelf"], &none) * cast.magnitude();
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
    let none = EvalConfig::default();
    if !player.mode.buffs() || cast.minion.db.flag(&KEEPS_AURAS, &none) {
        return;
    }
    let name = &buff.name;
    let affected = name.replace(' ', "");
    let takes = !player.db.flag(&["AlliesAurasCannotAffectSelf"], &none)
        && !collector.affected.contains(&affected);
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
                merge_mod(entry, cast.aura_source(name, scale_one(player, m, mult)));
            }
            collector.affected.insert(affected);
            collector.auras.insert(name.clone());
        }
    }
    if let Some(exports) = &mut collector.exports {
        let names = ["AuraEffect", "BuffEffect"];
        let mult = (1.0 + cast.sum(&names) / 100.0) * cast.more(&names) * cast.magnitude();
        let source = cast
            .spectre
            .map(|minion| format!("Spectre:{name} - {minion}"));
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

/// The number of stacks of a debuff (`CalcPerform.lua:2837-2847`).
fn stack_count(cast: &Cast<'_>, buff: &Buff) -> f64 {
    let data_count = cast.setup.data.get("stackCount").copied();
    stacks::stack_count(buff.global_tag(), data_count, |var| {
        let name = format!("Multiplier:{var}");
        cast.skill_db.sum(ModType::Base, &[name.as_str()], cast.cfg)
    })
}

/// A debuff or an aura debuff of the minion on the enemy (`CalcPerform.lua:2837-2883`).
fn debuff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let stacks = stack_count(cast, buff);
    if !cast.player.mode.effective() || stacks <= 0.0 {
        return;
    }
    let name = &buff.name;
    let mult = if buff.effect_type == "AuraDebuff" {
        aura_debuff_mult(cast, buff, collector)
    } else {
        (1.0 + cast.sum(&["DebuffEffect"]) / 100.0) * cast.more(&["DebuffEffect"])
    };
    collector.enemy_affected.insert(name.replace(' ', ""));
    let entry = collector.debuffs.entry(name.clone()).or_default();
    for m in buff.modifiers() {
        merge_mod(entry, scale_one(cast.player, m, mult * stacks));
    }
    if let Some(count) = cast.setup.data.get("stackCount").copied() {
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
    let names = ["AuraEffect", "BuffEffect", "DebuffEffect"];
    let mult = (1.0 + cast.sum(&names) / 100.0) * cast.more(&names) * cast.magnitude();
    let name = &buff.name;
    let affected: &BTreeSet<String> = &collector.enemy_affected;
    if affected.contains(&name.replace(' ', "")) {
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
