//! Persistent Spirit buffs, heralds, auras, and active-skill self-buffs (`CalcPerform.lua`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::config;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::{self, GlobalMod};

/// Buffs collected across enabled skill groups, keyed by buff name.
#[derive(Default)]
struct BuffCollector {
    by_name: BTreeMap<String, Vec<Mod>>,
    heralds: BTreeSet<String>,
    auras: BTreeSet<String>,
    affected: BTreeSet<String>,
    curses: BTreeMap<String, Vec<Mod>>,
    marks: BTreeMap<String, Vec<Mod>>,
    debuffs: BTreeMap<String, Vec<Mod>>,
}

/// Applies `Buff` and `Aura` `GlobalEffect` modifiers from enabled skill groups to `env.db`.
pub(super) fn apply_buffs(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) {
    let mut collector = BuffCollector::default();
    for group in skill::active_groups(doc) {
        collect_group(env, group, data, constants, &mut collector);
    }
    commit_buffs(env, collector);
}

fn collect_group(
    env: &Env,
    group: &SkillGroup,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    for gem in group.gems.iter().filter(|g| g.enabled) {
        for (effect, enabled) in granted_effects(data, gem) {
            if !enabled || effect.is_support {
                continue;
            }
            collect_skill(env, effect, gem, &group.gems, data, constants, collector);
        }
    }
}

fn granted_effects<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Vec<(&'a SkillDef, bool)> {
    let Some(primary) = skill::gem_skill(data, gem) else {
        return Vec::new();
    };
    let mut list = vec![(primary, gem.enable_global1)];
    if let Some(def) = skill::gem_def(data, gem) {
        for (idx, id) in def.additional_granted_effect_ids.iter().enumerate() {
            if let Some(extra) = data.skill_by_id(id) {
                let enabled = if idx == 0 { gem.enable_global2 } else { true };
                list.push((extra, enabled));
            }
        }
    }
    list
}

fn build_skill_for_group(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collect_globals: bool,
) -> (skill::SkillSetup, f64) {
    let mut base_types: BTreeSet<String> = effect.skill_types.iter().cloned().collect();
    let _ = skill::link_supports(group_gems, data, &mut base_types);
    let base_cfg = skill_cfg(effect, &base_types);
    let level_bonus = env.db.sum(ModType::Base, &["GemLevel"], &base_cfg);
    let setup = skill::build_skill(
        effect,
        Some(gem),
        group_gems,
        data,
        constants,
        level_bonus,
        collect_globals,
    );
    (setup, level_bonus)
}

struct BuffSkip {
    buff_not_player: bool,
    aura_cannot_affect_self: bool,
}

fn collect_skill(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    let (setup, _) = build_skill_for_group(env, effect, gem, group_gems, data, constants, true);
    if setup.global_mods.is_empty() {
        return;
    }
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    if setup.types.contains("Herald") {
        collector.heralds.insert(effect.name.clone());
    }
    let skip = BuffSkip {
        buff_not_player: setup.data.get("buffNotPlayer").is_some_and(|v| *v != 0.0),
        aura_cannot_affect_self: setup
            .data
            .get("auraCannotAffectSelf")
            .is_some_and(|v| *v != 0.0),
    };
    for gm in setup.global_mods {
        apply_global_mod(env, &skill_db, &cfg, &setup.types, gm, &skip, collector);
    }
}

fn apply_curse_global(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    collector: &mut BuffCollector,
) {
    let is_mark = types.contains("Mark");
    let is_aura = types.contains("Aura");
    if is_aura && env.db.flag(&["SelfAurasOnlyAffectYou"], cfg) {
        return;
    }
    let mult = curse_multiplier(env, skill_db, cfg, is_mark, is_aura);
    let scaled = scale_one(env, gm.modifier, mult);
    let map = if is_mark {
        &mut collector.marks
    } else {
        &mut collector.curses
    };
    merge_mod(map.entry(gm.effect_name).or_default(), scaled);
}

