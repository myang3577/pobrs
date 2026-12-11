//! Character setup (`CalcSetup.lua` upstream): class, level, base constants, and active sets.

pub(super) mod weapon_sets;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, ConfigSet, ItemSet, SkillGroup};
use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag, PercentStatTag,
};
use pob_data_gen::constants::{
    Poe2Constants, Poe2GameConstants, Poe2MiscConstants, register_high_precision_mods,
};
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use super::config::ConfigView;
use super::items::{self, Gear};
use super::offence::Warcries;
use super::skill;
use super::skill::minions::{MinionBuff, RaisedMinions};
use super::{MAX_LEVEL, config, tree};
use crate::mod_parser::{ParseResult, parse_mod_with_source};

/// Life per character level (`life_per_level`).
const LIFE_PER_LEVEL: f64 = 12.0;
/// Life that comes with the level multiplier: `12 * level + 16`.
const LIFE_BASE: f64 = 16.0;
/// Mana per character level (`mana_per_level`).
const MANA_PER_LEVEL: f64 = 4.0;
/// Mana that comes with the level multiplier: `4 * level + 30`.
const MANA_BASE: f64 = 30.0;
/// Accuracy per character level (`accuracy_rating_per_level`).
const ACCURACY_PER_LEVEL: f64 = 6.0;
/// Base evasion rating (`base_evasion_rating`).
const BASE_EVASION: f64 = 7.0;
/// Base critical damage bonus in percent (`base_critical_hit_damage_bonus`).
const BASE_CRIT_BONUS: f64 = 100.0;
/// Highest critical hit chance in percent.
const CRIT_CHANCE_CAP: f64 = 100.0;
/// Base maximum resistance in percent (`base_maximum_all_resistances_%`).
const BASE_MAX_RESIST: f64 = 75.0;
/// Base maximum block chance in percent.
const BASE_MAX_BLOCK: f64 = 50.0;
/// Resistance penalty of the final act, used when the config sets none.
const DEFAULT_RESIST_PENALTY: f64 = -60.0;
/// Mana regeneration per mana per second (`ManaRegenBase`): 240% per minute.
const MANA_REGEN_BASE: f64 = 240.0 / 60.0 / 100.0;

/// Attribute requirement entry of one active skill gem (`requirementsTableGems`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GemRequirement {
    pub str_req: f64,
    pub dex_req: f64,
    pub int_req: f64,
    pub is_melee: bool,
}

/// The state that the calculation steps share.
#[derive(Debug)]
pub(super) struct Env<'a> {
    /// Player modifiers.
    pub db: ModDB<'a>,
    /// Enemy modifiers (`enemyDB` upstream).
    pub enemy_db: ModDB<'static>,
    /// Character level, clamped to `1..=100`.
    pub level: u32,
    /// Effective enemy level (`1..=85`).
    pub enemy_level: u32,
    /// Config inputs of the active config set.
    pub config: ConfigView,
    /// Defences and weapon data of the equipped items.
    pub gear: Gear,
    /// Names of notables or keystones that items allocate (`Allocates <name>`).
    pub allocates: Vec<String>,
    /// Passive node IDs already allocated by the tree or granted by `Allocates`.
    pub allocated_nodes: BTreeSet<u32>,
    /// Keystones whose tree node stats have already been merged.
    pub applied_keystones: BTreeSet<String>,
    /// Skill-specific exposure effect (`<Element>ExposureEffect` increased) by exposure mod
    /// source and exposure stat (`CalcPerform.lua:3457`).
    pub skill_exposure_effect: BTreeMap<(String, String), f64>,
    /// Attribute requirements of enabled non-support gems (`requirementsTableGems`).
    pub gem_reqs: Vec<GemRequirement>,
    /// Aggregate support gem attribute requirements (`[str, dex, int]`).
    pub support_gem_reqs: [f64; 3],
    /// The enabled warcries that exert the attacks of the main skill.
    pub warcries: Warcries,
    /// Highest limit of each minion type that an enabled skill summons.
    pub minion_limits: BTreeMap<String, f64>,
    /// Whether the actor is a minion.
    pub is_minion: bool,
    /// Minion types of the spectres and of the tamed beasts of the build.
    pub raised_minions: RaisedMinions,
    /// Buffs that the skills of the player give to a minion.
    pub minion_buffs: Vec<MinionBuff>,
    /// Messages about unusable input.
    pub warnings: Vec<String>,
    /// Passive tree class id, which selects the unarmed weapon data.
    pub class_id: Option<u32>,
    /// Increased item rarity before the buffs of flasks and charms. Upstream reads it before it
    /// merges them (`CalcPerform.lua:1450`).
    pub loot_rarity_inc: f64,
    /// `data.misc` constants.
    pub(super) misc: Poe2MiscConstants,
    /// `data.gameConstants` constants.
    pub(super) game_constants: Poe2GameConstants,
    /// The environment of the other weapon set, when a skill group uses that set.
    pub(super) other_set: Option<Box<Env<'static>>>,
}

