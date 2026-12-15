//! Active skill and support gems (`CalcActiveSkill.lua` and `CalcTools.lua` upstream): stat
//! interpolation, per-skill and shared `SkillStatMap` templates, quality stats, and support links.

mod choices;
mod default_attack;
mod forms;
mod gem_limits;
mod granted_effects;
mod groups;
pub(super) mod minions;
pub(super) mod presence;
mod saved_gems;
mod scalar;
mod stats;
mod support_colors;
mod supports;
pub(super) mod totems;

pub(super) use self::stats::{base_crit_chance, base_multiplier, decay, level_def};

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatTag};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillLevelDef, StatSetDef};

use super::setup::weapon_sets;
use super::stat_map::{self, Sink};
pub(super) use choices::skill_choices;
use default_attack::DEFAULT_ATTACK;
use default_attack::granted_skill_level;
pub(super) use default_attack::unarmed_attack;
pub(super) use forms::apply_form;
pub use gem_limits::group_display_label;
pub(super) use gem_limits::{GemLimits, add_gem_warnings};
pub use granted_effects::{gem_data, has_global_effect};
pub(super) use granted_effects::{gem_effects, supported_skill};
pub use groups::with_granted_groups;
pub(super) use groups::{MonsterExplosion, explode_sources};
pub(super) use groups::{granted_skill, with_thorns, with_tree_groups, with_usable_item_levels};
pub(super) use groups::{with_granted_groups_of, with_main_group_in_list};
pub(super) use saved_gems::{with_known_gems, with_valid_gem_levels};
pub use stats::gem_instance_stats;
pub(super) use stats::instance_stats;
pub(super) use support_colors::{support_color, support_color_mods};
pub use supports::{compatible_support_skill_ids, gem_states};
pub(super) use supports::{
    gem_level, inherited_level_offset, link_supports, with_global_quality,
    without_granted_corruption,
};
use supports::{support_gem_bonuses, support_level};

/// The skill that the build marks as main skill, with the gems of its socket group.
pub(super) struct MainSkill<'a> {
    pub skill: &'a SkillDef,
    /// Gem instance of the skill. `None` for the default attack.
    pub gem: Option<&'a GemSpec>,
    /// Granted skill level when `gem` is `None` (default weapon/unarmed attack).
    pub default_level: u32,
    /// Gems of the socket group, which can link supports. Empty for the default attack.
    pub group_gems: &'a [GemSpec],
    /// The minion that uses the skill. `None` for a skill that the player uses.
    pub minion: Option<MinionUse<'a>>,
    /// Whether `gem` is a support gem that grants the skill.
    pub granted_by_support: bool,
}

/// How a minion uses a skill.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct MinionUse<'a> {
    /// The skill that summons the minion.
    pub summon: &'a SkillDef,
    /// Skill types of `summon`, including the types that its supports add.
    pub summon_types: &'a BTreeSet<String>,
    /// Level of the minion.
    pub level: u32,
    /// Index of the stat set of the skill.
    pub stat_set_index: usize,
}

impl MainSkill<'_> {
    /// True when the skill comes from a gem instance (upstream `srcInstance`). The weapon default
    /// attacks come from the `Default Attack` socket group (`CalcSetup.lua:1848`); only the
    /// unarmed fallback has no source (`CalcSetup.lua:2450`).
    pub(super) fn has_source(&self) -> bool {
        self.minion.is_none() && (self.gem.is_some() || self.skill.id != DEFAULT_ATTACK)
    }
}