fn apply_global_mod(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    skip: &BuffSkip,
    collector: &mut BuffCollector,
) {
    let cond_ok = gm.effect_cond.as_deref().is_none_or(|cond| {
        config::has_condition(env, cond, cfg)
            || env.enemy_db.state.conditions.get(cond) == Some(&true)
            || env.enemy_db.flag(&[&format!("Condition:{cond}")], cfg)
    });
    if !cond_ok {
        return;
    }
    match gm.effect_type.as_str() {
        "Buff" | "Aura" => {
            let skip_player = gm.apply_not_player
                || (gm.effect_type == "Buff" && gm.from_active_skill && skip.buff_not_player)
                || (gm.effect_type == "Aura" && skip.aura_cannot_affect_self);
            if skip_player {
                return;
            }
            let mult = buff_multiplier(skill_db, cfg, &gm);
            let scaled = scale_one(env, gm.modifier, mult);
            let entry = collector.by_name.entry(gm.effect_name.clone()).or_default();
            merge_mod(entry, scaled);
            collector.affected.insert(gm.effect_name.replace(' ', ""));
            if gm.effect_type == "Aura" && !types.contains("AuraAffectsEnemies") {
                collector.auras.insert(gm.effect_name);
            }
        }
        "Curse" => apply_curse_global(env, skill_db, cfg, types, gm, collector),
        "Debuff" => {
            let mult = (1.0 + skill_db.sum(ModType::Inc, &["DebuffEffect"], cfg) / 100.0)
                * skill_db.more(&["DebuffEffect"], cfg);
            let scaled = scale_one(env, gm.modifier, mult.max(0.0));
            let entry = collector.debuffs.entry(gm.effect_name).or_default();
            merge_mod(entry, scaled);
        }
        _ => {}
    }
}

