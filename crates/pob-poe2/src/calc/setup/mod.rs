//! Character setup (`CalcSetup.lua` upstream): class, level, base constants, and active sets.

mod base_mods;
mod gem_requirements;
mod group_gems;
pub(super) mod weapon_sets;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigSet, ItemSet, PartyMember, SkillGroup};
use pob_core::calc_mode::ActorEffects;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore};
use pob_core::{CalcMode, CalcWarnings, Game};
use pob_data_gen::constants::{
    CharacterClass, Poe2CharacterConstants, Poe2Constants, Poe2GameConstants, Poe2MiscConstants,
    Poe2MonsterConstants, Poe2ShapeshiftForms, register_high_precision_mods,
};
use pob_data_gen::game_data::{GameDataBundle, ResolvedConfig};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use self::base_mods::seed_base;
pub(super) use self::base_mods::{SPELL_DODGE_CHANCE_MAX, actor_base_mods};
use self::gem_requirements::GemRequirement;
pub use self::gem_requirements::gem_stat_requirement;
use self::group_gems::apply_group_gems;
use super::buffs::SkillExports;
use super::config::ConfigView;
use super::items::{self, Gear};
use super::offense::Warcries;
use super::skill::minions::{
    AllyLife, MinionBuff, MinionCastBuffs, PartyMinionBuffs, RaisedMinions,
};
use super::{CalcError, MAX_LEVEL, config, tree};
use crate::mod_parser::{ModParser, ParseResult};

/// Data for the active `PoE` 2 passive tree and calculation.
#[derive(Debug, Clone, Copy)]
pub struct Poe2GameData<'a> {
    /// Passive tree selected for the build's active spec.
    pub tree: &'a PassiveTreeData,
    /// Item, gem, and skill definitions.
    pub data: &'a GameDataBundle,
    /// Character, monster, and skill stat constants.
    pub constants: &'a Poe2Constants,
    /// Modifier text parser built from the loaded game data and trees.
    pub parser: &'a ModParser,
    /// The original build when an item comparison changes socket allocation or jewels.
    /// Conquests still use its passive spec and jewel limits.
    pub conquest_source: Option<&'a BuildDocument>,
}

impl<'a> Poe2GameData<'a> {
    /// Bundles the passive tree, game data, constants, and modifier parser for a calculation.
    #[must_use]
    pub const fn new(
        tree: &'a PassiveTreeData,
        data: &'a GameDataBundle,
        constants: &'a Poe2Constants,
        parser: &'a ModParser,
    ) -> Self {
        Self {
            tree,
            data,
            constants,
            parser,
            conquest_source: None,
        }
    }
}

/// Passive node ID of Hollow Palm Technique.
pub(in crate::calc) const HOLLOW_PALM_TECHNIQUE_ID: u32 = 64_601;
/// Passive node ID of Necromantic Talisman.
pub(in crate::calc) const NECROMANTIC_TALISMAN_ID: u32 = 39_935;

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
    /// Defenses and weapon data of the equipped items.
    pub gear: Gear,
    /// Names of notables or keystones that items allocate (`Allocates <name>`).
    pub allocates: Vec<String>,
    /// Passive node IDs already allocated by the tree or granted by `Allocates`.
    pub allocated_nodes: BTreeSet<u32>,
    /// The `ExtraSkill` modifiers of the lines of the allocated passive nodes, with the node ID.
    pub tree_granted_skills: Vec<(u32, Mod)>,
    /// The stat lines of the keystones and notables that a timeless jewel replaces, by passive ID.
    pub conquered_passives: BTreeMap<u32, Vec<String>>,
    /// Sources of the unallocated nodes in the radius of a jewel that let enemies explode.
    pub radius_explode_sources: Vec<String>,
    /// Passive node IDs of keystones whose tree node stats have already been merged.
    pub applied_keystones: BTreeSet<u32>,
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
    /// Share of hits that the companions with Loyalty take before the player. Upstream reads it
    /// from the first minion skill that has it (`CalcPerform.lua:1503-1505`).
    pub loyalty_redirect: Option<f64>,
    /// The damageable companions that take a part of the hits before the player
    /// (`companionLifeList`).
    pub companion_lives: Vec<AllyLife>,
    /// Whether the actor is a minion.
    pub is_minion: bool,
    /// Minion types of the specters and of the tamed beasts of the build.
    pub raised_minions: RaisedMinions,
    /// Buffs that the skills of the player give to a minion.
    pub minion_buffs: Vec<MinionBuff>,
    /// Buffs and auras cast by minion skills that apply to the main minion.
    pub minion_cast_buffs: MinionCastBuffs,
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
    pub effects: ActorEffects,
    /// Passive tree class id, which selects the unarmed weapon data.
    pub class_id: u32,
    /// Increased item rarity before the buffs of flasks and charms. Upstream reads it before it
    /// merges them (`CalcPerform.lua:1450`).
    pub loot_rarity_inc: f64,
    /// The Chill and Shock of the player on the enemy.
    pub current_ailments: config::CurrentAilments,
    /// Fraction of time the enemy has Decay, when this build interacts with it.
    pub decay_uptime: Option<f64>,
    /// `data.misc` constants.
    pub(super) misc: Poe2MiscConstants,
    /// `data.gameConstants` constants.
    pub(super) game_constants: Poe2GameConstants,
    /// `data.characterConstants` constants.
    pub(super) character_constants: Poe2CharacterConstants,
    /// `data.monsterConstants` constants.
    pub(super) monster_constants: Poe2MonsterConstants,
    /// Inherent shapeshift form stats from `ShapeShiftForms.datc64`.
    pub(super) shapeshift_forms: Poe2ShapeshiftForms,
    /// Upstream `data.inevitableCritDamageBonusPerReroll`.
    pub(super) inevitable_crit_damage_bonus_per_reroll: f64,
    /// Weapon set evaluated by this environment (`env.weaponSet` upstream, `1`, `2`, or `3`).
    pub(super) weapon_set: u32,
    /// Environments of the other weapon sets, indexed by `set - 1`, when a skill group uses them.
    pub(super) other_sets: [Option<Box<Env<'static>>>; 3],
    /// Modifier text parser built from the loaded game data and trees.
    pub(super) parser: ModParser,
}