/// Skill types that map directly to [`KeywordFlags`].
const SKILL_KEYWORDS: [(&str, KeywordFlags); 13] = [
    ("Physical", KeywordFlags::PHYSICAL),
    ("Lightning", KeywordFlags::LIGHTNING),
    ("Cold", KeywordFlags::COLD),
    ("Fire", KeywordFlags::FIRE),
    ("Chaos", KeywordFlags::CHAOS),
    ("Attack", KeywordFlags::ATTACK),
    ("Spell", KeywordFlags::SPELL),
    ("Minion", KeywordFlags::MINION),
    ("Aura", KeywordFlags::AURA),
    ("AppliesCurse", KeywordFlags::CURSE),
    ("Warcry", KeywordFlags::WARCRY),
    ("Movement", KeywordFlags::MOVEMENT),
    ("Vaal", KeywordFlags::VAAL),
];

/// Derives keyword flags from a skill's resolved `skill_types` set.
pub(super) fn keyword_flags_for_types(types: &BTreeSet<String>) -> KeywordFlags {
    let mut keywords = KeywordFlags::NONE;
    for (name, kw) in SKILL_KEYWORDS {
        if types.contains(name) {
            keywords |= kw;
        }
    }
    keywords
}

/// Modifiers and data that an active skill and its supports add.
#[derive(Debug, Default)]
pub(super) struct SkillSetup {
    /// Modifiers for the skill modifier list (excluding `GlobalEffect` mods).
    pub mods: Vec<Mod>,
    /// `GlobalEffect` modifiers collected from the skill and its supports.
    pub global_mods: Vec<GlobalMod>,
    /// `SkillData` entries, for example `FireMin`.
    pub data: BTreeMap<String, f64>,
    /// Decay rates from another stat set, when the selected set has no rates.
    pub alternate_decay: decay::Rates,
    /// `SkillData` entries with a text value, for example `corpseExplosionDamageType`.
    pub text_data: BTreeMap<String, String>,
    /// Skill types of the active skill, including the types that supports add.
    pub types: BTreeSet<String>,
    /// Skill flags set by `stat_set.base_flags` and `stat_map` entries (`skillFlag`).
    pub skill_flags: BTreeSet<String>,
    /// Active `stat_sets` index selected for the main skill (`gem.stat_set_indexes`).
    pub stat_set_index: usize,
    /// Extra gem levels from the modifiers of the player (`GemProperty`), or the levels that the
    /// skill inherits from the skill that grants it.
    pub level_bonus: f64,
    /// Extra gem levels granted by linked supports (`SupportedGemProperty`).
    pub support_level_bonus: f64,
    /// Extra gem levels from items and other global modifiers (`GemGlobalLevel`).
    pub global_level_bonus: f64,
    /// Extra gem quality granted by linked supports (`SupportedGemProperty`).
    pub support_quality_bonus: u32,
    /// Names of the linked support gems.
    pub supports: Vec<String>,
    /// True when the gem is corrupted. It sets the skill condition `GemCorrupted`.
    pub gem_corrupted: bool,
    /// Indexes into `mods` and the `scalar` stat map name that scales each value.
    pub scaled_mods: Vec<(usize, String)>,
    /// Modifiers that `MinionModifier` stats give to the minions of the skill.
    pub minion_mods: Vec<Mod>,
    /// Skills that `ExtraMinionSkill` stats give to the minions of the skill.
    pub extra_minion_skills: Vec<String>,
    /// The explosion of the enemies that the player kills, for the skill `EnemyExplode`.
    pub monster_explosion: Option<MonsterExplosion>,
    /// Name of the skill that summons the minion that uses the skill (`summonSkillName`). `None`
    /// for a skill of the player.
    pub summon_name: Option<String>,
}

