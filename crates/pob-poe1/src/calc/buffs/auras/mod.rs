//! Auras, heralds, banners, and skill buffs (`CalcPerform` buff and reservation stages).

mod minion_casts;
mod minion_warcries;
mod reservation;
mod usable;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::CalcMode;
use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, StoreState};
use pob_data_gen::constants::Poe1Constants;

use super::ailment_sources::{self, AilmentSources};
use super::curses::{self, CursePass, CurseSource};
use super::enemy::debuffs::DebuffPass;
use super::gems::buff_effect::{
    ActiveSkillMeta, TotemAuras, aura_scale, buff_scale, build_skill_buff_setup, skill_cfg,
    warcry_scale,
};
use super::gems::guardian::Guardian;
use super::gems::minion_buffs::MinionBuffs;
use super::gems::{self, GemEffect, GemGroup, GlobalEffectMeta};
use super::merge_mods;
use super::reservation::{
    Reserved, SkillReservation, add_reserved, grant_reserved_auras, output_reservation,
    reserved_percents, set_reserved_stats,
};
use crate::calc::modlib::{scale_mod_with, skill_data_flag};
use crate::calc::offence::skill::groups::keeps_modifiers;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use reservation::reserved_by;
pub(in crate::calc) use reservation::reserved_percent;
pub(in crate::calc) use usable::{lacks_required_item, skill_disabled};

/// True without a condition, or when the skill sets `Condition:<name>`.
fn condition_holds(skill_db: &ModDB<'_>, cfg: &EvalConfig, cond: Option<&str>) -> bool {
    cond.is_none_or(|name| skill_db.flag(&[&format!("Condition:{name}")], cfg))
}

fn scale_buff_mod(mut m: Mod, scale: f64, state: &StoreState) -> Mod {
    scale_mod_with(&mut m, scale, state);
    m
}

struct BuffPass {
    mode: CalcMode,
    merged: BTreeMap<String, Vec<Mod>>,
    /// Keys of `merged` whose skill has `thisIsNotABuff`; they do not count for `BuffOnSelf`.
    not_buff: BTreeSet<String>,
    global_db: Vec<Mod>,
    conditions: Vec<String>,
    auras_self: BTreeSet<String>,
    guards: BTreeMap<String, Vec<Mod>>,
    guard_order: Vec<String>,
    skill_meta: ActiveSkillMeta,
    /// Buffs of the current skill that a support gem creates before the skill (`Buff:<name>`).
    support_buffs: BTreeSet<String>,
    ailment_sources: AilmentSources,
    curses: CursePass,
    debuffs: DebuffPass,
    /// `auraCannotAffectSelf` of the skill being processed.
    aura_cannot_affect_self: bool,
    active_mine_count: f64,
    totem_auras: TotemAuras,
    minion_buffs: MinionBuffs,
}

impl BuffPass {
    fn new(env: &Env<'_>) -> Self {
        let cfg = EvalConfig::default();
        let auras_affect_enemies = env.db.flag(&["AurasAffectEnemies"], &cfg);
        Self {
            mode: env.mode,
            merged: BTreeMap::new(),
            not_buff: BTreeSet::new(),
            global_db: Vec::new(),
            conditions: Vec::new(),
            auras_self: BTreeSet::new(),
            guards: BTreeMap::new(),
            guard_order: Vec::new(),
            skill_meta: ActiveSkillMeta::default(),
            support_buffs: BTreeSet::new(),
            ailment_sources: AilmentSources::default(),
            curses: CursePass::default(),
            debuffs: DebuffPass::new(auras_affect_enemies),
            aura_cannot_affect_self: false,
            active_mine_count: 0.0,
            totem_auras: TotemAuras::new(env),
            minion_buffs: MinionBuffs::new(env),
        }
    }

    /// Whether the calculation mode includes the effects of the type `effect_type`.
    fn mode_applies(&self, effect_type: &str) -> bool {
        match effect_type {
            "Aura" | "Buff" | "Guard" | "Warcry" => self.mode.buffs(),
            "Curse" | "Debuff" | "AuraDebuff" => self.mode.effective(),
            _ => false,
        }
    }