fn curse_multiplier(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    is_mark: bool,
    is_aura: bool,
) -> f64 {
    let enemy_cfg = EvalConfig::default();
    let mut inc = skill_db.sum(ModType::Inc, &["CurseEffect", "CurseEffectiveness"], cfg)
        + env
            .enemy_db
            .sum(ModType::Inc, &["CurseEffectOnSelf"], &enemy_cfg);
    if is_aura {
        inc += skill_db.sum(ModType::Inc, &["AuraEffect"], cfg);
    }
    let mut more = skill_db.more(&["CurseEffect", "CurseEffectiveness"], cfg)
        * (1.0 + skill_db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
        * skill_db.more(&["Magnitude"], cfg);
    if is_mark {
        inc += skill_db.sum(ModType::Inc, &["MarkEffect"], cfg);
        more *= skill_db.more(&["MarkEffect"], cfg);
    } else {
        more *= env.enemy_db.more(&["CurseEffectOnSelf"], &enemy_cfg);
    }
    ((1.0 + inc / 100.0) * more).max(0.0)
}

fn skill_cfg(skill: &SkillDef, types: &BTreeSet<String>) -> EvalConfig {
    EvalConfig {
        keyword_flags: skill::keyword_flags_for_types(types),
        skill_name: Some(skill.name.clone()),
        skill_id: Some(skill.id.clone()),
        skill_types: types.iter().map(|t| skill::skill_type_id(t)).collect(),
        ..EvalConfig::default()
    }
}

fn buff_multiplier(skill_db: &ModDB<'_>, cfg: &EvalConfig, gm: &GlobalMod) -> f64 {
    let effect_key = format!("{}Effect", gm.effect_name.replace(' ', ""));
    let (inc, more) = if gm.effect_type == "Aura" {
        let names = [
            "AuraEffect",
            "BuffEffect",
            "BuffEffectOnSelf",
            "AuraEffectOnSelf",
            "AuraBuffEffect",
            "SkillAuraEffectOnSelf",
        ];
        (
            skill_db.sum(ModType::Inc, &names, cfg),
            skill_db.more(&names, cfg),
        )
    } else {
        let inc_names = [
            "BuffEffect",
            "BuffEffectOnSelf",
            "BuffEffectOnPlayer",
            effect_key.as_str(),
        ];
        let more_names = ["BuffEffect", "BuffEffectOnSelf"];
        (
            skill_db.sum(ModType::Inc, &inc_names, cfg),
            skill_db.more(&more_names, cfg),
        )
    };
    let mag = (1.0 + skill_db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
        * skill_db.more(&["Magnitude"], cfg);
    ((1.0 + inc / 100.0) * more * mag).max(0.0)
}

fn scale_one(env: &Env, modifier: Mod, mult: f64) -> Mod {
    if (mult - 1.0).abs() < 1e-12 {
        return modifier;
    }
    let name = modifier.name.clone();
    let mut temp = ModDB::with_parent(&env.db);
    temp.scale_add_list(&[modifier], mult);
    let mut out = None;
    temp.visit_mods(&name, &mut |m| {
        out = Some(m.clone());
    });
    out.unwrap_or_else(|| Mod::number(&name, ModType::Base, 0.0))
}

pub(in crate::calc) fn merge_mod(dest: &mut Vec<Mod>, candidate: Mod) {
    if candidate.mod_type != ModType::List
        && let Some(existing) = dest.iter_mut().find(|m| {
            m.name == candidate.name
                && m.mod_type == candidate.mod_type
                && m.flags == candidate.flags
                && m.keyword_flags == candidate.keyword_flags
                && m.tags == candidate.tags
        })
    {
        if let (ModValue::Number(cur), ModValue::Number(new)) = (&existing.value, &candidate.value)
            && *new > *cur
        {
            *existing = candidate;
        }
        return;
    }
    dest.push(candidate);
}

fn commit_buffs(env: &mut Env, collector: BuffCollector) {
    for mods in collector.by_name.into_values() {
        env.db.add_list(&mods);
    }
    for name in collector.affected {
        env.db
            .state
            .set_condition(&format!("AffectedBy{name}"), true);
    }
    if !collector.heralds.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "Herald count is tiny.")]
        let count = collector.heralds.len() as f64;
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier("Herald", count);
    }
    if !collector.auras.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "Aura count is tiny.")]
        let count = collector.auras.len() as f64;
        env.db.state.set_condition("AffectedByAura", true);
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    for mods in collector.debuffs.into_values() {
        env.enemy_db.add_list(&mods);
    }
    let cfg = EvalConfig::default();
    let hexproof =
        env.enemy_db.flag(&["Hexproof"], &cfg) && !env.db.flag(&["CursesIgnoreHexproof"], &cfg);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Curse limit is small."
    )]
    let curse_limit = if hexproof {
        0
    } else if env.db.flag(&["CurseLimitIsMaximumPowerCharges"], &cfg) {
        env.db.combine(&["PowerChargesMax"], &cfg).max(0.0) as usize
    } else {
        env.db
            .sum(ModType::Base, &["EnemyCurseLimit"], &cfg)
            .max(0.0) as usize
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Mark limit is small."
    )]
    let mark_limit = env
        .db
        .sum(ModType::Base, &["EnemyMarkLimit"], &cfg)
        .max(0.0) as usize;
    let applied_curses: Vec<_> = collector.curses.into_values().take(curse_limit).collect();
    let applied_marks: Vec<_> = collector.marks.into_values().take(mark_limit).collect();
    #[expect(clippy::cast_precision_loss, reason = "Curse count is small.")]
    let curse_count = applied_curses.len() as f64;
    env.db.state.set_multiplier("CurseOnEnemy", curse_count);
    if !applied_curses.is_empty() || !applied_marks.is_empty() {
        env.enemy_db.state.set_condition("Cursed", true);
        if !applied_marks.is_empty() {
            env.enemy_db.state.set_condition("Marked", true);
        }
        for mods in applied_curses.into_iter().chain(applied_marks) {
            env.enemy_db.add_list(&mods);
        }
    }
}

