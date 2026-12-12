//! Character setup (`CalcSetup.lua` upstream): class, level, base constants, and active sets.

mod base_mods;
mod gem_requirements;
pub(super) mod weapon_sets;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigSet, ItemSet, PartyMember, SkillGroup};
use pob_core::calc_mode::EffectNames;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore};
use pob_core::{CalcMode, CalcWarnings};
use pob_data_gen::constants::{
    Poe2Constants, Poe2GameConstants, Poe2MiscConstants, register_high_precision_mods,
};
use pob_data_gen::game_data::{GameDataBundle, GemDef, ResolvedConfig};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

pub(super) use self::base_mods::actor_base_mods;
use self::base_mods::seed_base;
pub use self::gem_requirements::gem_stat_requirement;
use self::gem_requirements::{GemRequirement, collect_gem_req};
use super::buffs::SkillExports;
use super::config::ConfigView;
use super::items::{self, Gear};
use super::offence::Warcries;
use super::skill;
use super::skill::minions::{MinionBuff, PartyMinionBuffs, RaisedMinions};
use super::{MAX_LEVEL, Poe2GameData, config, tree};
use crate::mod_parser::{ParseResult, parse_mod_with_source};

/// The state that the calculation steps share.
#[derive(Debug)]
pub(super) struct Env<'a> {
    /// Player modifiers.
    pub db: ModDB<'a>,
    /// Enemy modifiers (`enemyDB` upstream).
    pub enemy_db: ModDB<'static>,
    /// Stats of imported party members.
    pub party_member: PartyMember,
    /// Character level, clamped to `1..=100`.
    pub level: u32,
    /// Effective enemy level (`1..=85`).
    pub enemy_level: u32,
    /// Effects that the calculation includes.
    pub mode: CalcMode,
    /// Config inputs of the active config set.
    pub config: ConfigView,
    /// Enemy modifiers of config options that depend on the conditions of the player after buffs.
    pub deferred_enemy_mods: Vec<Mod>,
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
    /// Buffs that the party members give to a minion.
    pub party_minion_buffs: PartyMinionBuffs,
    /// The buffs that the skills export for party members, with "Export Support" on.
    pub party_exports: Option<SkillExports>,
    /// Modifiers of the amulet that the minions get instead of the player.
    pub talisman_mods: Vec<Mod>,
    /// Messages about unusable input.
    pub warnings: Vec<String>,
    /// Problems of the build that the sidebar shows.
    pub calc_warnings: CalcWarnings,
    /// Names of the buffs, debuffs, and curses that apply.
    pub effect_names: EffectNames,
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
            party_member: PartyMember::default(),
            level: 0,
            enemy_level: 0,
            mode: CalcMode::default(),
            config: ConfigView::default(),
            deferred_enemy_mods: Vec::new(),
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
            party_minion_buffs: PartyMinionBuffs::default(),
            party_exports: None,
            talisman_mods: Vec::new(),
            warnings: Vec::new(),
            calc_warnings: CalcWarnings::default(),
            effect_names: EffectNames::default(),
            class_id: None,
            loot_rarity_inc: 0.0,
            misc: constants.misc,
            game_constants: constants.game_constants,
            other_set: None,
        }
    }

    /// The distance to the enemy in tenths of a metre. Upstream reads it from the player also when
    /// a minion is the actor (`env.modDB`).
    pub(in crate::calc) fn enemy_distance(&self) -> f64 {
        let player = self.db.state.actors.get("player").copied();
        let player = player.unwrap_or_else(|| self.db.as_dyn());
        player.get_multiplier("enemyDistance", &EvalConfig::default())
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

    pub(super) fn has_flag(&self, name: &str) -> bool {
        self.db.flag(&[name], &EvalConfig::default())
    }

    /// Whether the alternate gem quality stats apply. Only allocated passives enable them
    /// (`CalcSetup.lua:1142`).
    pub(super) fn gemling_quality(&self) -> bool {
        self.tree_flag("GemlingQuality")
    }

    /// Whether allocated passives give the flag `name`.
    pub(super) fn tree_flag(&self, name: &str) -> bool {
        let tree_cfg = EvalConfig {
            source: Some("Tree".to_owned()),
            ..EvalConfig::default()
        };
        self.db.flag(&[name], &tree_cfg)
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

fn resolved_config(doc: &BuildDocument, data: &GameDataBundle) -> Arc<ResolvedConfig> {
    data.resolved_config(doc.active_config(), |set| {
        config::effects::mods(set, &data.config_options)
    })
}

/// Whether the passives of `doc` set the flag `name`.
pub(super) fn passives_have_flag(doc: &BuildDocument, game: Poe2GameData<'_>, name: &str) -> bool {
    let config = resolved_config(doc, game.data);
    passive_env(doc, game, CalcMode::Effective, config.set.as_ref()).has_flag(name)
}

/// The environment of `doc` with the modifiers of its passives and its custom modifiers only.
fn passive_env(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mode: CalcMode,
    config_set: Option<&ConfigSet>,
) -> Env<'static> {
    let Poe2GameData {
        tree: tree_data,
        data,
        constants,
    } = game;
    let level = doc.meta.level.clamp(1, MAX_LEVEL);
    let view = ConfigView::new(config_set);
    let mut env = Env {
        level,
        enemy_level: level.min(85),
        config: view,
        mode,
        party_member: doc.party.member(),
        raised_minions: RaisedMinions::new(&doc.meta),
        ..Env::new(constants)
    };
    register_high_precision_mods(&constants.high_precision_mods, &mut env.db.state);
    mode.set_conditions(&mut env.db.state);
    mode.set_conditions(&mut env.enemy_db.state);
    let class = resolve_class(doc, tree_data);
    env.class_id = class.map(|c| c.id);
    if class.is_none() {
        env.warnings
            .push("class not found in the passive tree".to_owned());
    }
    seed_base(&mut env, class, constants);
    config::condition_effects::add_effects(&mut env.db);
    let second_set = active_item_set(doc).is_some_and(|set| set.use_second_weapon_set);
    let weapon_set = format!("Condition:WeaponSet{}", if second_set { 2 } else { 1 });
    env.db.add_mod(Mod::flag(&weapon_set));
    tree::apply_tree(&mut env, doc, tree_data, data);
    // The items read the flags of these modifiers.
    config::apply_custom_mods(&mut env);
    env
}

/// Builds the environment of the active setup of `doc`.
pub(super) fn build_env(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mode: CalcMode,
) -> Env<'static> {
    let Poe2GameData {
        tree: tree_data,
        data,
        constants,
    } = game;
    let resolved = resolved_config(doc, data);
    let config_set = resolved.set.as_ref();
    let mut env = passive_env(doc, game, mode, config_set);
    let deferred_bonded = items::apply_items(&mut env, doc, data);
    tree::apply_allocates(&mut env, tree_data);
    items::finalize_bonded_items(&mut env, deferred_bonded, data);
    config::apply_config(&mut env, &resolved.mods, constants);
    super::buffs::add_party_enemy_mods(&mut env, &doc.party);
    config::boss_skill::apply(&mut env, &data.boss_skills, constants);
    config::effects::apply_old_quest_rewards(&mut env, config_set, &data.config_options);
    tree::apply_pending_keystones(&mut env, tree_data);
    if env.applied_keystones.contains("Hollow Palm Technique")
        && items::hands_empty(&env, doc, data)
    {
        env.db.state.set_condition("HollowPalm", true);
    }
    config::equipment::apply(&mut env);
    apply_gem_info(&mut env, doc, data);
    items::apply_bonus_effects(&mut env);
    env
}