impl Env<'_> {
    /// Creates an environment without modifiers.
    pub(super) fn new(constants: &Poe2Constants) -> Self {
        Self {
            db: ModDB::new(),
            enemy_db: ModDB::new(),
            level: 0,
            enemy_level: 0,
            config: ConfigView::default(),
            gear: Gear::default(),
            allocates: Vec::new(),
            allocated_nodes: BTreeSet::new(),
            applied_keystones: BTreeSet::new(),
            skill_exposure_effect: BTreeMap::new(),
            gem_reqs: Vec::new(),
            support_gem_reqs: [0.0; 3],
            warcries: Warcries::default(),
            minion_limits: BTreeMap::new(),
            is_minion: false,
            raised_minions: RaisedMinions::default(),
            minion_buffs: Vec::new(),
            warnings: Vec::new(),
            class_id: None,
            loot_rarity_inc: 0.0,
            misc: constants.misc,
            game_constants: constants.game_constants,
            other_set: None,
        }
    }

    /// The environment of the weapon set that `group` uses.
    pub(super) fn of_group(&self, doc: &BuildDocument, group: &SkillGroup) -> &Env<'_> {
        self.other_set
            .as_deref()
            .filter(|_| !weapon_sets::in_use(doc, group))
            .unwrap_or(self)
    }

    /// Returns a child `ModDB` that resolves `actor = "enemy"` against `self.enemy_db`.
    pub(super) fn with_enemy(&self) -> ModDB<'_> {
        let mut db = ModDB::with_parent(&self.db);
        db.state.actors.insert("enemy".to_owned(), &self.enemy_db);
        db
    }

    /// Whether the alternate gem quality stats apply. Only allocated passives enable them
    /// (`CalcSetup.lua:1142`).
    pub(super) fn gemling_quality(&self) -> bool {
        let tree_cfg = EvalConfig {
            source: Some("Tree".to_owned()),
            ..EvalConfig::default()
        };
        self.db.flag(&["GemlingQuality"], &tree_cfg)
    }

    /// Adds the mods of one modifier line. Lines that are not fully read are reported.
    pub(super) fn add_line(&mut self, line: &str, source: &str) {
        let result = parse_mod_with_source(line, source);
        self.add_parsed(&result, line);
    }

    /// Adds a parse result, or reports the line when it is not fully read.
    pub(super) fn add_parsed(&mut self, result: &ParseResult, line: &str) {
        if result.unparsed_remainder.is_none() {
            self.db.add_list(&result.mods);
        } else {
            let message = format!("unparsed modifier line: {line}");
            if !self.warnings.contains(&message) {
                self.warnings.push(message);
            }
        }
    }
}