impl Env<'_> {
    /// Creates an environment without modifiers.
    pub(super) fn new(constants: &Poe2Constants, parser: &ModParser) -> Self {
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
            tree_granted_skills: Vec::new(),
            conquered_passives: BTreeMap::new(),
            radius_explode_sources: Vec::new(),
            applied_keystones: BTreeSet::new(),
            skill_exposure_effect: BTreeMap::new(),
            gem_reqs: Vec::new(),
            support_gem_reqs: [0.0; 3],
            warcries: Warcries::default(),
            minion_limits: BTreeMap::new(),
            loyalty_redirect: None,
            companion_lives: Vec::new(),
            is_minion: false,
            raised_minions: RaisedMinions::default(),
            minion_buffs: Vec::new(),
            minion_cast_buffs: MinionCastBuffs::default(),
            party_minion_buffs: PartyMinionBuffs::default(),
            party_exports: None,
            talisman_mods: Vec::new(),
            warnings: Vec::new(),
            calc_warnings: CalcWarnings::default(),
            effects: ActorEffects::default(),
            class_id: 0,
            loot_rarity_inc: 0.0,
            current_ailments: config::CurrentAilments::default(),
            decay_uptime: None,
            misc: constants.misc,
            game_constants: constants.game_constants,
            character_constants: constants.character,
            monster_constants: constants.monster,
            shapeshift_forms: constants.shapeshift_forms,
            inevitable_crit_damage_bonus_per_reroll: constants
                .inevitable_crit_damage_bonus_per_reroll,
            weapon_set: 1,
            other_sets: [None, None, None],
            parser: parser.clone(),
        }
    }

    /// The distance to the enemy in tenths of a meter. Upstream reads it from the player also when
    /// a minion is the actor (`env.modDB`).
    pub(in crate::calc) fn enemy_distance(&self) -> f64 {
        let player = self.db.state.actors.get("player").copied();
        let player = player.unwrap_or_else(|| self.db.as_dyn());
        player.get_multiplier("enemyDistance", &EvalConfig::default())
    }

    /// The environment of the weapon set that `group` uses.
    pub(super) fn of_group(&self, doc: &BuildDocument, group: &SkillGroup) -> &Env<'_> {
        let set = weapon_sets::group_set(doc, group);
        self.other_sets[set.index()].as_deref().unwrap_or(self)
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

    /// Number of weapon sets available with the active item set `set`.
    pub(super) fn weapon_set_count(&self, set: &ItemSet) -> u32 {
        self.character_constants
            .weapon_set_count(set.weapon_set == 3, self.has_flag("AdditionalWeaponSet"))
    }

    /// Whether the alternate gem quality stats apply. Only allocated passives enable them
    /// (`CalcSetup.lua:1142`).
    pub(super) fn gemling_quality(&self) -> bool {
        self.tree_flag(GEMLING_QUALITY)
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
        let result = self.parser.parse_mod_with_source(line, source);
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

/// The flag of the passives that grant alternate gem quality stats.
pub const GEMLING_QUALITY: &str = "GemlingQuality";

/// Whether allocated passives grant alternate gem quality stats ([`GEMLING_QUALITY`]).
#[must_use]
pub fn has_gemling_quality(doc: &BuildDocument, game: Poe2GameData<'_>) -> bool {
    let weapon_set = active_item_set(doc).map_or(1, |set| set.weapon_set);
    let config = resolved_config(doc, game.data);
    passive_env(
        doc,
        game,
        CalcMode::Effective,
        config.set.as_ref(),
        weapon_set,
        None,
    )
    .gemling_quality()
}

/// Whether the passives of `doc` set the flag `name` in the active item set's weapon set.
pub(super) fn passives_have_flag(doc: &BuildDocument, game: Poe2GameData<'_>, name: &str) -> bool {
    let weapon_set = active_item_set(doc).map_or(1, |set| set.weapon_set);
    passives_have_flag_for_set(doc, game, weapon_set, name)
}

/// Whether the passives of `doc` set the flag `name` when evaluating `weapon_set`.
pub(super) fn passives_have_flag_for_set(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    weapon_set: u32,
    name: &str,
) -> bool {
    let config = resolved_config(doc, game.data);
    passive_env(
        doc,
        game,
        CalcMode::Effective,
        config.set.as_ref(),
        weapon_set,
        None,
    )
    .has_flag(name)
}

/// The environment of `doc` with the modifiers of its passives and its custom modifiers only.
/// Seeds base character stats when `character` is given.
fn passive_env(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mode: CalcMode,
    config_set: Option<&ConfigSet>,
    weapon_set: u32,
    character: Option<(&TreeClass, &CharacterClass)>,
) -> Env<'static> {
    let Poe2GameData {
        constants, parser, ..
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
        weapon_set,
        ..Env::new(constants, parser)
    };
    register_high_precision_mods(&constants.high_precision_mods, &mut env.db.state);
    mode.set_conditions(&mut env.db.state);
    mode.set_conditions(&mut env.enemy_db.state);
    env.db.state.set_multiplier("Level", f64::from(level));
    if let Some((class, character_class)) = character {
        env.class_id = class.id;
        seed_base(&mut env, class, character_class, constants);
    }
    config::condition_effects::add_effects(&mut env.db, &constants.game_constants);
    let weapon_set_cond = format!("Condition:WeaponSet{weapon_set}");
    env.db.add_mod(Mod::flag(&weapon_set_cond));
    tree::apply_tree(&mut env, doc, game);
    // The items read the flags of these modifiers.
    config::apply_custom_mods(&mut env);
    env
}

