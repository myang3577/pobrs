//! Auras, heralds, banners, and skill buffs (`CalcPerform` buff and reservation stages).

mod minion_casts;
mod minion_warcries;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, StoreState};
use pob_data_gen::constants::Poe1Constants;

use super::ailment_sources::{self, AilmentSources};
use super::curses::{self, CursePass, CurseSource};
use super::debuffs::DebuffPass;
use super::gems::buff_effect::{
    ActiveSkillMeta, TotemAuras, aura_scale, buff_scale, build_skill_buff_setup, skill_cfg,
    warcry_scale,
};
use super::gems::guardian::Guardian;
use super::gems::minion_buffs::MinionBuffs;
use super::gems::{self, GemEffect, GemGroup, GlobalEffectMeta};
use super::merge_mods;
use super::reservation::{
    Reserved, add_reserved, output_reservation, set_reserved_stats, skill_reservation,
};
use crate::calc::modlib::{scale_mod_with, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// True without a condition, or when the skill sets `Condition:<name>`.
fn condition_holds(skill_db: &ModDB<'_>, cfg: &EvalConfig, cond: Option<&str>) -> bool {
    cond.is_none_or(|name| skill_db.flag(&[&format!("Condition:{name}")], cfg))
}

fn scale_buff_mod(mut m: Mod, scale: f64, state: &StoreState) -> Mod {
    scale_mod_with(&mut m, scale, state);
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
        if !matches!(
            meta.effect_type.as_str(),
            "Aura" | "Buff" | "Guard" | "Warcry" | "Curse" | "Debuff" | "AuraDebuff"
        ) || !condition_holds(skill_db, cfg, meta.effect_cond.as_deref())
        {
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

/// True when `DisableSkill` disables the skill (`CalcActiveSkill.lua:540-544`). Curses that an
/// item grants stay enabled under `ForceEnableCurseApplication`.
pub(in crate::calc) fn skill_disabled(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    from_item: bool,
    types: &BTreeSet<String>,
) -> bool {
    let curse_application = from_item
        && types.contains("AppliesCurse")
        && db.flag(&["ForceEnableCurseApplication"], &EvalConfig::default());
    db.flag(&["DisableSkill"], cfg) && !(db.flag(&["EnableSkill"], cfg) || curse_application)
}

/// True when a skill of these types needs a shield or a staff and the character has none.
pub(in crate::calc) fn lacks_required_item(env: &Env<'_>, types: &BTreeSet<String>) -> bool {
    [
        ("RequiresShield", "Weapon 2", "Shield"),
        ("RequiresStaff", "Weapon 1", "Staff"),
    ]
    .iter()
    .any(|(name, slot, kind)| {
        types.contains(*name) && env.item(slot).is_none_or(|item| item.item_type != *kind)
    })
}

/// Reservation of one active skill.
fn reserved_by(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    constants: &Poe1Constants,
) -> [Reserved; 2] {
    let (linked, types) = gems::link_supports(&group.supports, active.skill, &env.gear);
    if !types.contains("HasReservation") {
        return [Reserved::default(); 2];
    }
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, constants);
    // Disabled skills neither reserve nor grant buffs (`CalcActiveSkill.lua:541`).
    if skill_disabled(&setup.skill_db, &cfg, group.from_source, &types)
        || lacks_required_item(env, &types)
    {
        return [Reserved::default(); 2];
    }
    skill_reservation(&setup, &types, &cfg)
}

/// Buff modifiers of one active skill that reserves `reserved`.
fn skill_effects(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    reserved: [Reserved; 2],
    constants: &Poe1Constants,
    pass: &mut BuffPass,
) {
    let (supports, slot) = (&group.supports, group.slot.as_deref());
    let (linked, effective_types) = gems::link_supports(supports, active.skill, &env.gear);
    let cfg = skill_cfg(active, &effective_types, slot);
    let mut setup = build_skill_buff_setup(env, active, &linked, &effective_types, &cfg, constants);
    if skill_disabled(&setup.skill_db, &cfg, group.from_source, &effective_types)
        || lacks_required_item(env, &effective_types)
    {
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
    let max_pools = ["Mana", "Life"].map(|k| env.db.state.stats.get(k).copied().unwrap_or(0.0));
    set_reserved_stats(skill_db, reserved, max_pools);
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
    pass.add_rallying_damage(env, &active, skill_db, &cfg);
    let source = CurseSource {
        types: &effective_types,
        skill_db,
        cfg: &cfg,
        slot,
        gem_names: &group.gem_names,
        from_source: group.from_source,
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
        .flat_map(|g| g.actives.iter().map(move |a| (a, g)))
        .filter_map(|(a, group)| {
            let types = gems::link_supports(&group.supports, a.skill, &env.gear).1;
            let cfg = skill_cfg(a, &types, group.slot.as_deref());
            (types.contains("Herald") && !skill_disabled(&env.db, &cfg, group.from_source, &types))
                .then_some(a.skill.name.as_str())
        })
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
    let skills: Vec<_> = groups
        .iter()
        .flat_map(|group| group.actives.iter().map(move |active| (group, active)))
        .collect();
    // Buffs depend on conditions that the reservation sets (`CalcPerform.lua:2181`).
    let reserved: Vec<_> = skills
        .iter()
        .map(|(group, active)| reserved_by(env, active, group, constants))
        .collect();
    let totals = reserved.iter().fold(Default::default(), add_reserved);
    output_reservation(env, totals, out);
    let mut pass = BuffPass::new(env);
    for ((group, active), reserved) in skills.into_iter().zip(reserved) {
        skill_effects(env, active, group, reserved, constants, &mut pass);
    }
    minion_casts::add(env, &mut pass);
    commit_buff_pass(env, pass, out);
    super::apply_extra_auras(env);
    if let Some(guardian) = &guardian {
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
    if !pass.auras_self.is_empty() {
        let count = f64::from(u32::try_from(pass.auras_self.len()).unwrap_or(u32::MAX));
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    pass.global_db.into_iter().for_each(|m| env.db.add_mod(m));
    pass.ailment_sources.commit(env);
    curses::extra::collect(env, &mut pass.curses);
    curses::apply(env, pass.curses, out);
    pass.debuffs.apply(env);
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