/// Builds the environment of the active setup of `doc`.
pub(super) fn build_env(
    doc: &BuildDocument,
    tree_data: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Env<'static> {
    let level = doc.meta.level.clamp(1, MAX_LEVEL);
    let config_set = active_config(doc);
    let view = ConfigView::new(config_set);
    let mut env = Env {
        level,
        enemy_level: level.min(85),
        config: view,
        raised_minions: RaisedMinions::new(&doc.meta),
        ..Env::new(constants)
    };
    register_high_precision_mods(&constants.high_precision_mods, &mut env.db.state);
    let class = resolve_class(doc, tree_data);
    env.class_id = class.map(|c| c.id);
    if class.is_none() {
        env.warnings
            .push("class not found in the passive tree".to_owned());
    }
    seed_base(&mut env, class, constants);
    let second_set = active_item_set(doc).is_some_and(|set| set.use_second_weapon_set);
    let weapon_set = format!("Condition:WeaponSet{}", if second_set { 2 } else { 1 });
    env.db.add_mod(Mod::flag(&weapon_set));
    tree::apply_tree(&mut env, doc, tree_data, data);
    // The items read the flags of these modifiers.
    config::apply_custom_mods(&mut env);
    let deferred_bonded = items::apply_items(&mut env, doc, data);
    tree::apply_allocates(&mut env, tree_data);
    items::finalize_bonded_items(&mut env, deferred_bonded, data);
    config::apply_config(&mut env, constants);
    tree::apply_pending_keystones(&mut env, tree_data);
    if env.applied_keystones.contains("Hollow Palm Technique")
        && items::hands_empty(&env, doc, data)
    {
        env.db.state.set_condition("HollowPalm", true);
    }
    apply_gem_info(&mut env, doc, data);
    items::apply_bonus_effects(&mut env);
    env
}

/// `calcLib.getGemStatRequirement`: gem attribute requirement for a level requirement and weight.
#[must_use]
pub fn gem_stat_requirement(level_req: u32, multi: u32, is_support: bool) -> f64 {
    if multi == 0 || is_support {
        return 0.0;
    }
    let req = ((5.0 + (f64::from(level_req) - 3.0) * 1.7) * (f64::from(multi) / 100.0).powf(0.9))
        .round()
        + 4.0;
    if req < 8.0 { 0.0 } else { req }
}

fn count_support_color(def: &GemDef, counts: &mut [u32; 3]) {
    if def.req_str > 0 && def.req_str >= def.req_dex && def.req_str >= def.req_int {
        counts[0] += 1;
    } else if def.req_dex > 0 && def.req_dex >= def.req_int {
        counts[1] += 1;
    } else if def.req_int > 0 {
        counts[2] += 1;
    }
}

fn collect_gem_req(
    env: &mut Env,
    gem: &pob_core::build_xml::GemSpec,
    def: &GemDef,
    sk: Option<&pob_data_gen::game_data::SkillDef>,
) {
    let lvl_req = sk
        .and_then(|s| skill::level_def(s, gem.level.unwrap_or(1)))
        .map_or(1, |l| l.level_requirement);
    let is_melee = def.tags.iter().any(|t| t == "melee")
        || sk.is_some_and(|s| s.skill_types.iter().any(|t| t == "Melee"));
    let str_req = gem_stat_requirement(lvl_req, def.req_str, false);
    let dex_req = gem_stat_requirement(lvl_req, def.req_dex, false);
    let int_req = gem_stat_requirement(lvl_req, def.req_int, false);
    if str_req > 0.0 || dex_req > 0.0 || int_req > 0.0 {
        env.gem_reqs.push(GemRequirement {
            str_req,
            dex_req,
            int_req,
            is_melee,
        });
    }
}

fn record_group_gems(
    env: &mut Env,
    data: &GameDataBundle,
    group: &SkillGroup,
    counts: &mut [u32; 3],
    motes: &mut [u32; 3],
) {
    for gem in group.gems.iter().filter(|g| g.enabled) {
        let Some(def) = skill::gem_def(data, gem) else {
            continue;
        };
        if group.enabled && def.is_support {
            count_support_color(def, counts);
        } else if !def.is_support && group.source.is_none() {
            collect_gem_req(env, gem, def, skill::gem_skill(data, gem));
            count_motes(def, motes);
        }
    }
}