/// Builds the environment of `doc` for its active item set's weapon set.
#[cfg(test)]
pub(super) fn build_env(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mode: CalcMode,
) -> Result<Env<'static>, CalcError> {
    let character = resolve_character(doc, game.tree, game.constants)?;
    let weapon_set = active_item_set(doc).map_or(1, |set| set.weapon_set);
    Ok(build_env_for_set(
        doc, game, character, mode, weapon_set, None,
    ))
}

/// Builds the environment of `doc` evaluating `weapon_set`, keeping `ItemSet::weapon_set`
/// unchanged (`env.weaponSet` vs `build.itemsTab.activeItemSet.weaponSet` upstream).
pub(super) fn build_env_for_set(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    character: (&TreeClass, &CharacterClass),
    mode: CalcMode,
    weapon_set: u32,
    exclude_granted_node: Option<u32>,
) -> Env<'static> {
    let Poe2GameData {
        tree: tree_data,
        data,
        constants,
        ..
    } = game;
    let resolved = resolved_config(doc, data);
    let config_set = resolved.set.as_ref();
    let mut env = passive_env(doc, game, mode, config_set, weapon_set, Some(character));
    let deferred_bonded = items::apply_items(&mut env, doc, data);
    tree::apply_allocates(&mut env, tree_data, exclude_granted_node);
    items::finalize_bonded_items(&mut env, deferred_bonded, data);
    config::apply_config(&mut env, &resolved.mods, constants);
    super::buffs::add_party_enemy_mods(&mut env, &doc.party);
    config::boss_skill::apply(&mut env, &data.boss_skills, constants);
    tree::apply_pending_keystones(&mut env, tree_data);
    if env.applied_keystones.contains(&HOLLOW_PALM_TECHNIQUE_ID)
        && items::hands_empty(&env, doc, data)
    {
        env.db.state.set_condition("HollowPalm", true);
    }
    config::equipment::apply(&mut env);
    items::apply_bonus_effects(&mut env);
    apply_group_gems(&mut env, doc, data);
    env
}

/// Returns the item set that the build marks active, or the first set.
pub(super) fn active_item_set(doc: &BuildDocument) -> Option<&ItemSet> {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
}

/// Resolves the build's class in the passive tree and its `Characters` row.
pub(super) fn resolve_character<'a>(
    doc: &BuildDocument,
    tree_data: &'a PassiveTreeData,
    constants: &'a Poe2Constants,
) -> Result<(&'a TreeClass, &'a CharacterClass), CalcError> {
    if doc.game != Game::Poe2 {
        return Err(CalcError::WrongGame);
    }
    let class = resolve_class(doc, tree_data).ok_or(CalcError::UnknownClass)?;
    let character = constants
        .characters
        .get(class.id)
        .ok_or(CalcError::UnknownClass)?;
    Ok((class, character))
}

/// Finds the class by name, then by class ID.
fn resolve_class<'a>(doc: &BuildDocument, tree_data: &'a PassiveTreeData) -> Option<&'a TreeClass> {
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
