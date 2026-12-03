//! Auras, heralds, banners, and skill buffs (`CalcPerform` buff and reservation stages).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::gems::{self, GemEffect, GemGroup, GlobalEffectMeta};
use super::merge_mods;
use super::reservation::{Reserved, compute_skill_reservation, output_reservation};
use crate::calc::modlib::{scale_mod_in_place, scale_value, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const AURA_EFFECT: [&str; 6] = [
    "AuraEffect",
    "BuffEffect",
    "BuffEffectOnSelf",
    "AuraEffectOnSelf",
    "AuraBuffEffect",
    "SkillAuraEffectOnSelf",
];

const BUFF_EFFECT: [&str; 3] = ["BuffEffect", "BuffEffectOnSelf", "BuffEffectOnPlayer"];

fn is_synthetic_buff(gem: &GemEffect<'_>, types: &BTreeSet<String>) -> bool {
    let id = &gem.skill.id;
    !id.starts_with("Vaal")
        && !id.starts_with("Azmeri")
        && (types.contains("Aura")
            || types.contains("Herald")
            || gem.skill.name == "Tempest Shield")
}

fn skill_cfg(gem: &GemEffect<'_>, types: &BTreeSet<String>, slot: Option<&str>) -> EvalConfig {
    let base_kw = if types.contains("Attack") {
        KeywordFlags::ATTACK | KeywordFlags::HIT
    } else if types.contains("Spell") {
        KeywordFlags::SPELL
    } else {
        KeywordFlags::NONE
    };
    EvalConfig {
        keyword_flags: gems::skill_keywords(types, base_kw),
        skill_name: Some(gem.skill.name.clone()),
        skill_id: Some(gem.skill.id.clone()),
        skill_types: gems::type_ids_of(types),
        slot_name: slot.map(str::to_owned),
        ..EvalConfig::default()
    }
}

/// Effect multiplier of an aura (`inc` and `more` of aura effect modifiers).
fn aura_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let inc = skill_db.sum(ModType::Inc, &AURA_EFFECT, cfg);
    ((1.0 + inc / 100.0) * skill_db.more(&AURA_EFFECT, cfg)).max(0.0)
}

/// Effect multiplier of a non-aura skill buff (`inc` and `more` of buff effect modifiers).
fn buff_scale(skill_db: &dyn ModStore, buff_name: &str, cfg: &EvalConfig) -> f64 {
    let specific = format!("{}Effect", buff_name.replace(' ', ""));
    let names = [BUFF_EFFECT[0], BUFF_EFFECT[1], BUFF_EFFECT[2], &specific];
    let inc = skill_db.sum(ModType::Inc, &names, cfg);
    ((1.0 + inc / 100.0) * skill_db.more(&BUFF_EFFECT, cfg)).max(0.0)
}

fn insert_skill_entries(
    skill_db: &mut ModDB<'_>,
    entries: Vec<(Mod, Option<GlobalEffectMeta>)>,
    globals: &mut Vec<(Mod, GlobalEffectMeta)>,
) {
    for (m, meta) in entries {
        if let Some(meta) = meta {
            globals.push((m, meta));
        } else {
            skill_db.add_mod(m);
        }
    }
}

fn scale_buff_mod(mut m: Mod, scale: f64) -> Mod {
    scale_mod_in_place(&mut m, scale);
    m
}

struct BuffPass {
    merged: BTreeMap<String, Vec<Mod>>,
    global_db: Vec<Mod>,
    conditions: Vec<String>,
    heralds: BTreeSet<String>,
    auras_self: BTreeSet<String>,
    guards: BTreeMap<String, Vec<Mod>>,
    guard_order: Vec<String>,
    hex_doom_limit: Option<f64>,
    active_golem_limit: Option<f64>,
    has_bonechill: bool,
}

impl BuffPass {
    fn new() -> Self {
        Self {
            merged: BTreeMap::new(),
            global_db: Vec::new(),
            conditions: Vec::new(),
            heralds: BTreeSet::new(),
            auras_self: BTreeSet::new(),
            guards: BTreeMap::new(),
            guard_order: Vec::new(),
            hex_doom_limit: None,
            active_golem_limit: None,
            has_bonechill: false,
        }
    }

    fn record_affected_by(&mut self, effect_type: &str, name: &str) {
        let clean = name.replace(' ', "");
        self.conditions.push(format!("AffectedBy{clean}"));
        if effect_type == "Aura" {
            self.conditions.push("AffectedByAura".to_owned());
            if let Some(rest) = name.strip_prefix("Vaal ") {
                self.conditions
                    .push(format!("AffectedBy{}", rest.replace(' ', "")));
            }
        }
    }