/// Adds the Virtuous Barrier motes of one active gem (`virtuousMoteSkillCount` upstream): two
/// per required attribute for a single-attribute gem, otherwise one per required attribute.
fn count_motes(def: &GemDef, motes: &mut [u32; 3]) {
    let required = [def.req_str, def.req_dex, def.req_int].map(|req| req > 0);
    let value = if required.iter().filter(|r| **r).count() == 1 {
        2
    } else {
        1
    };
    for (mote, needed) in motes.iter_mut().zip(required) {
        if needed {
            *mote += value;
        }
    }
}

/// Counts the different crossbow ammunition and grenade skills of the enabled socket groups
/// (`CalcPerform.lua:1399-1407`).
fn fired_skill_types(doc: &BuildDocument, data: &GameDataBundle) -> [f64; 2] {
    let mut kinds: [BTreeSet<&str>; 2] = [BTreeSet::new(), BTreeSet::new()];
    let Some(set) = skill::active_skill_set(doc) else {
        return [0.0; 2];
    };
    let main_idx = usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|v| v.checked_sub(1));
    for (idx, group) in set.groups.iter().enumerate() {
        if Some(idx) != main_idx && !group.enabled {
            continue;
        }
        for entry in skill::group_active_skills(group, data) {
            for (set, kind) in kinds.iter_mut().zip(["CrossbowAmmoSkill", "Grenade"]) {
                if entry.skill.skill_types.iter().any(|t| t == kind) {
                    set.insert(entry.skill.id.as_str());
                }
            }
        }
    }
    kinds.map(|set| f64::from(u32::try_from(set.len()).unwrap_or(u32::MAX)))
}

fn apply_gem_info(env: &mut Env, doc: &BuildDocument, data: &GameDataBundle) {
    let Some(set) = skill::active_skill_set(doc) else {
        return;
    };
    let main_idx = usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|v| v.checked_sub(1));
    let mut counts = [0_u32; 3];
    // Every build starts with three motes of each attribute.
    let mut motes = [3_u32; 3];
    for (idx, group) in set.groups.iter().enumerate() {
        if group.enabled || Some(idx) == main_idx {
            record_group_gems(env, data, group, &mut counts, &mut motes);
        }
    }
    let [ammo, grenades] = fired_skill_types(doc, data);
    env.db.state.set_multiplier("AmmoTypes", ammo);
    env.db.state.set_multiplier("GrenadeTypes", grenades);
    for (name, count) in ["Strength", "Dexterity", "Intelligence"].iter().zip(motes) {
        env.db
            .state
            .set_multiplier(&format!("{name}MoteSkillCount"), f64::from(count));
    }
    let [red, green, blue] = counts;
    env.db
        .state
        .set_multiplier("RedSupportGems", f64::from(red));
    env.db
        .state
        .set_multiplier("GreenSupportGems", f64::from(green));
    env.db
        .state
        .set_multiplier("BlueSupportGems", f64::from(blue));
    env.support_gem_reqs = counts.map(|c| f64::from(c * 5));
    if red > green && red > blue {
        env.db
            .state
            .set_condition("MajorityRedSocketedSupports", true);
    } else if green > red && green > blue {
        env.db
            .state
            .set_condition("MajorityGreenSocketedSupports", true);
    } else if blue > red && blue > green {
        env.db
            .state
            .set_condition("MajorityBlueSocketedSupports", true);
    }
}

/// Returns the item set that the build marks active, or the first set.
pub(super) fn active_item_set(doc: &BuildDocument) -> Option<&ItemSet> {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
}

pub(super) fn active_config(doc: &BuildDocument) -> Option<&ConfigSet> {
    doc.config_sets
        .iter()
        .find(|set| set.id == doc.active_config_set)
        .or_else(|| doc.config_sets.first())
}

