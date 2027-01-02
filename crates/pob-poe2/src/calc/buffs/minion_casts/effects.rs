//! Buff, aura, curse, and debuff application for skills cast by minions
//! (`CalcPerform.lua:2681-2885`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::{Buff, Cast, mod_effect};
use crate::calc::buffs::curses::Curse;
use crate::calc::buffs::{BuffCollector, merge_mod, scale_in, scale_one, stacks};
use crate::calc::skill::minions::list_entry_mod;
use crate::calc::skill::totems;

/// A buff of a minion skill on the player and on the main minion (`CalcPerform.lua:2681-2722`).
pub(super) fn apply_buff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    if !cast.player.mode.buffs() {
        return;
    }
    let active = buff.is_active_skill_buff();
    let apply_allies = active && cast.data("buffAllies");
    let apply_minions = buff.apply_minions() || (active && cast.data("buffMinions"));
    if apply_allies {
        ally_buff(cast, buff, collector);
    }
    minion_buff(cast, buff, apply_allies, apply_minions, collector);
}

/// A buff that the skill gives to the player (`buff.applyAllies`, `CalcPerform.lua:2685-2697`).
fn ally_buff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    let player = cast.player;
    let none = EvalConfig::default();
    let (store, cfg) = if buff.is_active_skill_buff() {
        (cast.skill_db, cast.cfg)
    } else {
        (cast.casting_db, &none)
    };
    let names = ["BuffEffect", "BuffEffectOnPlayer"];
    let own = ["BuffEffectOnSelf"];
    let inc = store.sum(ModType::Inc, &names, cfg) + player.db.sum(ModType::Inc, &own, &none);
    let more = store.more(&names, cfg) * player.db.more(&own, &none) * cast.magnitude();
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

/// A buff that the skill gives to the main minion (`CalcPerform.lua:2704-2721`).
fn minion_buff(
    cast: &Cast<'_>,
    buff: &Buff,
    apply_allies: bool,
    apply_minions: bool,
    collector: &mut BuffCollector,
) {
    let env_minion_check = cast.env_minion_visible() && (cast.is_main_minion || apply_allies);
    if !(apply_minions || env_minion_check) {
        return;
    }
    if env_minion_check {
        let affected = buff.name.replace(' ', "");
        collector.minion_affected.insert(affected.clone());
        collector
            .minion_cast_buffs
            .conditions
            .insert(format!("AffectedBy{affected}"));
    }
    let none = EvalConfig::default();
    let (store, cfg) = if buff.is_active_skill_buff() {
        (cast.skill_db, cast.cfg)
    } else {
        (cast.casting_db, &none)
    };
    let names: &[&str] = if cast.is_main_minion {
        &["BuffEffect", "BuffEffectOnSelf"]
    } else {
        &["BuffEffect"]
    };
    let inc = store.sum(ModType::Inc, names, cfg);
    let more = store.more(names, cfg) * mod_effect(store, &["Magnitude"], cfg);
    let mult = (1.0 + inc / 100.0) * more;
    let scale_db = cast.env_minion.unwrap_or(cast.casting_db);
    let entry = collector
        .minion_cast_buffs
        .by_name
        .entry(buff.name.clone())
        .or_default();
    for m in buff.modifiers() {
        merge_mod(entry, scale_in(scale_db, m, mult));
    }
    for m in buff.modifiers() {
        merge_mod(entry, m);
    }
}

