//! Main skill resolution.

use std::collections::BTreeSet;

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModFlags, ModStore};
use pob_data_gen::game_data::{SkillDef, SkillLevelDef};

use super::super::buffs::auras;
use super::super::buffs::gems::{self, GemEffect};
use super::super::buffs::socket_quality;
use super::super::modlib;
use super::super::setup::Env;
use super::super::weapon::{self, WeaponData};
use crate::mod_parser::spec::{WEAPON_1H, WEAPON_2H, WEAPON_MELEE, WEAPON_RANGED};

/// Unarmed weapon data by class id (`data.unarmedWeaponData`): maximum physical damage.
const UNARMED_MAX: [f64; 7] = [6.0, 8.0, 5.0, 5.0, 6.0, 6.0, 5.0];
const UNARMED_MIN: f64 = 2.0;
const UNARMED_RATE: f64 = 1.2;

/// Weapon types that `countsAsAll1H` weapons count as.
const ONE_HANDED_MELEE: [&str; 5] = [
    "Claw",
    "Dagger",
    "One Handed Axe",
    "One Handed Mace",
    "One Handed Sword",
];

mod active_list;
mod copies;

pub(in crate::calc) use active_list::group_active_skills;
pub use active_list::{group_active_skill_entries, group_active_skill_names};

/// The actor that uses a skill.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum SkillActor {
    /// The player.
    Player,
    /// A minion of the player (`activeSkill.minion` actor skills).
    Minion,
}

/// The skill that the build calculates.
#[derive(Clone)]
pub(in super::super) struct MainSkill<'a> {
    pub(super) skill: &'a SkillDef,
    pub(super) level: Option<&'a SkillLevelDef>,
    pub(super) weapon: Option<WeaponData>,
    /// Effective skill types including `add_skill_types` from linked supports.
    skill_types: BTreeSet<String>,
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
    /// False when the skill is disabled by weapon rules or `DisableSkill` (`skillFlags.disable`).
    pub(super) enabled: bool,
    /// True for the off hand pass of a dual wielded attack (`OffHandAttack`).
    off_hand: bool,
    /// The active gem at its effective level.
    effect: GemEffect<'a>,
    /// Level and quality of the gem itself, without item, socket, and support bonuses
    /// (`srcInstance.level`, `srcInstance.quality`).
    own_level_quality: (u32, u32),
    /// Support gems of the socket group that can link to the skill.
    supports: Vec<GemEffect<'a>>,
}

fn group_parts<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
) -> (Vec<(&'a GemSpec, &'a SkillDef)>, Vec<GemEffect<'a>>) {
    let actives = group_active_skills(env.data, group);
    let candidates = gems::group_supports(env.doc, env.data, &env.db, group);
    (actives, candidates)
}

fn build_active_skill<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
    spec: &GemSpec,
    skill: &'a SkillDef,
    candidates: &[GemEffect<'a>],
) -> MainSkill<'a> {
    let effective = group.slot.as_deref().map(gems::effective_slot);
    let slot = effective.as_deref();
    let tags = gems::gem_tags(env.data, spec);
    let gem_level = gems::gem_level(&env.db, skill, tags, slot, spec.level.unwrap_or(1));
    let socket_quality = group
        .gems
        .iter()
        .position(|gem| std::ptr::eq(gem, spec))
        .map_or(0, |index| {
            socket_quality::bonus(env.doc, env.data, &env.db, group, index)
        });
    let gem_quality = spec.quality.unwrap_or(0)
        + gems::quality_bonus(&env.db, skill, tags, slot)
        + socket_quality;
    let (supports, skill_types) = gems::link_supports(candidates, skill);
    let mut main = MainSkill {
        skill,
        level: None,
        weapon: main_hand(env),
        skill_types,
        slot: slot.map(str::to_owned),
        group: Some(group),
        gem_keywords: tags.iter().cloned().collect(),
        is_default_attack: false,
        actor: SkillActor::Player,
        enabled: true,
        off_hand: false,
        effect: GemEffect {
            skill,
            level: gem_level,
            quality: gem_quality,
            enable_global: spec.enable_global1,
            skill_part: gems::gem_skill_part(skill, spec),
            skill_mine_count: spec.skill_mine_count,
            skill_stage_count: spec.skill_stage_count,
            skill_minion_item_set: spec.skill_minion_item_set,
        },
        own_level_quality: (spec.level.unwrap_or(1), spec.quality.unwrap_or(0)),
        supports,
    };
    let cfg = main.config();
    let (support_lvl, support_qual) = support_gem_bonuses(env, &main.supports, &cfg);
    main.effect.level += support_lvl;
    main.effect.quality += support_qual;
    main.level = main.effect.level_def();
    let disabled = auras::skill_disabled(&env.db, &cfg, group.source.is_some(), &main.skill_types);
    main.enabled =
        !disabled && !main.has_two_triggers() && (!main.is_attack() || main.weapons_usable(env));
    main
}