/// Finds the class by name, then by class ID.
pub(super) fn resolve_class<'a>(
    doc: &BuildDocument,
    tree_data: &'a PassiveTreeData,
) -> Option<&'a TreeClass> {
    let spec = doc
        .specs
        .get(usize::try_from(doc.active_spec).ok()?.checked_sub(1)?)
        .or_else(|| doc.specs.first());
    let by_name = doc.meta.class_name.as_deref().and_then(|name| {
        tree_data
            .classes
            .iter()
            .find(|class| class.name.eq_ignore_ascii_case(name))
    });
    by_name.or_else(|| tree::spec_class(tree_data, spec?))
}

/// Creates a `Base` mod with the `Base` source.
fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value).with_source("Base")
}

/// Creates a `Base` mod that scales with the character level: `value * level + offset`.
fn per_level(name: &str, value: f64, offset: f64) -> Mod {
    base(name, value).with_tag(ModTag::Multiplier(MultiplierTag {
        var: "Level".to_owned(),
        base: offset,
        ..MultiplierTag::default()
    }))
}

/// Trap and mine limits of a new character.
fn trap_and_mine_limit_mods(constants: &Poe2Constants) -> Vec<Mod> {
    let character = &constants.character;
    vec![
        base("ActiveTrapLimit", character.base_number_of_traps_allowed),
        base(
            "ActiveMineLimit",
            character.base_number_of_remote_mines_allowed,
        ),
    ]
}

/// Constants of totems, dodge, and stun buildup of a new character.
fn combat_constant_mods(constants: &Poe2Constants) -> Vec<Mod> {
    let character = &constants.character;
    vec![
        base("TotemPlacementTime", 0.6),
        base("TotemFireResist", 40.0),
        base("TotemColdResist", 40.0),
        base("TotemLightningResist", 40.0),
        base("TotemChaosResist", 20.0),
        base("SpellDodgeChanceMax", 75.0),
        base("Devotion", 0.0),
        base("Tribute", 0.0),
        base("ProjectileCount", 1.0),
        Mod::number(
            "PhysicalHeavyStunBuildup",
            ModType::More,
            character.physical_hit_damage_stun_multiplier,
        )
        .with_source("Physical Damage"),
        Mod::number(
            "EnemyHeavyStunBuildup",
            ModType::More,
            character.melee_hit_damage_stun_multiplier,
        )
        .with_source("Melee Damage")
        .with_flags(ModFlags::MELEE),
    ]
}

/// Mods that scale with the `Tailwind` multiplier, which is limited to 10.
fn tailwind_mods() -> Vec<Mod> {
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Tailwind".to_owned(),
        limit: Some(10.0),
        ..MultiplierTag::default()
    });
    vec![
        Mod::number("Speed", ModType::Inc, 2.0)
            .with_source("Base")
            .with_flags(ModFlags::ATTACK)
            .with_tag(tag.clone()),
        Mod::number("Speed", ModType::Inc, 2.0)
            .with_source("Base")
            .with_flags(ModFlags::CAST)
            .with_tag(tag.clone()),
        Mod::number("MovementSpeed", ModType::Inc, 1.0)
            .with_source("Base")
            .with_tag(tag.clone()),
        Mod::number("DeflectEffect", ModType::Inc, 1.0)
            .with_source("Base")
            .with_tag(tag.clone()),
        Mod::number("Evasion", ModType::Inc, 10.0)
            .with_source("Base")
            .with_tag(tag),
    ]
}