    fn record_affected_by(&mut self, effect_type: &str, name: &str) {
        if effect_type == "Warcry" {
            let clean = name.replace(" Cry", "").replace("'s", "").replace(' ', "");
            self.conditions.push(format!("AffectedBy{clean}"));
            return;
        }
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
        active: &GemEffect<'_>,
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
        } else if meta.effect_type == "Warcry" {
            warcry_scale(player_db, skill_db, active, cfg)
                * minion_warcries::power_bonus(player_db, meta)
        } else {
            let from_support = self
                .support_buffs
                .contains(&format!("{}:{buff_name}", meta.effect_type));
            buff_scale(player_db, skill_db, cfg, buff_name, !from_support)
        }
    }

    fn blocked_for_player(
        meta: &GlobalEffectMeta,
        m: &Mod,
        source: &str,
        player_db: &ModDB<'_>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
    ) -> bool {
        // Upstream checks `applyNotPlayer`/`buffNotPlayer` for Buff, Guard, and Warcry
        // (`CalcPerform.lua:2417,2449,2489`); the Aura branch ignores them.
        if matches!(meta.effect_type.as_str(), "Buff" | "Guard" | "Warcry")
            && meta.skips_player(m, source, skill_db, cfg)
        {
            return true;
        }
        let global = EvalConfig::default();
        meta.effect_type == "Warcry"
            && (skill_db.flag(&["CannotShareWarcryBuffs"], &global)
                || player_db.flag(&["CannotGainWarcryBuffs"], &global))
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
        if !(is_mark(active, meta) || self.mode_applies(&meta.effect_type))
            || !condition_holds(skill_db, cfg, meta.effect_cond.as_deref())
        {
            return;
        }
        let buff_name = meta.effect_name.as_deref().unwrap_or(&active.skill.name);
        if meta.effect_type == "Curse" {
            self.curses.add(buff_name, m);
            return;
        }
        if matches!(meta.effect_type.as_str(), "Debuff" | "AuraDebuff") {
            let stores = (player_db.as_dyn(), skill_db.as_dyn());
            self.debuffs.add(buff_name, m, meta, stores, cfg);
            return;
        }
        if meta.effect_type == "Warcry" {
            let stores = (player_db, skill_db);
            self.add_minion_warcry(active, stores, cfg, (&m, meta, buff_name));
        }
        self.minion_buffs
            .add((player_db, skill_db), cfg, (&m, meta, buff_name), &source);
        if Self::blocked_for_player(meta, &m, &source, player_db, skill_db, cfg) {
            return;
        }
        if meta.effect_type == "Aura" {
            self.debuffs
                .add_aura_copy(buff_name, &m, meta.unscalable, player_db, skill_db, cfg);
            self.totem_auras
                .add(buff_name, &m, meta.unscalable, skill_db, cfg);
            if self.aura_cannot_affect_self {
                return;
            }
        }
        let scale = self.effect_scale(active, player_db, skill_db, cfg, meta, buff_name);
        let scaled = scale_buff_mod(m, scale, &player_db.state);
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

/// Whether the effect is that of a mark, which upstream applies in every calculation mode
/// (`CalcPerform.lua:2760`).
fn is_mark(active: &GemEffect<'_>, meta: &GlobalEffectMeta) -> bool {
    meta.effect_type == "Curse" && active.skill.skill_types.iter().any(|name| name == "Mark")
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
    reason = "passes the precomputed skill DB and globals without re-evaluating stat_map"
)]
fn apply_global_skill_effects(
    player_db: &ModDB<'_>,
    active: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    active_globals: Vec<(Mod, GlobalEffectMeta)>,
    extra_effects: Vec<Mod>,
    pass: &mut BuffPass,
) {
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
}

