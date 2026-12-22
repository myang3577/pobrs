//! Main skill resolution.

use std::collections::BTreeSet;

use pob_core::build_xml::{GemSpec, SkillCount, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::{ConfigSkill, SkillDef, SkillLevelDef};

use super::super::buffs::auras;
use super::super::buffs::gems::{self, GemEffect};
use super::super::buffs::reservation::set_reserved_stats;
use super::super::modlib::{self, skill_data_num};
use super::super::setup::Env;
use super::super::weapon::WeaponData;
use super::timing::triggers::sources::granted_trigger;
pub(in crate::calc) use weapons::main_hand;

mod active_list;
mod choices;
mod copies;
mod display_label;
mod flags;
mod gem_breakdown;
mod gem_states;
pub(in crate::calc) mod groups;
pub(in crate::calc) mod minions;
pub(super) mod player;
pub(super) mod queries;
pub(super) mod transfers;
mod weapons;

pub use active_list::group_active_skill_entries;
pub(in crate::calc) use active_list::group_active_skills;
pub use display_label::group_display_label;
pub use gem_states::gem_states;

/// The actor that uses a skill.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum SkillActor {
    /// The player.
    Player,
    /// A minion of the player (`activeSkill.minion` actor skills).
    Minion,
}

/// Whether upstream calculates a skill (`skillFlags.disable`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SkillState {
    /// The skill is calculated.
    Enabled,
    /// Weapon rules or `DisableSkill` disable the skill before upstream adds the modifiers of the
    /// skill and its supports (`CalcActiveSkill.lua:546`), for the reason (`disableReason`).
    Disabled(&'static str),
    /// More than one support triggers the skill. Upstream disables it after it adds the
    /// modifiers of the supports (`CalcActiveSkill.lua:568`).
    DisabledByTriggers,
}

/// The skill that the build calculates.
#[derive(Clone)]
pub(in super::super) struct MainSkill<'a> {
    pub(super) skill: &'a SkillDef,
    pub(super) level: Option<&'a SkillLevelDef>,
    pub(super) weapon: Option<WeaponData>,
    /// Effective skill types including `add_skill_types` from linked supports.
    skill_types: BTreeSet<String>,
    /// Skill flags (`skillFlags`).
    flags: BTreeSet<String>,
    /// Socket group slot name.
    slot: Option<String>,
    /// Source socket group (`None` for the synthetic default attack).
    group: Option<&'a SkillGroup>,
    /// Tags of the active gem, for `SocketedIn` keywords such as `spell`.
    gem_keywords: BTreeSet<String>,
    /// Whether the skill is the `Melee` default attack, not a gem of the build.
    pub(super) is_default_attack: bool,
    /// The actor that uses the skill.
    pub(super) actor: SkillActor,
    /// Whether upstream calculates the skill (`skillFlags.disable`).
    state: SkillState,
    /// True for the off hand pass of a dual wielded attack (`OffHandAttack`).
    off_hand: bool,
    /// The active gem at its effective level.
    effect: GemEffect<'a>,
    /// Level and quality of the gem itself, without item, socket, and support bonuses
    /// (`srcInstance.level`, `srcInstance.quality`).
    own_level_quality: (u32, u32),
    /// Support gems of the socket group that can link to the skill.
    supports: Vec<GemEffect<'a>>,
    /// Gem of the build that grants the skill.
    gem: Option<&'a GemSpec>,
    /// Name of the skill that summons the minion that uses the skill.
    summon_name: Option<String>,
    /// Modifiers of the skill that the actor gives.
    actor_mods: Vec<Mod>,
}

fn group_parts<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
) -> (Vec<(&'a GemSpec, &'a SkillDef)>, Vec<GemEffect<'a>>) {
    let actives = group_active_skills(env.data, group);
    let candidates = gems::group_supports(env.socketing(), group);
    (actives, candidates)
}