/// One converted modifier tagged with a `GlobalEffect`.
#[derive(Debug, Clone)]
pub(super) struct GlobalMod {
    /// Effect type, for example `"Buff"`, `"Aura"`, `"Debuff"`, or `"Curse"`.
    pub effect_type: String,
    /// Effect name, or the owning skill name when omitted.
    pub effect_name: String,
    /// Optional condition required on the player for this buff to apply (`effectCond`).
    pub effect_cond: Option<String>,
    /// Actors that the effect applies to.
    pub scope: EffectScope,
    /// True when a Remnant gives the modifier (`remnant = true`).
    pub remnant: bool,
    /// True when the modifier came from the active skill rather than a linked support.
    pub from_active_skill: bool,
    /// Converted modifier (including `ModTag::Unscalable` when `unscalable` is true). A `FLAG`
    /// modifier has the number that upstream keeps as its value.
    pub modifier: Mod,
    /// Name of the `scalar` multiplier that scales the modifier value, if any.
    pub scalar: Option<String>,
    /// The tags of the data, which the export of party buffs writes.
    pub raw_tags: Vec<StatTag>,
}

/// Actors that a global effect applies to (`CalcActiveSkill.lua:1094`).
#[derive(Debug, Clone, Copy)]
pub(super) struct EffectScope {
    /// The player does not get the effect (`applyNotPlayer`).
    pub not_player: bool,
    /// Minions get the effect (`applyMinions`).
    pub minions: bool,
}

/// Deterministic 32-bit FNV-1a id for a `PoE` 2 skill type name.
#[must_use]
pub fn skill_type_id(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Resolves the gem definition of a gem instance, if available.
pub(super) fn gem_def<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    let by_id = gem.gem_id.as_deref().and_then(|id| {
        data.gem_by_id(id)
            .or_else(|| data.gems.iter().find(|def| def.game_id == id))
    });
    // Gems of different variants can have the same game ID.
    let of_variant = |def: &&GemDef| {
        gem.skill_id
            .as_ref()
            .is_none_or(|id| *id == def.granted_effect_id)
    };
    by_id.filter(of_variant).or_else(|| {
        let named = data.gem_by_name(&gem.name_spec);
        let Some(skill_id) = gem.skill_id.as_deref() else {
            return match gem.gem_id {
                Some(_) => named,
                None => saved_gems::gem_of_name(data, &gem.name_spec),
            };
        };
        // An active gem and a support gem can have the same name.
        named
            .filter(|def| def.granted_effect_id == skill_id)
            .or_else(|| {
                data.gems
                    .iter()
                    .find(|def| def.granted_effect_id == skill_id)
            })
            .or(named)
    })
}

/// Resolves the skill of a gem instance.
pub(super) fn gem_skill<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    by_id.or_else(|| data.skill_for_gem(gem_def(data, gem)?))
}

/// Finds the main skill: the main active gem of the main socket group of the active skill set.
pub(super) fn find_main_skill<'a>(
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let group = active_skill_set(doc)?.groups.get(main_group_index(doc)?)?;
    group_main_skill(group, data)
}

/// Index of the main socket group in the active skill set. A main group after the last group
/// selects the last group (`CalcSetup.lua:2157`).
pub(super) fn main_group_index(doc: &BuildDocument) -> Option<usize> {
    let last = active_skill_set(doc)?.groups.len().checked_sub(1)?;
    let index = usize::try_from(doc.meta.main_socket_group)
        .ok()?
        .checked_sub(1)?;
    Some(index.min(last))
}

/// The skill that `group` selects as its main skill.
pub(super) fn group_main_skill<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let actives: Vec<MainSkill<'a>> = group_active_skills(group, data).collect();
    let index = usize::try_from(group.main_active_skill)
        .ok()
        .unwrap_or(1)
        .saturating_sub(1);
    let clamped = index.min(actives.len().saturating_sub(1));
    actives.into_iter().nth(clamped)
}

/// Enabled active (non-support) skills of a socket group, each with the gems of the group.
pub(super) fn group_active_skills<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = MainSkill<'a>> {
    granted_effects::active_skills(&group.gems, data).map(|(_, main)| main)
}

/// Returns each enabled active skill of `group` with the index of its gem, in `main_active_skill`
/// index order.
#[must_use]
pub fn group_active_skill_entries<'a>(
    data: &'a GameDataBundle,
    group: &'a SkillGroup,
) -> Vec<(usize, &'a SkillDef)> {
    granted_effects::active_skills(&group.gems, data)
        .map(|(gem_index, main)| (gem_index, main.skill))
        .collect()
}