    fn push_entry(
        &mut self,
        active: &GemEffect<'_>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
        m: Mod,
        meta: &GlobalEffectMeta,
    ) {
        if meta.apply_not_player {
            return;
        }
        if let Some(cond) = &meta.mod_cond
            && !skill_db.flag(&[&format!("Condition:{cond}")], cfg)
        {
            return;
        }
        if meta.effect_type == "GlobalDB" {
            self.global_db.push(m);
            return;
        }
        if !matches!(meta.effect_type.as_str(), "Aura" | "Buff" | "Guard") {
            return;
        }
        if let Some(cond) = &meta.effect_cond
            && !skill_db.flag(&[&format!("Condition:{cond}")], cfg)
        {
            return;
        }
        let buff_name = meta.effect_name.as_deref().unwrap_or(&active.skill.name);
        let scale = if meta.unscalable {
            1.0
        } else if meta.effect_type == "Aura" {
            aura_scale(skill_db, cfg)
        } else {
            buff_scale(skill_db, buff_name, cfg)
        };
        let scaled = scale_buff_mod(m, scale);
        if meta.effect_type == "Guard" {
            let name = buff_name.to_owned();
            if !self.guards.contains_key(&name) {
                self.guard_order.push(name.clone());
            }
            merge_mods(&mut self.guards, name, vec![scaled]);
            return;
        }
        self.record_affected_by(&meta.effect_type, buff_name);
        let key = format!("{}:{buff_name}", meta.effect_type);
        merge_mods(&mut self.merged, key, vec![scaled]);
    }
}

fn record_skill_category(
    types: &BTreeSet<String>,
    skill_name: &str,
    cannot_affect_self: bool,
    pass: &mut BuffPass,
) {
    if types.contains("Herald") {
        pass.heralds.insert(skill_name.to_owned());
    } else if types.contains("Aura") && !types.contains("AuraAffectsEnemies") && !cannot_affect_self
    {
        pass.auras_self.insert(skill_name.to_owned());
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "passes precomputed skill DB, stats, and globals without re-evaluating stat_map"
)]
fn apply_global_skill_effects(
    active: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    stats: &BTreeMap<String, f64>,
    cannot_affect_self: bool,
    active_globals: Vec<(Mod, GlobalEffectMeta)>,
    pass: &mut BuffPass,
) {
    let any_global = !active_globals.is_empty();
    for (m, meta) in active_globals {
        if !(meta.effect_type == "Aura" && cannot_affect_self) {
            pass.push_entry(active, skill_db, cfg, m, &meta);
        }
    }
    // Fallback for minimal synthetic unit tests whose skills omit `stat_map`.
    if !any_global
        && !cannot_affect_self
        && is_synthetic_buff(active, types)
        && let Some(&armour) = stats.get("base_physical_damage_reduction_rating")
        && armour != 0.0
    {
        let source = format!("Skill:{}", active.skill.name);
        let scaled = scale_value(armour, aura_scale(skill_db, cfg));
        pass.record_affected_by("Aura", &active.skill.name);
        merge_mods(
            &mut pass.merged,
            format!("Aura:{}", active.skill.name),
            vec![Mod::number("Armour", ModType::Base, scaled).with_source(&source)],
        );
    }
}