fn build_active_skill<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
    spec: &'a GemSpec,
    skill: &'a SkillDef,
    candidates: &[GemEffect<'a>],
) -> MainSkill<'a> {
    let index = group.gems.iter().position(|gem| std::ptr::eq(gem, spec));
    let (gem_level, gem_quality) = env
        .socketing()
        .level_and_quality((group, index.unwrap_or(0)), skill);
    let is_gem = group.source.is_none();
    let tags = gems::gem_tags(env.data, spec);
    let (supports, skill_types) = gems::link_supports(candidates, skill, &env.gear);
    let mut main = MainSkill {
        skill,
        level: None,
        weapon: main_hand(env),
        skill_types,
        flags: BTreeSet::new(),
        slot: gems::gem_slot(group),
        group: Some(group),
        gem_keywords: tags.iter().filter(|_| is_gem).cloned().collect(),
        is_default_attack: false,
        actor: SkillActor::Player,
        state: SkillState::Enabled,
        off_hand: false,
        effect: GemEffect {
            skill,
            level: gem_level,
            quality: gem_quality,
            enable_global: spec.enable_global1,
            skill_part: gems::gem_skill_part(skill, spec),
            skill_mine_count: spec.skill_mine_count,
            skill_stage_count: spec.skill_stage_count,
            actor_level: None,
            tags: if is_gem { tags } else { &[] },
            source: Some(spec),
        },
        own_level_quality: (spec.level.unwrap_or(1), spec.quality.unwrap_or(0)),
        supports,
        gem: Some(spec),
        summon_name: None,
        actor_mods: Vec::new(),
    };
    main.resolve_flags(env);
    let cfg = main.config();
    let disabled =
        if auras::skill_disabled(&env.db, &cfg, group.source.is_some(), &main.skill_types) {
            Some("Skills of this type are disabled")
        } else {
            main.equipment_disable_reason(env)
        };
    if let Some(reason) = disabled {
        main.disable(reason);
    } else if is_gem {
        let (level, quality) = support_gem_bonuses(env, &main.supports, &cfg);
        main.effect.add_support_bonus(level, quality);
    }
    if disabled.is_none() && main.has_two_triggers() {
        main.state = SkillState::DisabledByTriggers;
    }
    main.level = main.effect.level_def();
    if main.has_flag("shieldAttack") {
        main.use_shield();
    }
    if granted_trigger(env, &main).is_some() {
        main.remove_cost();
    }
    main
}

impl<'a> MainSkill<'a> {
    /// A disabled skill has no flags, supports, support bonuses, or modifiers of its own
    /// (`CalcActiveSkill.lua` returns before it adds them).
    fn disable(&mut self, reason: &'static str) {
        self.state = SkillState::Disabled(reason);
        self.flags.clear();
        self.supports.clear();
        self.actor_mods.clear();
    }

    /// False when upstream does not calculate the skill.
    pub(in super::super) fn enabled(&self) -> bool {
        self.state == SkillState::Enabled
    }