/// Returns the active skill set, falling back to the first skill set.
pub(super) fn active_skill_set(doc: &BuildDocument) -> Option<&pob_core::build_xml::SkillSet> {
    doc.skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
}

/// Like [`active_skill_set`], for a change of the set.
pub(super) fn active_skill_set_mut(
    doc: &mut BuildDocument,
) -> Option<&mut pob_core::build_xml::SkillSet> {
    let active = doc.active_skill_set;
    let index = doc.skill_sets.iter().position(|set| set.id == active);
    doc.skill_sets.get_mut(index.unwrap_or(0))
}

/// Resolves the 0-based active `stat_sets` index for `skill` from `gem.stat_set_indexes`.
pub(super) fn selected_stat_set_index(skill: &SkillDef, gem: Option<&GemSpec>) -> usize {
    let raw = gem
        .and_then(|g| g.stat_set_indexes.get(&skill.id))
        .copied()
        .and_then(|idx| idx.checked_sub(1))
        .map_or(0, |idx| idx as usize);
    if raw < skill.stat_sets.len() { raw } else { 0 }
}

struct EntryMergeCtx<'a> {
    owner_name: &'a str,
    base: f64,
    types: &'a BTreeSet<String>,
    constants: &'a Poe2Constants,
    options: BuildOptions<'a>,
}

/// Switches of a skill build.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct BuildOptions<'a> {
    /// Collect the global stat mods of the entries.
    pub collect_globals: bool,
    /// Apply the alternate quality stats (`GemlingQuality`).
    pub include_alt_quality: bool,
    /// The minion that uses the skill.
    pub minion: Option<MinionUse<'a>>,
    /// The gem is a support gem that grants the skill, so supports do not change its level.
    pub granted_by_support: bool,
    /// The modifiers of the player that change the level of the supports.
    pub level_db: &'a dyn ModStore,
}

fn merge_entry_stat_sets(
    entry_skill: &SkillDef,
    entry_level: u32,
    entry_quality: u32,
    is_active_skill: bool,
    ctx: &EntryMergeCtx<'_>,
    setup: &mut SkillSetup,
) {
    let source = format!("Skill:{}", entry_skill.id);
    let primary_idx = setup.stat_set_index;
    let actor_level = ctx
        .options
        .minion
        .filter(|_| is_active_skill)
        .map(|minion| f64::from(minion.level));
    let mut sink = Sink {
        owner_name: ctx.owner_name,
        source: &source,
        types: ctx.types,
        collect_globals: ctx.options.collect_globals,
        only_globals: false,
        is_active_skill,
        selected_globals: BTreeSet::new(),
        setup,
    };
    let mut merge_set = |set: &StatSetDef, only_globals: bool| {
        sink.only_globals = only_globals;
        let stats = instance_stats(
            entry_skill,
            set,
            entry_level,
            entry_quality,
            ctx.options.include_alt_quality,
            ctx.base,
            actor_level,
        );
        stat_map::merge_stats(set, &stats, ctx.constants, &mut sink);
        stat_map::merge_base_mods(set, &mut sink);
    };
    if !is_active_skill {
        for set in &entry_skill.stat_sets {
            merge_set(set, false);
        }
        return;
    }
    if let Some(set) = entry_skill.stat_sets.get(primary_idx) {
        merge_set(set, false);
    }
    if !ctx.options.collect_globals {
        return;
    }
    for (idx, set) in entry_skill.stat_sets.iter().enumerate() {
        if idx != primary_idx {
            merge_set(set, true);
        }
    }
}