fn record_group_gems(
    env: &mut Env,
    data: &GameDataBundle,
    group: &SkillGroup,
    counts: &mut [u32; 3],
    motes: &mut [u32; 3],
) {
    // Only the gem that the source grants is not socketed (`fromItem` and `fromTree`,
    // `CalcSetup.lua:2323`, `:2409`). The group can have socketed gems after it.
    let granted_gem = usize::from(group.source.as_deref().is_some_and(|source| {
        source.starts_with("Item:")
            || source.starts_with("Tree:")
            || source == weapon_sets::DEFAULT_ATTACK_SOURCE
    }));
    for (index, gem) in group.gems.iter().enumerate().filter(|(_, g)| g.enabled) {
        let Some(def) = skill::gem_def(data, gem) else {
            continue;
        };
        if group.enabled && def.is_support {
            if let Some(color) = skill::support_color(def) {
                counts[color] += 1;
            }
        } else if !def.is_support && index >= granted_gem {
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
    let state = &mut env.db.state;
    for (color, count) in [("Red", red), ("Green", green), ("Blue", blue)] {
        let most = [red, green, blue].into_iter().max() == Some(count);
        let only = [red, green, blue]
            .iter()
            .filter(|other| **other == count)
            .count()
            == 1;
        if most && only {
            state.set_condition(&format!("Majority{color}SocketedSupports"), true);
        }
    }
    // Of equal numbers, the first color counts.
    let most_numerous = if red >= green && red >= blue {
        "Red"
    } else if green >= blue {
        "Green"
    } else {
        "Blue"
    };
    state.set_condition(
        &format!("MostNumerous{most_numerous}SocketedSupports"),
        true,
    );
}

/// Returns the item set that the build marks active, or the first set.
pub(super) fn active_item_set(doc: &BuildDocument) -> Option<&ItemSet> {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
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