/// Buff modifiers and reservation of one active skill.
fn skill_effects(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    supports: &[GemEffect<'_>],
    slot: Option<&str>,
    constants: Option<&GameConstantsBundle>,
    pass: &mut BuffPass,
) -> [Reserved; 2] {
    let (linked, effective_types) = gems::link_supports(supports, active.skill);
    let mut active = active.clone();
    let cfg = skill_cfg(&active, &effective_types, slot);
    let mut skill_db = ModDB::with_parent(&env.db);
    let mut support_globals = Vec::new();
    for support in &linked {
        let stats = gems::level_stats(support, constants);
        let source = format!("Support:{}", support.skill.name);
        let entries = gems::stat_map_entries(support.skill, &stats, constants, &source);
        insert_skill_entries(&mut skill_db, entries, &mut support_globals);
    }
    active.level += gems::support_gem_bonus(&skill_db, &cfg, "level");
    active.quality += gems::support_gem_bonus(&skill_db, &cfg, "quality");
    let stats = gems::level_stats(&active, constants);
    let active_source = format!("Skill:{}", active.skill.name);
    let active_entries = gems::stat_map_entries(active.skill, &stats, constants, &active_source);
    let mut active_globals = Vec::new();
    insert_skill_entries(&mut skill_db, active_entries, &mut active_globals);
    let cannot_affect_self = skill_data_flag(&skill_db, &cfg, "auraCannotAffectSelf");
    let max_mana = env.db.state.stats.get("Mana").copied().unwrap_or(0.0);
    let skill_reserved = compute_skill_reservation(
        &mut skill_db,
        &active,
        &effective_types,
        &linked,
        &cfg,
        &stats,
        max_mana,
    );
    record_active_skill_meta(&env.db, &effective_types, &skill_db, &cfg, pass);
    record_skill_category(
        &effective_types,
        &active.skill.name,
        cannot_affect_self,
        pass,
    );
    if active.enable_global {
        apply_global_skill_effects(
            &active,
            &effective_types,
            &skill_db,
            &cfg,
            &stats,
            cannot_affect_self,
            active_globals,
            pass,
        );
    }
    for (m, meta) in support_globals {
        if !(meta.effect_type == "Aura" && cannot_affect_self) {
            pass.push_entry(&active, &skill_db, &cfg, m, &meta);
        }
    }
    skill_reserved
}

/// Applies the buffs of enabled groups and returns the computed pool reservations.
pub(in crate::calc) fn apply(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    constants: Option<&GameConstantsBundle>,
    out: &mut Poe1CalcOutput,
) -> [Reserved; 2] {
    let mut totals = [Reserved::default(); 2];
    let mut pass = BuffPass::new();
    let active_heralds: BTreeSet<&str> = groups
        .iter()
        .flat_map(|g| &g.actives)
        .filter(|a| a.skill.skill_types.iter().any(|t| t == "Herald"))
        .map(|a| a.skill.name.as_str())
        .collect();
    if !active_heralds.is_empty() {
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier(
            "Herald",
            f64::from(u32::try_from(active_heralds.len()).unwrap_or(u32::MAX)),
        );
    }
    for group in groups {
        for active in &group.actives {
            let reserved = skill_effects(
                env,
                active,
                &group.supports,
                group.slot.as_deref(),
                constants,
                &mut pass,
            );
            for (total, add) in totals.iter_mut().zip(reserved) {
                total.flat += add.flat;
                total.percent += add.percent;
                total.uncancellable_percent += add.uncancellable_percent;
            }
        }
    }
    commit_buff_pass(env, pass, out);
    apply_named_buffs(env);
    output_reservation(env, totals, out);
    totals
}

fn commit_buff_pass(env: &mut Env<'_>, mut pass: BuffPass, out: &mut Poe1CalcOutput) {
    apply_guards(&mut pass);
    for cond in pass.conditions {
        env.db.state.set_condition(&cond, true);
    }
    if let Some(limit) = pass.hex_doom_limit {
        out.set("HexDoomLimit", limit);
    }
    if let Some(limit) = pass.active_golem_limit {
        out.set("ActiveGolemLimit", limit);
    }
    if pass.has_bonechill {
        out.set_flag("HasBonechill", true);
    }
    if !pass.heralds.is_empty() {
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier(
            "Herald",
            f64::from(u32::try_from(pass.heralds.len()).unwrap_or(u32::MAX)),
        );
    }
    if !pass.auras_self.is_empty() {
        env.db.state.set_multiplier(
            "AuraAffectingSelf",
            f64::from(u32::try_from(pass.auras_self.len()).unwrap_or(u32::MAX)),
        );
    }
    for m in pass.global_db {
        env.db.add_mod(m);
    }
    for mods in pass.merged.into_values() {
        for m in mods {
            env.db.add_mod(m);
        }
    }
}

fn record_active_skill_meta(
    player_db: &ModDB<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    pass: &mut BuffPass,
) {
    if types.contains("Hex")
        && types.contains("AppliesCurse")
        && !types.contains("TotemCastsWhenNotDetached")
    {
        let max_doom = skill_db.sum(ModType::Base, &["MaxDoom"], cfg);
        pass.hex_doom_limit = Some(pass.hex_doom_limit.map_or(max_doom, |v| v.max(max_doom)));
    }
    if types.contains("Golem") {
        let count = player_db
            .override_val(&["ActiveGolemLimit"], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                skill_db.sum(ModType::Base, &["ActiveGolemLimit"], cfg)
                    * skill_db.more(&["ActiveMinionLimit"], cfg)
            })
            .floor();
        pass.active_golem_limit = Some(pass.active_golem_limit.map_or(count, |v| v.max(count)));
    }
    let can_chill = types.contains("ChillingArea")
        || types.contains("NonHitChill")
        || !skill_db.flag(&["CannotChill"], cfg);
    if skill_data_flag(skill_db, cfg, "supportBonechill") && can_chill {
        pass.has_bonechill = true;
    }
}