/// Spirit that the enabled persistent skills reserve (`SpiritReserved` upstream).
pub(super) fn reserve_spirit(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    out: &mut CalcOutput,
) {
    let groups = skill::active_groups(doc);
    if groups.is_empty() && skill::active_skill_set(doc).is_none() {
        return;
    }
    let (flat_reserved, pct_reserved) = groups
        .into_iter()
        .map(|group| group_spirit_reserved(env, group, data, constants))
        .fold((0.0, 0.0), |(fa, pa), (fb, pb)| (fa + fb, pa + pb));
    let total = out.number("Spirit").unwrap_or(0.0);
    let reserved = flat_reserved + (total * pct_reserved / 100.0).ceil();
    out.set("SpiritReserved", reserved.min(total.max(0.0)));
    out.set("SpiritUnreserved", total - reserved);
    if total > 0.0 {
        out.set(
            "SpiritReservedPercent",
            (reserved / total * 100.0).min(100.0),
        );
        out.set(
            "SpiritUnreservedPercent",
            (total - reserved) / total * 100.0,
        );
    }
}

fn effect_spirit_reserved(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> (f64, f64) {
    let (setup, level_bonus) =
        build_skill_for_group(env, effect, gem, group_gems, data, constants, false);
    if !setup.types.contains("HasReservation") || setup.types.contains("ReservationBecomesCost") {
        return (0.0, 0.0);
    }
    let level = skill::gem_level(effect, Some(gem), level_bonus + setup.support_level_bonus);
    let lvl = skill::level_def(effect, level);
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    let base_flat = setup
        .data
        .get("spiritReservationFlat")
        .copied()
        .unwrap_or_else(|| {
            lvl.and_then(|l| l.reservation.get("spiritReservationFlat").copied())
                .unwrap_or(0.0)
        })
        + skill_db.sum(ModType::Base, &["ExtraSpirit"], &cfg);
    let base_percent = setup
        .data
        .get("spiritReservationPercent")
        .copied()
        .unwrap_or_else(|| {
            lvl.and_then(|l| l.reservation.get("spiritReservationPercent").copied())
                .unwrap_or(0.0)
        });
    let mult = (skill_db.more(&["ReservationMultiplier"], &cfg) * 10000.0).floor() / 10000.0;
    let res_more = skill_db.more(&["SpiritReserved", "Reserved"], &cfg);
    let res_inc = skill_db.sum(ModType::Inc, &["SpiritReserved", "Reserved"], &cfg);
    let eff = skill_db
        .sum(
            ModType::Inc,
            &["SpiritReservationEfficiency", "ReservationEfficiency"],
            &cfg,
        )
        .max(-100.0);
    let eff_more = skill_db.more(
        &["SpiritReservationEfficiency", "ReservationEfficiency"],
        &cfg,
    );
    let can_reserve = res_more > 0.0 && res_inc > -100.0 && eff > -100.0 && eff_more > 0.0;
    let mut reserved_flat = if let Some(forced) = setup.data.get("spiritReservationFlatForced") {
        *forced
    } else if can_reserve && base_flat * mult != 0.0 {
        ((base_flat * mult) * (100.0 + res_inc) / 100.0 * res_more / (1.0 + eff / 100.0) / eff_more)
            .round()
            .max(0.0)
    } else {
        0.0
    };
    let reserved_percent = if let Some(forced) = setup.data.get("spiritReservationPercentForced") {
        *forced
    } else if can_reserve && base_percent * mult != 0.0 {
        let val = (base_percent * mult) * (100.0 + res_inc) / 100.0 * res_more
            / (1.0 + eff / 100.0)
            / eff_more;
        ((val * 100.0).round() / 100.0).max(0.0)
    } else {
        0.0
    };
    if setup.types.contains("MultipleReservation") {
        let free = skill_db.sum(ModType::Base, &["MinionFreeSpiritCount"], &cfg);
        let count = (f64::from(gem.count.max(1)) - free).max(0.0);
        reserved_flat *= count;
    }
    (reserved_flat, reserved_percent)
}

fn group_spirit_reserved(
    env: &Env,
    group: &SkillGroup,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> (f64, f64) {
    let mut flat_total = 0.0;
    let mut pct_total = 0.0;
    for gem in group.gems.iter().filter(|g| g.enabled) {
        for (effect, enabled) in granted_effects(data, gem) {
            if !enabled || effect.is_support {
                continue;
            }
            let (f, p) = effect_spirit_reserved(env, effect, gem, &group.gems, data, constants);
            flat_total += f;
            pct_total += p;
        }
    }
    (flat_total, pct_total)
}