impl<'a> MainSkill<'a> {
    /// Finds the active skill of the main socket group, or the default attack when the build has
    /// none. Disabled skills still carry `enabled == false` so gem metadata emits.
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
        let doc = env.doc;
        let set = gems::active_skill_set(doc)?;
        if set.groups.is_empty() {
            return None;
        }
        let index = usize::try_from(doc.meta.main_socket_group)
            .unwrap_or(1)
            .clamp(1, set.groups.len())
            - 1;
        let group = &set.groups[index];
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
        let (supports, skill_types) = gems::link_supports(&[], skill);
        let mut main = MainSkill {
            skill,
            level: None,
            weapon: main_hand(env),
            skill_types,
            slot: None,
            group: None,
            gem_keywords: BTreeSet::new(),
            is_default_attack: true,
            actor: SkillActor::Player,
            enabled: true,
            off_hand: false,
            effect: GemEffect {
                skill,
                level: 1,
                quality: 0,
                enable_global: true,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                skill_minion_item_set: None,
            },
            own_level_quality: (1, 0),
            supports,
        };
        main.level = main.effect.level_def();
        main.weapons_usable(env).then_some(main)
    }

    /// Whether a linked support gem has the skill id `support_id`.
    pub(super) fn is_supported_by(&self, support_id: &str) -> bool {
        self.supports.iter().any(|s| s.skill.id == support_id)
    }

    /// The source socket group of this skill, if it came from one.
    pub(super) fn group(&self) -> Option<&'a SkillGroup> {
        self.group
    }

    /// Resolves every enabled active skill in an enabled socket group, paired with its gem count.
    pub(super) fn resolve_group_all(env: &Env<'a>, group: &'a SkillGroup) -> Vec<(Self, u32)> {
        if !group.enabled {
            return Vec::new();
        }
        let (actives, candidates) = group_parts(env, group);
        actives
            .into_iter()
            .filter_map(|(spec, gem)| {
                let skill = build_active_skill(env, group, spec, gem, &candidates);
                let count = group.group_count.unwrap_or(spec.count);
                skill.enabled.then_some((skill, count))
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
    pub(super) fn mod_db<'e>(&self, env: &'e Env<'_>) -> ModDB<'e> {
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
        add_gem_stat_mods(&mut db, &self.effect, env.constants);
        for support in &self.supports {
            add_gem_stat_mods(&mut db, support, env.constants);
            gems::add_support_level_mods(&mut db, support);
        }
        let cfg = self.config();
        modlib::add_extra_skill_mods(&mut db, &cfg);
        gems::add_mine_modifiers(&mut db, &self.skill_types, self.effect.skill_mine_count);
        gems::add_stage_modifiers(&mut db, self.skill, &cfg, self.effect.skill_stage_count);
        if db.flag(&["Cruelty"], &cfg) {
            let effect = env.config.input_number("overrideCruelty").unwrap_or(40.0);
            db.state.set_multiplier("Cruelty", effect.clamp(0.0, 40.0));
        }
        db
    }

    /// True when the weapon type is allowed by the skill (`getWeaponFlags`).
    fn accepts(&self, weapon: &WeaponData) -> bool {
        super::weapon_types::required(&self.skill.id).is_none_or(|types| {
            types.contains(&weapon.item_type.as_str())
                || (weapon.counts_as_all_1h
                    && ONE_HANDED_MELEE.iter().any(|name| types.contains(name)))
        })
    }

    /// The wielded off hand weapon, if it is a real weapon (not a shield).
    fn off_hand_weapon<'e>(env: &'e Env<'_>) -> Option<&'e WeaponData> {
        env.item("Weapon 2")
            .and_then(|item| item.weapon.as_ref())
            .filter(|weapon| weapon::type_info(&weapon.item_type).is_some())
    }

    /// False when a wielded weapon cannot use the skill, which disables it upstream. A dual
    /// wield only skill also needs a weapon in each hand.
    fn weapons_usable(&self, env: &Env<'_>) -> bool {
        let dual_wield_only = self.has_type("DualWieldOnly");
        let main_hand = match self.weapon.as_ref() {
            Some(weapon) if !dual_wield_only || weapon::type_info(&weapon.item_type).is_some() => {
                self.accepts(weapon)
            }
            _ => !dual_wield_only,
        };
        let off_hand = match Self::off_hand_weapon(env) {
            Some(weapon) => self.accepts(weapon),
            None => !dual_wield_only,
        };
        main_hand && off_hand
    }

    /// The off hand pass when the attack uses both weapons (`skillFlags.bothWeaponAttack`).
    pub(super) fn off_hand_pass(&self, env: &Env<'_>) -> Option<Self> {
        let main = self.weapon.as_ref()?;
        let off = Self::off_hand_weapon(env)?;
        if !self.is_attack()
            || self.off_hand
            || weapon::type_info(&main.item_type).is_none()
            || !self.accepts(off)
            || (self.has_type("DualWieldRequiresDifferentTypes")
                && main.item_type == off.item_type
                && !main.counts_as_all_1h
                && !off.counts_as_all_1h)
        {
            return None;
        }
        Some(Self {
            weapon: Some(off.clone()),
            off_hand: true,
            ..self.clone()
        })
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
        self.level.and_then(|l| l.stored_uses).or_else(|| {
            self.supports
                .iter()
                .rev()
                .find_map(|s| s.level_def()?.stored_uses)
        })
    }

    /// Skill types, with those that the linked supports add.
    pub(super) const fn types(&self) -> &BTreeSet<String> {
        &self.skill_types
    }

    pub(super) fn has_type(&self, name: &str) -> bool {
        self.skill_types.contains(name)
    }

    /// True when the skill's first stat set has the base flag (`baseFlags`).
    pub(super) fn has_base_flag(&self, name: &str) -> bool {
        self.skill
            .stat_sets
            .first()
            .is_some_and(|set| set.base_flags.iter().any(|flag| flag == name))
    }

    /// True for traps, mines, and totems (`skillFlags.trap`, `mine`, and `totem`).
    pub(super) fn is_ground_skill(&self) -> bool {
        ["Trapped", "RemoteMined", "SummonsTotem"]
            .iter()
            .any(|name| self.has_type(name))
    }

    /// True for attack skills.
    pub(in super::super) fn is_attack(&self) -> bool {
        self.has_type("Attack")
    }

    /// True for the off-hand pass of a dual-wielded attack.
    pub(super) const fn is_off_hand(&self) -> bool {
        self.off_hand
    }

    fn apply_weapon_flags(&self, flags: &mut ModFlags, keywords: &mut KeywordFlags) {
        if !self.is_attack() {
            return;
        }
        let Some(weapon) = self.weapon.as_ref() else {
            return;
        };
        if weapon.item_type == "None" {
            *flags |= ModFlags::UNARMED;
            return;
        }
        let Some((flag, one_hand, melee)) = weapon::type_info(&weapon.item_type) else {
            return;
        };
        let class_bits = if one_hand { WEAPON_1H } else { WEAPON_2H }
            | if melee { WEAPON_MELEE } else { WEAPON_RANGED };
        *flags |= flag | ModFlags::WEAPON | ModFlags::from_bits(class_bits);
        if flag.contains(ModFlags::BOW) {
            *keywords |= KeywordFlags::BOW;
            if self.has_type("Projectile") {
                *keywords |= KeywordFlags::ARROW;
            }
        }
    }

    fn base_flags_and_keywords(&self) -> (ModFlags, KeywordFlags) {
        let (mut flags, mut keywords) = if self.is_attack() {
            (
                ModFlags::ATTACK | ModFlags::HIT,
                KeywordFlags::ATTACK | KeywordFlags::HIT,
            )
        } else if self.has_base_flag("spell") {
            (ModFlags::SPELL | ModFlags::CAST, KeywordFlags::SPELL)
        } else {
            (ModFlags::CAST, KeywordFlags::NONE)
        };
        for (name, flag) in [
            ("Melee", ModFlags::MELEE),
            ("Projectile", ModFlags::PROJECTILE),
            ("Area", ModFlags::AREA),
        ] {
            if self.has_type(name) {
                flags |= flag;
            }
        }
        if self.has_type("Melee") && self.is_melee_weapon() {
            flags = ModFlags::from_bits(flags.bits() & !ModFlags::PROJECTILE.bits());
        }
        if !self.is_attack() && self.has_type("Damage") {
            flags |= ModFlags::HIT;
        }
        if flags.contains(ModFlags::MELEE) && flags.contains(ModFlags::HIT) {
            flags |= ModFlags::MELEE_HIT;
        }
        keywords = gems::skill_keywords(&self.skill_types, keywords);
        if self.has_base_flag("brand") || self.is_supported_by("SupportBrandSupport") {
            keywords |= KeywordFlags::BRAND;
        }
        self.apply_weapon_flags(&mut flags, &mut keywords);
        (flags, keywords)
    }

    /// Query context for the skill (`skillCfg`).
    pub(in super::super) fn config(&self) -> EvalConfig {
        let (flags, keywords) = self.base_flags_and_keywords();
        let mut conditions = std::collections::HashMap::new();
        if self.is_attack() {
            let hand = if self.off_hand {
                "OffHandAttack"
            } else {
                "MainHandAttack"
            };
            conditions.insert(hand.to_owned(), true);
        }
        EvalConfig {
            flags,
            keyword_flags: keywords,
            skill_types: gems::type_ids_of(&self.skill_types),
            conditions,
            skill_name: Some(self.skill.name.clone()),
            skill_id: Some(self.skill.id.clone()),
            slot_name: self.slot.clone(),
            gem_keywords: self.gem_keywords.clone(),
            skill_part: self.effect.skill_part,
            ..EvalConfig::default()
        }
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

    /// Effective skill distance for `DistanceRamp` and `MeleeProximity`
    /// (`CalcActiveSkill.lua:491`).
    pub(super) fn skill_distance(&self, env: &Env<'_>) -> Option<f64> {
        let key = if self.is_melee() {
            "meleeDistance"
        } else {
            "projectileDistance"
        };
        env.config.number(key)
    }

    /// True when the skill uses melee flags (and is not overridden to ranged by a ranged weapon).
    pub(super) fn is_melee(&self) -> bool {
        self.has_type("Melee") && (!self.is_attack() || self.is_melee_weapon())
    }

    /// True when the active main-hand weapon (or unarmed) is a melee weapon.
    pub(super) fn is_melee_weapon(&self) -> bool {
        self.weapon.as_ref().is_none_or(|w| {
            w.item_type == "None" || weapon::type_info(&w.item_type).is_some_and(|(_, _, m)| m)
        })
    }

    /// True when the skill behaves as a projectile skill (ranged or non-melee-locked).
    pub(super) fn is_projectile(&self) -> bool {
        self.has_type("Projectile") && !self.is_melee()
    }

    /// Time of one use at the base rate, in seconds.
    pub(super) fn base_time(&self, _env: &Env<'_>) -> f64 {
        if self.is_attack() {
            self.weapon.as_ref().map_or(0.0, |w| {
                1.0 / (w.attack_rate * self.attack_rate_multiplier())
            })
        } else {
            self.skill.cast_time.unwrap_or(0.0)
        }
    }

    /// Base critical strike chance in percent.
    pub(super) fn base_crit(&self, _env: &Env<'_>) -> f64 {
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
    let source = format!("Skill:{}", gem.skill.name);
    for m in gems::stat_map_mods(gem.skill, &stats, constants, &source) {
        db.add_mod(m);
    }
}

fn support_gem_bonuses(env: &Env<'_>, supports: &[GemEffect<'_>], cfg: &EvalConfig) -> (u32, u32) {
    let mut db = ModDB::with_parent(&env.db);
    for support in supports {
        add_gem_stat_mods(&mut db, support, env.constants);
    }
    (
        gems::support_gem_bonus(&db, cfg, "level"),
        gems::support_gem_bonus(&db, cfg, "quality"),
    )
}

/// Main hand weapon, or the class unarmed attack.
fn main_hand(env: &Env<'_>) -> Option<WeaponData> {
    // Manifested Dancing Dervishes replace the main hand with the class unarmed attack
    // (`CalcPerform.lua:3584-3590`).
    if !env.db.flag(&["DisableWeapons"], &EvalConfig::default())
        && let Some(weapon) = env.item("Weapon 1").and_then(|item| item.weapon.clone())
    {
        return Some(weapon);
    }
    let max = usize::try_from(env.class_id)
        .ok()
        .and_then(|i| UNARMED_MAX.get(i))
        .copied()?;
    let mut damage = [(0.0, 0.0); 5];
    damage[0] = (UNARMED_MIN, max);
    Some(WeaponData {
        item_type: "None".to_owned(),
        damage,
        attack_rate: UNARMED_RATE,
        crit_chance: 0.0,
        range: None,
        counts_as_all_1h: false,
    })
}