/// Buff modifiers of one active skill that reserves the shares `reserved` of mana and life.
fn skill_effects<'a>(
    env: &Env<'a>,
    (active, spec): (&GemEffect<'a>, &'a GemSpec),
    group: &GemGroup<'a>,
    reserved: [f64; 2],
    constants: &Poe1Constants,
    pass: &mut BuffPass,
) {
    let (supports, slot) = (&group.supports, group.slot.as_deref());
    let (linked, effective_types) = gems::link_supports(supports, active.skill, &env.gear);
    let cfg = skill_cfg(active, &effective_types, slot);
    let mut setup = build_skill_buff_setup(env, active, &linked, &effective_types, &cfg, constants);
    if skill_disabled(
        &setup.skill_db,
        &cfg,
        group.spec.source.is_some(),
        &effective_types,
    ) || lacks_required_item(env, &effective_types)
        || !keeps_modifiers(env, group.spec, spec, active.skill)
    {
        // A disabled skill still counts as an aura and a source of ailments
        // (`CalcPerform.lua:1469, 2257`), without modifiers of its own.
        record_skill_category(&effective_types, &active.skill.name, false, pass);
        let bare = ModDB::with_parent(&env.db);
        let sources = &mut pass.ailment_sources;
        ailment_sources::collect(sources, active, &effective_types, &bare, &env.db, &cfg);
        return;
    }
    if let Some(mines) = setup.active_mine_count {
        pass.active_mine_count = pass.active_mine_count.max(mines);
    }
    let active = setup.active;
    let skill_db = &mut setup.skill_db;
    pass.debuffs
        .collect_combustion(&effective_types, &linked, skill_db, &cfg);
    let cannot_affect_self = skill_data_flag(skill_db, &cfg, "auraCannotAffectSelf");
    pass.aura_cannot_affect_self = cannot_affect_self;
    set_reserved_stats(skill_db, reserved);
    pass.skill_meta
        .record(&env.db, &effective_types, skill_db, &cfg);
    ailment_sources::collect(
        &mut pass.ailment_sources,
        &active,
        &effective_types,
        skill_db,
        &env.db,
        &cfg,
    );
    record_skill_category(
        &effective_types,
        &active.skill.name,
        cannot_affect_self,
        pass,
    );
    pass.support_buffs = setup
        .support_globals
        .iter()
        .filter(|(_, meta)| condition_holds(skill_db, &cfg, meta.mod_cond.as_deref()))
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
            skill_db,
            &cfg,
            setup.active_globals,
            extra_effects,
            pass,
        );
    }
    for (m, meta) in setup.support_globals {
        pass.push_entry(&active, &env.db, skill_db, &cfg, m, &meta);
    }
    if env.mode.buffs() {
        pass.add_rallying_damage(env, &active, skill_db, &cfg);
    }
    let source = CurseSource {
        types: &effective_types,
        skill_db,
        cfg: &cfg,
        slot: group.spec.slot.as_deref(),
        gem_names: &group.gem_names,
        from_source: group.spec.source.is_some(),
    };
    pass.curses.finish_skill(env, &source);
}

