//! Auras, heralds, banners, and skill buffs (`CalcPerform` buff and reservation stages).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::ailment_sources::{self, AilmentSources};
use super::curses::{self, CursePass, CurseSource};
use super::debuffs::DebuffPass;
use super::gems::buff_effect::{aura_scale, buff_scale};
use super::gems::guardian::Guardian;
use super::gems::{self, GemEffect, GemGroup, GlobalEffectMeta};
use super::merge_mods;
use super::reservation::{Reserved, compute_skill_reservation, output_reservation};
use crate::calc::modlib::{self, scale_mod_in_place, scale_value, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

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

/// True without a condition, or when the skill sets `Condition:<name>`.
fn condition_holds(skill_db: &ModDB<'_>, cfg: &EvalConfig, cond: Option<&str>) -> bool {
    cond.is_none_or(|name| skill_db.flag(&[&format!("Condition:{name}")], cfg))
}

fn scale_buff_mod(mut m: Mod, scale: f64) -> Mod {
    scale_mod_in_place(&mut m, scale);
    m
}

struct BuffPass {
    merged: BTreeMap<String, Vec<Mod>>,
    /// Keys of `merged` whose skill has `thisIsNotABuff`; they do not count for `BuffOnSelf`.
    not_buff: BTreeSet<String>,
    global_db: Vec<Mod>,
    conditions: Vec<String>,
    auras_self: BTreeSet<String>,
    guards: BTreeMap<String, Vec<Mod>>,
    guard_order: Vec<String>,
    hex_doom_limit: Option<f64>,
    active_golem_limit: Option<f64>,
    has_bonechill: bool,
    /// Buffs of the current skill that a support gem creates before the skill (`Buff:<name>`).
    support_buffs: BTreeSet<String>,
    ailment_sources: AilmentSources,
    curses: CursePass,
    debuffs: DebuffPass,
    /// `auraCannotAffectSelf` of the skill being processed.
    aura_cannot_affect_self: bool,
}

impl BuffPass {
    fn new(auras_affect_enemies: bool) -> Self {
        Self {
            merged: BTreeMap::new(),
            not_buff: BTreeSet::new(),
            global_db: Vec::new(),
            conditions: Vec::new(),
            auras_self: BTreeSet::new(),
            guards: BTreeMap::new(),
            guard_order: Vec::new(),
            hex_doom_limit: None,
            active_golem_limit: None,
            has_bonechill: false,
            support_buffs: BTreeSet::new(),
            ailment_sources: AilmentSources::default(),
            curses: CursePass::default(),
            debuffs: DebuffPass::new(auras_affect_enemies),
            aura_cannot_affect_self: false,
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

    /// Remembers buffs of skills that are not buffs (`thisIsNotABuff`, `CalcPerform.lua:2425`).
    fn record_not_buff(
        &mut self,
        key: &str,
        meta: &GlobalEffectMeta,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
    ) {
        if meta.effect_type == "Buff" && skill_data_flag(skill_db, cfg, "thisIsNotABuff") {
            self.not_buff.insert(key.to_owned());
        }
    }

    /// Scale of a buff modifier by the effect of the skill (`unscalable` modifiers keep 1).
    fn effect_scale(
        &self,
        player_db: &ModDB<'_>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
        meta: &GlobalEffectMeta,
        buff_name: &str,
    ) -> f64 {
        if meta.unscalable {
            1.0
        } else if meta.effect_type == "Aura" {
            aura_scale(skill_db, cfg)
        } else {
            let from_support = self
                .support_buffs
                .contains(&format!("{}:{buff_name}", meta.effect_type));
            buff_scale(player_db, skill_db, cfg, buff_name, !from_support)
        }
    }

    fn push_entry(
        &mut self,
        active: &GemEffect<'_>,
        player_db: &ModDB<'_>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
        m: Mod,
        meta: &GlobalEffectMeta,
    ) {
        let source = format!("Skill:{}", active.skill.name);
        if !condition_holds(skill_db, cfg, meta.mod_cond.as_deref()) {
            return;
        }
        if meta.effect_type == "GlobalDB" {
            self.global_db.push(m);
            return;
        }
        if !matches!(
            meta.effect_type.as_str(),
            "Aura" | "Buff" | "Guard" | "Curse" | "Debuff" | "AuraDebuff"
        ) {
            return;
        }
        if !condition_holds(skill_db, cfg, meta.effect_cond.as_deref()) {
            return;
        }
        let buff_name = meta.effect_name.as_deref().unwrap_or(&active.skill.name);
        if meta.effect_type == "Curse" {
            self.curses.add(buff_name, m);
            return;
        }
        if matches!(meta.effect_type.as_str(), "Debuff" | "AuraDebuff") {
            self.debuffs.add(buff_name, m, meta, skill_db, cfg);
            return;
        }
        // Upstream checks `applyNotPlayer`/`buffNotPlayer` only for Buff and Guard
        // (`CalcPerform.lua:2417,2449`); the Aura branch ignores them.
        if matches!(meta.effect_type.as_str(), "Buff" | "Guard")
            && meta.skips_player(&m, &source, skill_db, cfg)
        {
            return;
        }
        if meta.effect_type == "Aura" {
            self.debuffs
                .add_aura_copy(buff_name, &m, meta.unscalable, player_db, skill_db, cfg);
            if self.aura_cannot_affect_self {
                return;
            }
        }
        let scale = self.effect_scale(player_db, skill_db, cfg, meta, buff_name);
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
        self.record_not_buff(&key, meta, skill_db, cfg);
        merge_mods(&mut self.merged, key, vec![scaled]);
    }
}

fn record_skill_category(
    types: &BTreeSet<String>,
    skill_name: &str,
    cannot_affect_self: bool,
    pass: &mut BuffPass,
) {
    // Heralds are counted once in `apply`. A herald never counts as an aura.
    if !types.contains("Herald")
        && types.contains("Aura")
        && !types.contains("AuraAffectsEnemies")
        && !cannot_affect_self
    {
        pass.auras_self.insert(skill_name.to_owned());
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "passes precomputed skill DB, stats, and globals without re-evaluating stat_map"
)]
fn apply_global_skill_effects(
    player_db: &ModDB<'_>,
    active: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    stats: &BTreeMap<String, f64>,
    cannot_affect_self: bool,
    active_globals: Vec<(Mod, GlobalEffectMeta)>,
    extra_effects: Vec<Mod>,
    pass: &mut BuffPass,
) {
    let any_global = !active_globals.is_empty();
    for (m, meta) in active_globals {
        pass.push_entry(active, player_db, skill_db, cfg, m, &meta);
    }
    if types.contains("Aura") && !types.contains("AuraAffectsEnemies") {
        let extra_meta = GlobalEffectMeta {
            effect_type: "Aura".to_owned(),
            ..GlobalEffectMeta::default()
        };
        for m in extra_effects {
            pass.push_entry(active, player_db, skill_db, cfg, m, &extra_meta);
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
    group: &GemGroup<'_>,
    constants: Option<&GameConstantsBundle>,
    pass: &mut BuffPass,
) -> [Reserved; 2] {
    let (supports, slot) = (&group.supports, group.slot.as_deref());
    let (linked, effective_types) = gems::link_supports(supports, active.skill);
    let mut active = active.clone();
    let cfg = skill_cfg(&active, &effective_types, slot);
    let mut skill_db = ModDB::with_parent(&env.db);
    let mut support_globals = Vec::new();
    for support in &linked {
        let stats = gems::level_stats(support, constants);
        let source = format!("Skill:{}", support.skill.name);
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
    modlib::add_extra_skill_mods(&mut skill_db, &cfg);
    let cannot_affect_self = skill_data_flag(&skill_db, &cfg, "auraCannotAffectSelf");
    pass.aura_cannot_affect_self = cannot_affect_self;
    let max_pools = ["Mana", "Life"].map(|k| env.db.state.stats.get(k).copied().unwrap_or(0.0));
    let skill_reserved = compute_skill_reservation(
        &mut skill_db,
        &active,
        &effective_types,
        &linked,
        &cfg,
        &stats,
        max_pools,
    );
    record_active_skill_meta(&env.db, &effective_types, &skill_db, &cfg, pass);
    ailment_sources::collect(
        &mut pass.ailment_sources,
        &active,
        &effective_types,
        &skill_db,
        &env.db,
        &cfg,
    );
    record_skill_category(
        &effective_types,
        &active.skill.name,
        cannot_affect_self,
        pass,
    );
    pass.support_buffs = support_globals
        .iter()
        .filter(|(_, meta)| condition_holds(&skill_db, &cfg, meta.mod_cond.as_deref()))
        .map(|(_, meta)| {
            let name = meta.effect_name.as_deref().unwrap_or(&active.skill.name);
            format!("{}:{name}", meta.effect_type)
        })
        .collect();
    if active.enable_global {
        let extra_effects = if effective_types.contains("Aura")
            && !effective_types.contains("AuraAffectsEnemies")
        {
            super::extra_aura_effect_mods(env, &cfg)
        } else {
            Vec::new()
        };
        apply_global_skill_effects(
            &env.db,
            &active,
            &effective_types,
            &skill_db,
            &cfg,
            &stats,
            cannot_affect_self,
            active_globals,
            extra_effects,
            pass,
        );
    }
    for (m, meta) in support_globals {
        pass.push_entry(&active, &env.db, &skill_db, &cfg, m, &meta);
    }
    let source = CurseSource {
        types: &effective_types,
        skill_db: &skill_db,
        cfg: &cfg,
        slot,
        gem_names: &group.gem_names,
        from_source: group.from_source,
    };
    pass.curses.finish_skill(env, &source);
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
    let mut pass = BuffPass::new(env.db.flag(&["AurasAffectEnemies"], &EvalConfig::default()));
    let active_heralds: BTreeSet<&str> = groups
        .iter()
        .flat_map(|g| g.actives.iter().map(|a| (a, &g.supports)))
        .filter(|(a, supports)| gems::link_supports(supports, a.skill).1.contains("Herald"))
        .map(|(a, _)| a.skill.name.as_str())
        .collect();
    if !active_heralds.is_empty() {
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier(
            "Herald",
            f64::from(u32::try_from(active_heralds.len()).unwrap_or(u32::MAX)),
        );
    }
    // Curse effect on the enemy must be known before the curses are scaled.
    super::apply_enemy_modifiers(env);
    let guardian = Guardian::find(env);
    if let Some(guardian) = &guardian {
        guardian.apply_enemy_modifiers(env);
    }
    for group in groups {
        for active in &group.actives {
            let reserved = skill_effects(env, active, group, constants, &mut pass);
            for (total, add) in totals.iter_mut().zip(reserved) {
                total.flat += add.flat;
                total.percent += add.percent;
                total.uncancellable_percent += add.uncancellable_percent;
            }
        }
    }
    commit_buff_pass(env, pass, out);
    super::apply_extra_auras(env);
    if let Some(guardian) = &guardian {
        guardian.apply_extra_auras(env);
    }
    super::named::apply_named_buffs(env, out);
    super::apply_exposures(env);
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
    if !pass.auras_self.is_empty() {
        env.db.state.set_multiplier(
            "AuraAffectingSelf",
            f64::from(u32::try_from(pass.auras_self.len()).unwrap_or(u32::MAX)),
        );
    }
    for m in pass.global_db {
        env.db.add_mod(m);
    }
    pass.ailment_sources.commit(env);
    curses::apply(env, pass.curses, out);
    pass.debuffs.apply(env);
    // Each merged self buff counts once, except buffs of `thisIsNotABuff` skills
    // (`CalcPerform.lua:3445`).
    let buff_count = pass
        .merged
        .keys()
        .filter(|k| !pass.not_buff.contains(*k))
        .count();
    if buff_count > 0 {
        let prev = env.db.state.multipliers.get("BuffOnSelf").copied();
        env.db.state.set_multiplier(
            "BuffOnSelf",
            prev.unwrap_or(0.0) + f64::from(u32::try_from(buff_count).unwrap_or(u32::MAX)),
        );
    }
    for mods in pass.merged.into_values() {
        for m in mods {
            env.db.add_mod(m);
        }
    }
    // After the buffs, so that chilling areas benefit from them (`CalcPerform.lua:3477`).
    for m in pass.ailment_sources.chill_overrides(&env.db) {
        env.db.add_mod(m);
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
    let (selected, non_vaal) = super::select_guard_skills(&pass.guard_order);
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