/// Extra modifiers of the auras of an actor (`ExtraAuraEffect`), with the same parameters added
/// together.
pub(in crate::calc::buffs) fn extra_aura_mods(
    casting_db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> Vec<Mod> {
    let mut mods: Vec<Mod> = Vec::new();
    for entry in casting_db.tabulate(Some(ModType::List), &["ExtraAuraEffect"], cfg) {
        let Some(candidate) = list_entry_mod(casting_db, entry.source_mod, cfg, "") else {
            continue;
        };
        if let Some(existing) = mods.iter_mut().find(|m| m.same_params(&candidate)) {
            if let (ModValue::Number(cur), ModValue::Number(add)) =
                (&mut existing.value, &candidate.value)
            {
                *cur += *add;
            }
        } else {
            mods.push(candidate);
        }
    }
    mods
}

fn with_optional_source(m: Mod, source: Option<&str>) -> Mod {
    match source {
        Some(source) => m.with_source(source),
        None => m,
    }
}

fn aura_beats_party(collector: &BuffCollector, name: &str, mult: f64) -> bool {
    collector
        .party
        .aura_effect(name)
        .is_none_or(|effect| effect / 100.0 <= mult)
}

/// An aura of the minion on the player, the main minion, totems, and export
/// (`CalcPerform.lua:2723-2823`).
pub(super) fn aura(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
    if !cast.player.mode.buffs() {
        return;
    }
    let kept = [
        "SelfAurasCannotAffectAllies",
        "SelfAurasOnlyAffectYou",
        "SelfAuraSkillsCannotAffectAllies",
    ];
    if cast.casting_db.flag(&kept, &EvalConfig::default()) {
        return;
    }
    let extra = extra_aura_mods(cast.casting_db, cast.cfg);
    let source = cast.aura_source(&buff.name);
    let source_ref = source.as_deref();
    player_aura(cast, buff, &extra, source_ref, collector);
    minion_aura(cast, buff, &extra, source_ref, collector);
    if let Some(exports) = &mut collector.exports {
        let mult = cast.effect(&["AuraEffect", "BuffEffect"]) * cast.magnitude();
        exports.add_minion_aura(&buff.name, mult, (&buff.mods, &extra, source_ref));
    }
    totem_aura(cast, buff, &extra, collector);
}

fn player_aura(
    cast: &Cast<'_>,
    buff: &Buff,
    extra: &[Mod],
    source: Option<&str>,
    collector: &mut BuffCollector,
) {
    let player = cast.player;
    let name = &buff.name;
    let affected = name.replace(' ', "");
    if player
        .db
        .flag(&["AlliesAurasCannotAffectSelf"], &EvalConfig::default())
        || collector.affected.contains(&affected)
    {
        return;
    }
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
    if !aura_beats_party(collector, name, mult) {
        return;
    }
    let entry = collector.by_name.entry(name.clone()).or_default();
    for m in buff.modifiers().chain(extra.iter().cloned()) {
        merge_mod(
            entry,
            with_optional_source(scale_one(player, m, mult), source),
        );
    }
    if let Some(rest) = name.strip_prefix("Vaal ") {
        collector.affected.insert(rest.replace(' ', ""));
    }
    collector.affected.insert(affected);
    collector.auras.insert(name.clone());
}

fn minion_aura(
    cast: &Cast<'_>,
    buff: &Buff,
    extra: &[Mod],
    source: Option<&str>,
    collector: &mut BuffCollector,
) {
    let Some(env_minion) = cast.env_minion else {
        return;
    };
    let name = &buff.name;
    let affected = name.replace(' ', "");
    if env_minion.flag(&["HiddenMonster"], &EvalConfig::default())
        || collector.minion_affected.contains(&affected)
        || (cast.is_main_minion && cast.summon_aura_cannot_affect_self)
    {
        return;
    }
    let own = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
    let names = ["AuraEffect", "BuffEffect"];
    let inc = cast.sum(&names) + env_minion.sum(ModType::Inc, &own, cast.cfg);
    let more = cast.more(&names) * env_minion.more(&own, cast.cfg) * cast.magnitude();
    let mult = (1.0 + inc / 100.0) * more;
    if !aura_beats_party(collector, name, mult) {
        return;
    }
    collector.minion_affected.insert(affected.clone());
    collector
        .minion_cast_buffs
        .conditions
        .insert(format!("AffectedBy{affected}"));
    collector
        .minion_cast_buffs
        .conditions
        .insert("AffectedByAura".to_owned());
    let entry = collector
        .minion_cast_buffs
        .by_name
        .entry(name.clone())
        .or_default();
    for m in buff.modifiers().chain(extra.iter().cloned()) {
        merge_mod(
            entry,
            with_optional_source(scale_in(env_minion, m, mult), source),
        );
    }
}

fn totem_aura(cast: &Cast<'_>, buff: &Buff, extra: &[Mod], collector: &mut BuffCollector) {
    if collector.totem_auras.contains_key(&buff.name) {
        return;
    }
    let dest = collector.totem_auras.entry(buff.name.clone()).or_default();
    let specter_source = cast.specter.map(|minion| format!("Spectre:{minion}"));
    for m in extra.iter().cloned().chain(buff.modifiers()) {
        let m = with_optional_source(m, specter_source.as_deref());
        totems::merge_totem_aura(&cast.player.db, cast.skill_db, cast.cfg, &m, dest);
    }
}

/// A curse of the minion (`CalcPerform.lua:2824-2836`).
pub(super) fn curse(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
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
    let curse = Curse::of_minion(
        cast.skill_id,
        &buff.name,
        types.contains("Aura"),
        mods.collect(),
    );
    collector.minion_curses.push(curse);
}

/// A debuff or an aura debuff of the minion on the enemy (`CalcPerform.lua:2837-2883`).
pub(super) fn debuff(cast: &Cast<'_>, buff: &Buff, collector: &mut BuffCollector) {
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
    let affected = name.replace(' ', "");
    collector.enemy_affected.insert(affected.clone());
    if cast.is_main_minion && cast.env_minion_visible() {
        collector.minion_affected.insert(affected.clone());
        collector
            .minion_cast_buffs
            .conditions
            .insert(format!("AffectedBy{affected}"));
    }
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