    /// Why upstream does not calculate the skill (`disableReason`). `None` when it does.
    pub(in super::super) const fn disable_reason(&self) -> Option<&'static str> {
        match self.state {
            SkillState::Enabled => None,
            SkillState::Disabled(reason) => Some(reason),
            SkillState::DisabledByTriggers => {
                Some("This skill is supported by more than one trigger")
            }
        }
    }

    /// Whether the skill has no modifiers of its own or of its supports.
    fn lacks_modifiers(&self) -> bool {
        matches!(self.state, SkillState::Disabled(_))
    }

    /// Removes the cost of the skill. A skill that an item triggers has none
    /// (`SkillsTab:ProcessSocketGroup`).
    fn remove_cost(&mut self) {
        let costs = self.level.iter().flat_map(|level| level.cost.keys());
        self.actor_mods.extend(costs.map(|resource| {
            Mod::number(
                &format!("Base{resource}CostOverride"),
                ModType::Override,
                0.0,
            )
        }));
    }

    /// Finds the active skill of the main socket group, or the default attack when the build has
    /// none. Disabled skills are kept so that gem metadata emits.
    pub(in super::super) fn resolve(env: &Env<'a>) -> Option<Self> {
        let Some((group, spec, gem, candidates)) = Self::select(env) else {
            return Self::default_attack(env);
        };
        Some(build_active_skill(env, group, spec, gem, &candidates))
    }

    fn select(
        env: &Env<'a>,
    ) -> Option<(
        &'a SkillGroup,
        &'a GemSpec,
        &'a SkillDef,
        Vec<GemEffect<'a>>,
    )> {
        let index = groups::main_group_index(env.doc)?;
        let group = &gems::active_skill_set(env.doc)?.groups[index];
        let (actives, candidates) = group_parts(env, group);
        let pick = usize::try_from(group.main_active_skill)
            .unwrap_or(1)
            .clamp(1, actives.len().max(1))
            - 1;
        let (spec, gem) = *actives.get(pick)?;
        Some((group, spec, gem, candidates))
    }

    /// The `Melee` default attack at level 1 that upstream uses without a main skill.
    fn default_attack(env: &Env<'a>) -> Option<Self> {
        let skill = env.data.skill_by_id("Melee")?;
        let (supports, skill_types) = gems::link_supports(&[], skill, &env.gear);
        let mut main = MainSkill {
            skill,
            level: None,
            weapon: main_hand(env),
            skill_types,
            flags: BTreeSet::new(),
            slot: None,
            group: None,
            gem_keywords: BTreeSet::new(),
            is_default_attack: true,
            actor: SkillActor::Player,
            state: SkillState::Enabled,
            off_hand: false,
            effect: GemEffect {
                skill,
                level: 1,
                quality: 0,
                enable_global: true,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                actor_level: None,
                tags: &[],
                source: None,
            },
            own_level_quality: (1, 0),
            supports,
            gem: None,
            summon_name: None,
            actor_mods: Vec::new(),
        };
        main.resolve_flags(env);
        main.level = main.effect.level_def();
        main.weapon_disable_reason(env, None)
            .is_none()
            .then_some(main)
    }

    /// Whether the skill has a minion.
    pub(in crate::calc) fn has_minion(&self) -> bool {
        !self.skill.minion_list.is_empty()
    }

    /// The values that decide which config options show. `db` is the modifier store of the skill.
    pub(in crate::calc) fn config_skill<'s>(&'s self, db: &'s ModDB<'_>) -> ConfigSkill<'s> {
        ConfigSkill {
            types: &self.skill_types,
            flags: &self.flags,
            supports: self
                .supports
                .iter()
                .map(|s| s.skill.name.as_str())
                .collect(),
            mods: db.mods().collect(),
            data_keys: Vec::new(),
        }
    }

    /// Whether a linked support gem has the skill id `support_id`.
    pub(super) fn is_supported_by(&self, support_id: &str) -> bool {
        self.supports.iter().any(|s| s.skill.id == support_id)
    }

    /// The source socket group of this skill, if it came from one.
    pub(super) fn group(&self) -> Option<&'a SkillGroup> {
        self.group
    }

    /// Resolves every enabled active skill in a socket group, paired with its gem count.
    pub(in crate::calc) fn resolve_group_all(
        env: &Env<'a>,
        group: &'a SkillGroup,
    ) -> Vec<(Self, SkillCount)> {
        Self::resolve_group_where(env, group, |_| true)
    }

    /// Like [`Self::resolve_group_all`], for the skills that `accepts` selects.
    pub(in crate::calc) fn resolve_group_where(
        env: &Env<'a>,
        group: &'a SkillGroup,
        accepts: impl Fn(&SkillDef) -> bool,
    ) -> Vec<(Self, SkillCount)> {
        let mut actives = group_active_skills(env.data, group);
        actives.retain(|(_, skill)| accepts(skill));
        if actives.is_empty() {
            return Vec::new();
        }
        let candidates = gems::group_supports(env.socketing(), group);
        actives
            .into_iter()
            .filter_map(|(spec, gem)| {
                let skill = build_active_skill(env, group, spec, gem, &candidates);
                let count = group.group_count.unwrap_or(spec.count);
                skill.enabled().then_some((skill, count))
            })
            .collect()
    }

    /// Level and quality of the active gem including bonuses (`GemLevel`, `GemQuality`).
    pub(super) fn gem_level_and_quality(&self) -> (u32, u32) {
        (self.effect.level, self.effect.quality)
    }

    /// Stat values of the active gem at its level and quality.
    pub(super) fn stats(&self, env: &Env<'_>) -> std::collections::BTreeMap<String, f64> {
        gems::level_stats(&self.effect, env.constants)
    }

    /// Modifier store of the skill: the player modifiers and the stats of the active gem and the
    /// linked supports (`skillModList`).
    pub(in crate::calc) fn mod_db<'e>(&self, env: &'e Env<'_>) -> ModDB<'e> {
        self.mod_db_with_parent(env, &env.db)
    }

    /// Like [`Self::mod_db`], parenting the skill store to `parent` (used by the Full DPS pass to
    /// preserve the cached-base `MORE` rounding boundary).
    pub(super) fn mod_db_with_parent<'e>(
        &self,
        env: &'e Env<'_>,
        parent: &'e dyn ModStore,
    ) -> ModDB<'e> {
        let mut db = ModDB::with_parent(parent);
        db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
        if self.lacks_modifiers() {
            return db;
        }
        if let Some(reservation) = env.skill_reservations.get(&self.skill.name) {
            set_reserved_stats(&mut db, reservation.percents);
        }
        for support in &self.supports {
            add_gem_stat_mods(&mut db, support, env.constants);
            gems::add_support_level_mods(&mut db, support);
            gems::add_pvp_level_mod(&mut db, support);
        }
        gems::add_pvp_level_mod(&mut db, &self.effect);
        let cfg = self.config();
        let mut stats = gems::level_stats(&self.effect, env.constants);
        gems::add_extra_stats(&mut stats, &db, &cfg);
        add_stat_mods(&mut db, self.skill, &stats, env.constants);
        modlib::add_extra_skill_mods(&mut db, &cfg);
        gems::add_mine_modifiers(&mut db, &self.skill_types, self.effect.skill_mine_count);
        gems::add_stage_modifiers(
            &mut db,
            self.skill,
            &cfg,
            self.effect.skill_stage_count,
            &env.constants.character,
        );
        if db.flag(&["Cruelty"], &cfg) {
            let effect = env.config.input_number("overrideCruelty").unwrap_or(40.0);
            db.state.set_multiplier("Cruelty", effect.clamp(0.0, 40.0));
        }
        db.add_list(&self.actor_mods);
        if self.actor == SkillActor::Player {
            let mods = minions::player_mods(&db, &cfg);
            db.add_list(&mods);
        }
        db
    }

    /// Product of the support gem cost multipliers, floored at four digits.
    pub(super) fn support_mana_multiplier(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
        modlib::support_cost_multiplier(db.more(&["SupportManaMultiplier"], cfg))
    }

    /// The linked support gem that triggers the skill (`triggeredBy`).
    pub(super) fn trigger_support(&self) -> Option<&GemEffect<'a>> {
        self.supports
            .iter()
            .find(|s| s.skill.add_skill_types.iter().any(|t| t == "Triggered"))
    }

    /// Whether more than one support gem triggers the skill, which disables it.
    fn has_two_triggers(&self) -> bool {
        let triggers =
            |s: &&GemEffect<'_>| s.skill.add_skill_types.iter().any(|t| t == "Triggered");
        self.supports.iter().filter(triggers).count() > 1
    }

    /// Stored uses of the skill: its own level, else the last support that has them
    /// (`CalcActiveSkill.lua:578-580, 633`).
    pub(super) fn stored_uses(&self) -> Option<u32> {
        let uses = |level: &SkillLevelDef| level.stored_uses.or(level.vaal_stored_uses);
        self.level.and_then(uses).or_else(|| {
            let supports = self.supports.iter().rev();
            supports.filter_map(GemEffect::level_def).find_map(uses)
        })
    }

    /// Skill types, with those that the linked supports add.
    pub(super) const fn types(&self) -> &BTreeSet<String> {
        &self.skill_types
    }

    pub(super) fn has_type(&self, name: &str) -> bool {
        self.skill_types.contains(name)
    }

    /// Gem level multiplier of the weapon attack rate (`skillData.attackSpeedMultiplier`).
    fn attack_rate_multiplier(&self) -> f64 {
        let percent = self
            .level
            .and_then(|l| l.attack_speed_multiplier)
            .unwrap_or(0.0);
        if self.is_attack() {
            1.0 + percent / 100.0
        } else {
            1.0
        }
    }

    /// Time of one use at the base rate, in seconds. Zero for an instant skill.
    pub(super) fn base_time(&self, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
        let cast_time = self.skill.cast_time.unwrap_or(1.0);
        if cast_time == 0.0 && skill_data_num(db, cfg, "castTimeOverride").is_none() {
            return 0.0;
        }
        let Some(weapon) = self.weapon.as_ref().filter(|_| self.is_attack()) else {
            return skill_data_num(db, cfg, "castTimeOverride").unwrap_or(cast_time);
        };
        if modlib::skill_data_flag(db, cfg, "castTimeOverridesAttackTime") {
            return cast_time / (1.0 + weapon.attack_speed_inc / 100.0);
        }
        let time = 1.0 / (weapon.attack_rate * self.attack_rate_multiplier())
            + db.sum(ModType::Base, &["Speed"], cfg);
        let scale = modlib::modifier(db, cfg, &["SkillAttackTime"]);
        if scale > 0.0 { time * scale } else { time }
    }

    /// Base critical strike chance in percent.
    pub(super) fn base_crit(&self) -> f64 {
        if self.is_attack() {
            self.weapon.as_ref().map_or(0.0, |w| w.crit_chance)
        } else {
            self.level.and_then(|l| l.crit_chance).unwrap_or(0.0)
        }
    }
}

fn add_gem_stat_mods(
    db: &mut ModDB<'_>,
    gem: &GemEffect<'_>,
    constants: &pob_data_gen::constants::Poe1Constants,
) {
    let stats = gems::level_stats(gem, constants);
    add_stat_mods(db, gem.skill, &stats, constants);
}

fn add_stat_mods(
    db: &mut ModDB<'_>,
    skill: &SkillDef,
    stats: &std::collections::BTreeMap<String, f64>,
    constants: &pob_data_gen::constants::Poe1Constants,
) {
    let source = format!("Skill:{}", skill.name);
    for m in gems::stat_map_mods(skill, stats, constants, &source) {
        db.add_mod(m);
    }
}

fn support_gem_bonuses(env: &Env<'_>, supports: &[GemEffect<'_>], cfg: &EvalConfig) -> (i32, i32) {
    let mut db = ModDB::with_parent(&env.db);
    for support in supports {
        add_gem_stat_mods(&mut db, support, env.constants);
    }
    (
        gems::support_gem_bonus(&db, cfg, "level"),
        gems::support_gem_bonus(&db, cfg, "quality"),
    )
}