/// Adds the `reservationMultiplier` of a skill level (`CalcActiveSkill.lua:753`, `832`).
fn add_reservation_multiplier(skill: &SkillDef, lvl: &SkillLevelDef, setup: &mut SkillSetup) {
    if let Some(res_mult) = lvl.reservation.get("reservationMultiplier").copied() {
        let source = format!("Skill:{}", skill.id);
        setup.mods.push(
            Mod::number("ReservationMultiplier", ModType::More, res_mult).with_source(&source),
        );
    }
}

/// Sets the stored uses of a skill level. The level of the active skill replaces the one of its
/// supports (`CalcActiveSkill.lua:782`, `854`).
fn set_stored_uses(lvl: &SkillLevelDef, setup: &mut SkillSetup) {
    if let Some(uses) = lvl.stored_uses {
        setup.data.insert("storedUses".to_owned(), f64::from(uses));
    }
}

/// Adds the player versus player damage modifier of the level of an active skill or support
/// (`CalcActiveSkill.lua:782-784`, `859-861`).
fn add_pvp_level_mod(skill: &SkillDef, lvl: &SkillLevelDef, setup: &mut SkillSetup) {
    if let Some(value) = lvl.pvp_damage_multiplier {
        let source = format!("Skill:{}", skill.id);
        setup
            .mods
            .push(Mod::number("PvpDamageMultiplier", ModType::More, value).with_source(&source));
    }
}

fn add_support_level_mods(support: &SkillDef, sup_level: u32, setup: &mut SkillSetup) {
    let Some(lvl) = level_def(support, sup_level) else {
        return;
    };
    let source = format!("Skill:{}", support.id);
    if let Some(mana_mult) = lvl.mana_multiplier {
        setup.mods.push(
            Mod::number("SupportManaMultiplier", ModType::More, mana_mult).with_source(&source),
        );
    }
    add_reservation_multiplier(support, lvl, setup);
    if let Some(cooldown) = lvl.cooldown {
        setup
            .mods
            .push(Mod::number("CooldownRecovery", ModType::Base, cooldown).with_source(&source));
    }
    add_pvp_level_mod(support, lvl, setup);
    set_stored_uses(lvl, setup);
    if let Some(extra_spirit) = lvl.reservation.get("spiritReservationFlat").copied() {
        setup
            .mods
            .push(Mod::number("ExtraSpirit", ModType::Base, extra_spirit).with_source(&source));
    }
}