/// Constants that the player and the minions have (`calcs.initModDB` upstream).
pub(super) fn actor_base_mods(env: &Env, constants: &Poe2Constants) -> Vec<Mod> {
    let character = &constants.character;
    let mut mods = vec![
        base("CritChanceCap", CRIT_CHANCE_CAP),
        base("BaseBlockChanceMax", BASE_MAX_BLOCK),
        base("BaseSpellBlockChanceMax", BASE_MAX_BLOCK),
        base("ShockStacksMax", 1.0),
        base("ChillStacksMax", 1.0),
        base("ChargeDuration", 15.0),
        base("InspirationChargesMax", 5.0),
        base("BloodChargesMax", 5.0),
        base("AilmentThreshold", 50.0).with_tag(ModTag::PercentStat(PercentStatTag {
            stat: "Life".to_owned(),
            percent: Some(1.0),
            ..PercentStatTag::default()
        })),
        base("PowerChargesMax", character.max_power_charges),
        base("FrenzyChargesMax", character.max_frenzy_charges),
        base("EnduranceChargesMax", character.max_endurance_charges),
        base("MaximumRage", env.game_constants.base_maximum_rage),
        base("WarcryCastTime", 0.8),
        Mod::flag("ColdCannotHeavyStun").with_source("Base"),
        Mod::flag("Onslaught")
            .with_source("Base")
            .with_tag(ModTag::condition("Onslaught")),
        Mod::flag("UnholyMight")
            .with_source("Base")
            .with_tag(ModTag::condition("UnholyMight")),
        base("PresenceRadius", character.base_presence_radius),
        base("SurroundedRadius", env.misc.surrounded_radius_base),
        base(
            "SurroundedMinimum",
            env.game_constants
                .base_required_enemies_to_be_considered_surrounded,
        ),
    ];
    for kind in ["Fire", "Cold", "Lightning", "Chaos"] {
        mods.push(base(&format!("{kind}ResistMax"), BASE_MAX_RESIST));
        mods.push(base(&format!("Totem{kind}ResistMax"), BASE_MAX_RESIST));
    }
    mods
}

/// Seeds the database with the constants of a new character (`calcs.initModDB` and
/// `calcs.buildOutput` upstream).
fn seed_base(env: &mut Env, class: Option<&TreeClass>, constants: &Poe2Constants) {
    let level = f64::from(env.level);
    env.db.state.set_multiplier("Level", level);
    let (str_, dex, int) = class.map_or((0, 0, 0), |c| (c.base_str, c.base_dex, c.base_int));
    let penalty = env
        .config
        .number("resistancePenalty")
        .unwrap_or(DEFAULT_RESIST_PENALTY);
    let mut mods = vec![
        base("Str", f64::from(str_)),
        base("Dex", f64::from(dex)),
        base("Int", f64::from(int)),
        per_level("Life", LIFE_PER_LEVEL, LIFE_BASE),
        per_level("Mana", MANA_PER_LEVEL, MANA_BASE),
        base("Spirit", 0.0),
        base("Evasion", BASE_EVASION),
        per_level("Accuracy", ACCURACY_PER_LEVEL, -ACCURACY_PER_LEVEL),
        base("CritMultiplier", BASE_CRIT_BONUS),
        base("ChaosResist", 0.0),
        base("EnemyCurseLimit", 1.0),
        base("EnemyMarkLimit", 1.0),
        base("CharmLimit", 0.0),
        base(
            "WardRegenPercent",
            env.game_constants.base_ward_regeneration_percent_per_minute / 60.0,
        ),
        Mod::number("MovementSpeed", ModType::Inc, 50.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Sprinting")),
        base("ManaRegen", MANA_REGEN_BASE)
            .with_tag(ModTag::PerStat(pob_core::mod_db::PerStatTag {
                stat: "Mana".to_owned(),
                div: Some(1.0),
                ..Default::default()
            }))
            .with_tag(ModTag::not_condition("NoInherentManaRegen")),
    ];
    mods.extend(actor_base_mods(env, constants));
    mods.extend(trap_and_mine_limit_mods(constants));
    mods.extend(tailwind_mods());
    mods.extend(super::offence::ancestral_boost_mods());
    mods.extend(combat_constant_mods(constants));
    for element in ["Fire", "Cold", "Lightning"] {
        mods.push(base(&format!("{element}Resist"), penalty));
    }
    env.db.add_list(&mods);
}