/// Applies the buffs of enabled groups and returns the computed pool reservations.
pub(in crate::calc) fn apply(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    constants: &Poe1Constants,
    out: &mut Poe1CalcOutput,
) -> [Reserved; 2] {
    let active_heralds: BTreeSet<&str> = groups
        .iter()
        .flat_map(|g| g.actives.iter().map(move |a| (&a.effect, g)))
        .filter_map(|(a, group)| {
            // A disabled herald counts too (`CalcPerform.lua:2257`).
            let types = gems::link_supports(&group.supports, a.skill, &env.gear).1;
            types.contains("Herald").then_some(a.skill.name.as_str())
        })
        .collect();
    if env.mode.buffs() && !active_heralds.is_empty() {
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier(
            "Herald",
            f64::from(u32::try_from(active_heralds.len()).unwrap_or(u32::MAX)),
        );
    }
    // Curse effect on the enemy must be known before the curses are scaled.
    super::enemy::modifiers::apply(env);
    let guardian = Guardian::find(env);
    if let Some(guardian) = guardian.as_ref().filter(|_| env.mode.effective()) {
        guardian.apply_enemy_modifiers(env);
    }
    let skills: Vec<_> = groups
        .iter()
        .flat_map(|group| group.actives.iter().map(move |active| (group, active)))
        .collect();
    // Buffs depend on conditions that the reservation sets (`CalcPerform.lua:2181`).
    let reserved: Vec<_> = skills
        .iter()
        .map(|(group, active)| reserved_by(env, &active.effect, group, constants))
        .collect();
    let totals = reserved.iter().fold(Default::default(), add_reserved);
    output_reservation(env, totals, out);
    grant_reserved_auras(env, out);
    let max_pools = ["Mana", "Life"].map(|k| env.db.state.stats.get(k).copied().unwrap_or(0.0));
    let mut pass = BuffPass::new(env);
    for ((group, active), reserved) in skills.into_iter().zip(reserved) {
        let percents = reserved_percents(reserved, max_pools);
        let name = active.effect.skill.name.clone();
        let reservation = SkillReservation { percents, reserved };
        env.skill_reservations.entry(name).or_insert(reservation);
        let gem = (&active.effect, active.spec);
        skill_effects(env, gem, group, percents, constants, &mut pass);
        minion_casts::add_skill(env, group, active, &mut pass);
    }
    minion_casts::add_spectre_mods(env, &mut pass);
    commit_buff_pass(env, pass, out);
    super::named::share_hallowing_flame(env);
    super::apply_extra_auras(env);
    if let Some(guardian) = guardian.as_ref().filter(|_| env.mode.buffs()) {
        guardian.apply_extra_auras(env);
    }
    super::named::apply_named_buffs(env, out);
    totals
}

fn commit_buff_pass(env: &mut Env<'_>, mut pass: BuffPass, out: &mut Poe1CalcOutput) {
    apply_guards(&mut pass);
    for cond in pass.conditions {
        env.db.state.set_condition(&cond, true);
    }
    if pass.active_mine_count > 0.0 {
        let prev = env
            .enemy_db
            .state
            .multipliers
            .get("ActiveMineCount")
            .copied()
            .unwrap_or(0.0);
        env.enemy_db
            .state
            .set_multiplier("ActiveMineCount", prev.max(pass.active_mine_count));
    }
    if let Some(limit) = pass.skill_meta.hex_doom_limit {
        out.set("HexDoomLimit", limit);
    }
    for (key, limit) in pass.skill_meta.minion_limits {
        out.set(key, limit);
        env.db.state.set_stat(key, limit);
    }
    if pass.skill_meta.has_bonechill {
        out.set_flag("HasBonechill", true);
    }
    if env.mode.buffs() && !pass.auras_self.is_empty() {
        let count = f64::from(u32::try_from(pass.auras_self.len()).unwrap_or(u32::MAX));
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    pass.global_db.into_iter().for_each(|m| env.db.add_mod(m));
    pass.ailment_sources.commit(env);
    curses::extra::collect(env, &mut pass.curses);
    curses::apply(env, pass.curses, out);
    pass.totem_auras.apply(&mut env.db);
    pass.minion_buffs.commit(env);
    // Each merged self buff counts once, except buffs of `thisIsNotABuff` skills
    // (`CalcPerform.lua:3445`).
    let buff_count = pass
        .merged
        .keys()
        .filter(|k| !pass.not_buff.contains(*k))
        .count();
    if buff_count > 0 {
        let prev = env
            .db
            .state
            .multipliers
            .get("BuffOnSelf")
            .copied()
            .unwrap_or(0.0);
        let added = f64::from(u32::try_from(buff_count).unwrap_or(u32::MAX));
        env.db.state.set_multiplier("BuffOnSelf", prev + added);
    }
    pass.merged
        .into_values()
        .flatten()
        .for_each(|m| env.db.add_mod(m));
    // A debuff can depend on the buffs of its skill.
    pass.debuffs.apply(env);
    ailment_sources::wither_player(env);
    // After the buffs, so that chilling areas benefit from them (`CalcPerform.lua:3477`).
    for m in pass.ailment_sources.chill_overrides(&env.db) {
        env.db.add_mod(m);
    }
    super::normalize_impale_stacks(env);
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