/// Builds the modifiers of an active skill and its linked supports.
pub(super) fn build_skill(
    skill: &SkillDef,
    gem: Option<&GemSpec>,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: &Poe2Constants,
    env_level_bonus: f64,
    options: BuildOptions<'_>,
) -> SkillSetup {
    let active_set_idx = options.minion.map_or_else(
        || selected_stat_set_index(skill, gem),
        |minion| minion.stat_set_index,
    );
    let mut setup = SkillSetup {
        types: skill.skill_types.iter().cloned().collect(),
        stat_set_index: active_set_idx,
        summon_name: options.minion.map(|minion| minion.summon.name.clone()),
        ..SkillSetup::default()
    };
    if let Some(active_set) = skill.stat_sets.get(active_set_idx) {
        setup
            .skill_flags
            .extend(active_set.base_flags.iter().cloned());
    }
    if setup.types.contains("Attack") && !setup.skill_flags.contains("nonWeaponAttack") {
        setup.skill_flags.insert("attack".to_owned());
    }
    let base = constants.game_constants.skill_damage_base_effectiveness;
    let linked = if let Some(minion) = &options.minion {
        supports::link_minion_supports(group_gems, data, minion, &mut setup.types)
    } else {
        link_supports(group_gems, data, skill, &mut setup.types)
    };
    for (support, _) in &linked {
        setup.supports.push(support.name.clone());
    }
    // Supports add their flags, such as `totem`, to the skills they support, but not to the skills
    // of minions (`addFlags`, `CalcActiveSkill.lua:227`).
    if options.minion.is_none() {
        let added = linked
            .iter()
            .flat_map(|(support, _)| support.add_flags.iter());
        setup.skill_flags.extend(added.cloned());
    }
    let (supp_lvl, supp_qual) = if options.granted_by_support {
        (0.0, 0)
    } else {
        let first = granted_effects::first_granted_effect(data, gem, skill);
        let gem_linked = gem.map(|gem| granted_effects::gem_supports(data, gem, group_gems));
        support_gem_bonuses(
            gem_linked.as_deref().unwrap_or(&linked),
            first,
            gem,
            (data, options.level_db),
            constants,
            options.include_alt_quality,
            base,
        )
    };
    setup.support_level_bonus = supp_lvl;
    setup.global_level_bonus = env_level_bonus;
    setup.support_quality_bonus = supp_qual;
    if let Some(gem) = gem {
        supports::add_corruption_mods(gem, &mut setup);
    }
    let types = setup.types.clone();
    let level = gem_level(skill, gem, env_level_bonus + supp_lvl);
    let quality = gem.and_then(|g| g.quality).unwrap_or(0) + supp_qual;
    if let Some(lvl) = level_def(skill, level) {
        add_reservation_multiplier(skill, lvl, &mut setup);
    }
    // Upstream merges the modifiers of the supports before those of the active skill
    // (`CalcActiveSkill.lua:747`, `820`), which orders the buffs and their modifiers.
    let mut all = Vec::new();
    for (support, support_gem) in &linked {
        let sup_level = support_level(support, support_gem, data, options.level_db);
        add_support_level_mods(support, sup_level, &mut setup);
        all.push((*support, sup_level, support_gem.quality.unwrap_or(0), false));
    }
    all.push((skill, level, quality, true));
    if let Some(lvl) = level_def(skill, level) {
        set_stored_uses(lvl, &mut setup);
        add_pvp_level_mod(skill, lvl, &mut setup);
    }
    let ctx = EntryMergeCtx {
        owner_name: &skill.name,
        base,
        types: &types,
        constants,
        options,
    };
    for (entry_skill, entry_level, entry_quality, is_active) in all {
        merge_entry_stat_sets(
            entry_skill,
            entry_level,
            entry_quality,
            is_active,
            &ctx,
            &mut setup,
        );
    }
    setup.alternate_decay = decay::alternate_rates(skill, (level, quality), &ctx, &setup);
    setup
}

/// Builds the modifiers of the main skill and the supports of its socket group.
pub(super) fn build(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    level_bonus: f64,
    include_alt_quality: bool,
    level_db: &dyn ModStore,
) -> SkillSetup {
    build_skill(
        main.skill,
        main.gem,
        main.group_gems,
        data,
        constants,
        level_bonus,
        BuildOptions {
            collect_globals: false,
            include_alt_quality,
            minion: main.minion,
            granted_by_support: main.granted_by_support,
            level_db,
        },
    )
}

/// Modifiers that the player has only for the skill with the configuration `cfg`
/// (`ExtraSkillMod`).
pub(super) fn extra_skill_mods(db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    db.tabulate(Some(ModType::List), &["ExtraSkillMod"], cfg)
        .into_iter()
        .filter_map(|entry| minions::list_entry_mod(db, entry.source_mod, cfg, ""))
        .collect()
}

/// Enabled skill groups in the active skill set, of both weapon sets.
pub(super) fn enabled_groups(doc: &BuildDocument) -> impl Iterator<Item = &SkillGroup> {
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .filter(|group| group.enabled)
}

/// Skill groups in active-set order and whether they are enabled and use `weapon_set`.
pub(super) fn groups_with_activity(
    doc: &BuildDocument,
    weapon_set: u32,
) -> impl Iterator<Item = (&SkillGroup, bool)> {
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .map(move |group| {
            (
                group,
                group.enabled && weapon_sets::in_use(doc, group, weapon_set),
            )
        })
}