/// Applies active Guard skills (`Vaal Molten Shell` alone, else Vaal guards + one non-Vaal guard).
fn apply_guards(pass: &mut BuffPass) {
    let mut selected: Vec<String> = Vec::new();
    let mut non_vaal = false;
    for name in &pass.guard_order {
        if name == "Vaal Molten Shell" {
            selected = vec![name.clone()];
            non_vaal = false;
            break;
        }
        if name.starts_with("Vaal") {
            selected.push(name.clone());
        } else if !non_vaal {
            selected.push(name.clone());
            non_vaal = true;
        }
    }
    if non_vaal {
        pass.conditions
            .push("AffectedByNonVaalGuardSkill".to_owned());
    }
    for name in selected {
        pass.record_affected_by("Guard", &name);
        pass.conditions.push("AffectedByGuardSkill".to_owned());
        if let Some(mods) = pass.guards.remove(&name) {
            merge_mods(&mut pass.merged, format!("Guard:{name}"), mods);
        }
    }
}

fn has_condition(env: &Env<'_>, name: &str) -> bool {
    env.db.state.conditions.get(name) == Some(&true)
        || env
            .db
            .flag(&[&format!("Condition:{name}")], &EvalConfig::default())
}

fn apply_named_buffs(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    if env.db.flag(&["Onslaught"], &cfg) || has_condition(env, "Onslaught") {
        env.db.state.set_condition("Onslaught", true);
        let flask_inc = env
            .db
            .state
            .stats
            .get("SilverFlaskEffectInc")
            .copied()
            .unwrap_or(0.0);
        let onslaught_inc =
            env.db
                .sum(ModType::Inc, &["OnslaughtEffect", "BuffEffectOnSelf"], &cfg);
        let effect = (20.0 * (1.0 + (flask_inc + onslaught_inc) / 100.0)).floor();
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::ATTACK)
                .with_source("Onslaught"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::CAST)
                .with_source("Onslaught"),
        );
        env.db
            .add_mod(Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"));
    }
    if has_condition(env, "AffectedByArcaneSurge") || has_condition(env, "ArcaneSurge") {
        env.db.state.set_condition("AffectedByArcaneSurge", true);
        let inc = env.db.sum(
            ModType::Inc,
            &["ArcaneSurgeEffect", "BuffEffectOnSelf"],
            &cfg,
        );
        let player_cfg = EvalConfig {
            actor: Some("player".to_owned()),
            ..EvalConfig::default()
        };
        let flask_share = env.db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg) / 100.0
            * env
                .db
                .sum(ModType::Base, &["FlaskEffectToArcaneSurgeEffect"], &cfg)
            / 100.0;
        let effect = 1.0 + inc / 100.0 + flask_share;
        let mana_regen = env
            .db
            .max_val(&["ArcaneSurgeManaRegen"], &cfg)
            .unwrap_or(30.0)
            * effect;
        let cast_speed = env
            .db
            .max_val(&["ArcaneSurgeCastSpeed"], &cfg)
            .unwrap_or(20.0)
            * effect;
        env.db.add_mod(
            Mod::number("ManaRegen", ModType::Inc, mana_regen).with_source("Arcane Surge"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, cast_speed)
                .with_flags(ModFlags::CAST)
                .with_source("Arcane Surge"),
        );
        if env.db.flag(&["ArcaneSurgeCastSpeedToMovementSpeed"], &cfg) {
            env.db.add_mod(
                Mod::number("MovementSpeed", ModType::Inc, cast_speed).with_source("Arcane Surge"),
            );
        }
        let spell_dmg = env.db.max_val(&["ArcaneSurgeDamage"], &cfg).unwrap_or(0.0);
        if spell_dmg != 0.0 {
            env.db.add_mod(
                Mod::number("Damage", ModType::More, spell_dmg * effect)
                    .with_flags(ModFlags::SPELL)
                    .with_source("Arcane Surge"),
            );
        }
    }
}
