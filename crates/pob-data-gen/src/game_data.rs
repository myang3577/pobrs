//! Internal versioned game data schema for base items, gems, and granted skills.
//!
//! The JSON bundle is produced by `tools/data-gen/export_game_data.sh` from the local game
//! install and `data-src/`.

mod affixes;
mod boss_skills;
mod cluster_jewels;
mod config_options;
#[cfg(feature = "game-files")]
mod item_tables;
mod items;
mod minions;
mod pantheons;
mod runes;
mod skills;
mod tattoos;
mod timeless;
mod uniques;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_core::mod_scalability::ModScalability;
use serde::{Deserialize, Serialize};

pub use affixes::{
    AffixSource, AffixType, CrucibleCatalog, CrucibleMod, EnchantmentCatalog, EnchantmentSourceDef,
    ItemAffixDef, VestigialModDef,
};
pub use boss_skills::{BossSkillDamage, BossSkillDef, BossSkillVersion};
pub use cluster_jewels::{ClusterJewelDef, ClusterJewelSkillDef};
pub use config_options::{
    ConfigAmount, ConfigCache, ConfigChoice, ConfigEffect, ConfigHeading, ConfigMods, ConfigOption,
    ConfigOptionKind, ConfigOptionValue, ConfigSection, ConfigShowAll, ConfigSkill, ConfigUsage,
    ConfigVisibility, ConfigVisibilityRule, RequiredChoice, ResolvedConfig,
    config_condition_sources, config_mods, config_with_defaults,
};
#[cfg(feature = "game-files")]
pub use item_tables::dispatch_item_tables_cli;
pub use items::{
    ArmorStats, BaseItemDef, FlaskStats, PlannerModOrder, TinctureStats, WeaponStats, WeaponTypeDef,
};
use items::{BaseNames, check_weapon_types, index_bases};
use minions::check_minions;
pub use minions::{CompanionDef, MinionDef, MonsterCategory, MonsterDef};
pub use pantheons::{PantheonDef, PantheonSoulDef};
pub use runes::{RuneDef, RuneSlotMods, parse_mod_runes};
pub use skills::{
    ConstantStat, CostDef, GemColor, GemDef, GemListing, MinionItemSource, QualityStatDef, SideBar,
    SkillDef, SkillLevelDef, SkillOrigin, SkillPartDef, StatLevelDef, StatSetDef, SupportedActor,
    SupportedSkills,
};
pub use tattoos::TattooDef;
#[cfg(feature = "game-files")]
pub use timeless::dispatch_timeless_cli;
#[cfg(feature = "game-files")]
pub use timeless::tables as timeless_tables;
pub use timeless::{
    AbyssComponent, AbyssLut, AbyssModifications, LegionData, LegionLut, LegionNodeDef,
    LegionSource, LegionStat, TIMELESS_ADDITIONS, TimelessIndex, TimelessLuts, TimelessNodeIndex,
    ZORATH, legion_seed_range,
};
pub use uniques::{FlavourTextDef, FoulbornModDef, RareTemplateDef, UniqueItemDef};
#[cfg(feature = "game-files")]
pub use uniques::{check_unique_texts, dispatch_uniques_cli};

use crate::engine_tables::EngineTables;
use crate::stat_descriptions::StatDescriptions;

/// One `PoE` 2 jewel radius entry in upstream `data.jewelRadii["0_1"]` order, in tree units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JewelRadiusDef {
    /// Upstream radius label, such as `Small`, `Medium`, `Large`, `Very Large`, `Variable`, or
    /// `Increased Small`.
    pub label: String,
    /// Inner distance from the socket, with `PassiveTreeJewelDistanceMultiplier` applied.
    pub inner: f64,
    /// Outer distance from the socket, with `PassiveTreeJewelDistanceMultiplier` applied.
    pub outer: f64,
    /// Upstream `col` of the radius preview ring, as `#rrggbb`.
    pub color: String,
    /// Upstream `increased`: an upgraded Time-Lost jewel radius. The radius preview of a socket
    /// shows these radii only for an upgraded jewel.
    pub increased: bool,
}

/// An implicit equipment skill keyed by base type and lowercase modifier text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterSkillDisplayMod {
    /// Granted effect ID of the skill.
    pub skill_id: String,
    /// The implicit grants the skill only when the item is in the off hand.
    pub off_hand_only: bool,
}

/// The bonuses of one `PoE` 2 affinity (`Data/Affinities.lua`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffinityDef {
    /// Modifier tag that counts the equipped items for the affinity, such as `energy_shield`.
    pub tag: String,
    /// Modifier lines in the order that the equipped items grant them. A stat without a
    /// description has an empty line, so that later bonuses keep their item count.
    pub lines: Vec<String>,
}

/// Wire format. Converted to [`GameDataBundle`], which adds lookup indexes.
#[derive(Deserialize)]
struct RawGameDataBundle {
    game: Game,
    upstream_commit: String,
    bases: Vec<BaseItemDef>,
    /// Old pre-1.0 base names mapped to their renamed 1.0 base names (`PoE` 2).
    #[serde(default)]
    renamed_bases: BTreeMap<String, String>,
    /// Default weapon attack skill IDs by main-hand and off-hand weapon class (`PoE` 2).
    #[serde(default)]
    character_melee_skills: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    character_skill_display_mods: BTreeMap<String, BTreeMap<String, CharacterSkillDisplayMod>>,
    /// Only `PoE` 2 has charm Wildwood Empowerments.
    #[serde(default)]
    charm_empowerments: BTreeMap<String, Vec<String>>,
    /// Only `PoE` 2 has affinities.
    #[serde(default)]
    affinities: BTreeMap<String, AffinityDef>,
    /// Only `PoE` 2 has stat lookup names.
    #[serde(default)]
    stat_lookups: BTreeMap<String, BTreeMap<i32, String>>,
    gems: Vec<GemDef>,
    skills: Vec<SkillDef>,
    minions: BTreeMap<String, MinionDef>,
    /// Only `PoE` 2 has runes.
    #[serde(default)]
    runes: Vec<RuneDef>,
    /// Only `PoE` 2 has exported jewel radii.
    #[serde(default)]
    jewel_radii: Vec<JewelRadiusDef>,
    weapon_types: BTreeMap<String, WeaponTypeDef>,
    uniques: Vec<UniqueItemDef>,
    rares: Vec<RareTemplateDef>,
    /// Only `PoE` 1 has Viscera items.
    #[serde(default)]
    viscera: Vec<RareTemplateDef>,
    /// Only `PoE` 1 has the pantheon.
    #[serde(default)]
    pantheons: Vec<PantheonDef>,
    /// Only `PoE` 1 has Foulborn modifiers.
    #[serde(default)]
    foulborn: Vec<FoulbornModDef>,
    item_affixes: Vec<ItemAffixDef>,
    /// Only `PoE` 1 has Crucible modifiers.
    #[serde(default)]
    crucible: Option<CrucibleCatalog>,
    /// Only `PoE` 1 has structured enchantments.
    #[serde(default)]
    enchantments: EnchantmentCatalog,
    /// Only `PoE` 1 has vestigial implicit modifiers.
    #[serde(default)]
    vestigial_mods: Vec<VestigialModDef>,
    /// Only `PoE` 1 has rare-like uniques.
    #[serde(default)]
    unique_valid_bases: Option<BTreeMap<String, Vec<Vec<String>>>>,
    config_options: Vec<ConfigSection>,
    boss_skills: BTreeMap<String, BossSkillDef>,
    flavour_text: Vec<FlavourTextDef>,
    costs: Vec<CostDef>,
    stat_descriptions: StatDescriptions,
    mod_scalability: ModScalability,
    #[serde(default)]
    planner_mod_order: PlannerModOrder,
    /// Only `PoE` 1 has cluster jewels.
    #[serde(default)]
    cluster_jewels: Vec<ClusterJewelDef>,
    /// Only `PoE` 1 has tattoos.
    #[serde(default)]
    tattoos: Vec<TattooDef>,
    legion: LegionData,
    /// Only `PoE` 1 has the timeless jewel lookup tables.
    #[serde(default)]
    timeless_index: TimelessIndex,
}

/// Normalized base item, gem, and skill data for one game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawGameDataBundle")]
pub struct GameDataBundle {
    /// Game the data belongs to.
    pub game: Game,
    /// Upstream commit the bundle was exported from.
    pub upstream_commit: String,
    /// All base items.
    pub bases: Vec<BaseItemDef>,
    /// Old pre-1.0 base names mapped to their renamed 1.0 base names (`PoE` 2). Old names resolve
    /// via [`Self::base_by_name`] and [`Self::bases_by_name`], but stay out of [`Self::bases`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renamed_bases: BTreeMap<String, String>,
    /// Default weapon attack skill IDs by main-hand and off-hand weapon class
    /// (`Data/CharacterMeleeSkills.lua`). Only `PoE` 2 has them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub character_melee_skills: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Equipment skill implicits from `Data/CharacterSkillDisplayMods.lua` (`PoE` 2).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub character_skill_display_mods: BTreeMap<String, BTreeMap<String, CharacterSkillDisplayMod>>,
    /// Wildwood Empowerment lines of each charm, by lowercase unique charm name or charm base name
    /// (`Data/CharmEmpowerments.lua`). Only `PoE` 2 has them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub charm_empowerments: BTreeMap<String, Vec<String>>,
    /// Affinity bonuses by lowercase affinity name (`Data/Affinities.lua`). Only `PoE` 2 has them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub affinities: BTreeMap<String, AffinityDef>,
    /// Names that stat description functions look up by stat value, by function name and then
    /// by value (`Data/StatLookups.lua`). Only `PoE` 2 has them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stat_lookups: BTreeMap<String, BTreeMap<i32, String>>,
    /// All gems.
    pub gems: Vec<GemDef>,
    /// All granted effects.
    pub skills: Vec<SkillDef>,
    /// Minion types by upstream id.
    pub minions: BTreeMap<String, MinionDef>,
    /// Runes and soul cores with their modifier lines. Only `PoE` 2 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runes: Vec<RuneDef>,
    /// Jewel radii in upstream `data.jewelRadii["0_1"]` order, with
    /// `PassiveTreeJewelDistanceMultiplier` applied. Only `PoE` 2 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub jewel_radii: Vec<JewelRadiusDef>,
    /// Weapon types by item type (`data.weaponTypeInfo`). `PoE` 2 also has the `Warstaff` sub type,
    /// which monsters wield.
    pub weapon_types: BTreeMap<String, WeaponTypeDef>,
    /// Unique items as item text.
    pub uniques: Vec<UniqueItemDef>,
    /// Templates of rare items.
    pub rares: Vec<RareTemplateDef>,
    /// Viscera items for the Wickerman slots. Only `PoE` 1 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub viscera: Vec<RareTemplateDef>,
    /// Pantheon gods in client order. Only `PoE` 1 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pantheons: Vec<PantheonDef>,
    /// Foulborn modifiers of the unique items. Only `PoE` 1 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub foulborn: Vec<FoulbornModDef>,
    /// Rollable and craftable item affixes.
    pub item_affixes: Vec<ItemAffixDef>,
    /// Crucible modifiers and unique item eligibility tags from `PoE` 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crucible: Option<CrucibleCatalog>,
    /// Structured enchantments by skill and by source (`Data/Enchantment*.lua`). Only `PoE` 1 has
    /// them.
    #[serde(default)]
    pub enchantments: EnchantmentCatalog,
    /// Vestigial implicit modifiers (`Data/Vestigial.lua`). Only `PoE` 1 has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vestigial_mods: Vec<VestigialModDef>,
    /// Spawn tags of the bases whose modifiers a rare-like unique item can have, by lowercase
    /// title (`validBases` of upstream `data.rareLikeUniques`). Only `PoE` 1 has them.
    pub unique_valid_bases: BTreeMap<String, Vec<Vec<String>>>,
    /// Configuration sections and controls, in upstream order.
    pub config_options: Vec<ConfigSection>,
    /// Boss skills by the value of the `presetBossSkills` option.
    pub boss_skills: BTreeMap<String, BossSkillDef>,
    /// Flavour text of the unique items, in upstream order (`Data/FlavourText.lua`).
    pub flavour_text: Vec<FlavourTextDef>,
    /// Resources of skill costs in upstream order (`Data/Costs.lua`).
    pub costs: Vec<CostDef>,
    /// Stat description scopes of the skills (`Data/StatDescriptions`).
    pub stat_descriptions: StatDescriptions,
    /// Roll and magnitude rules of modifier lines.
    pub mod_scalability: ModScalability,
    /// Order of the explicit modifier lines of advanced copies of `PoE` 2 unique items.
    pub planner_mod_order: PlannerModOrder,
    /// Cluster jewel definitions. Only `PoE` 1 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cluster_jewels: Vec<ClusterJewelDef>,
    /// Tattoos and runegrafts by name. Only `PoE` 1 has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tattoos: Vec<TattooDef>,
    /// Timeless jewel passives.
    pub legion: LegionData,
    /// Passive positions in the timeless jewel lookup tables. Only `PoE` 1 has them.
    pub timeless_index: TimelessIndex,
    /// Lookup tables of the timeless jewels. Set by [`GameDataBundle::from_path`] from the
    /// `timeless` directory next to the bundle file.
    #[serde(skip)]
    pub timeless: TimelessLuts,
    #[serde(skip)]
    base_index: HashMap<String, Vec<usize>>,
    #[serde(skip)]
    base_names: BaseNames,
    #[serde(skip)]
    gem_name_index: HashMap<String, usize>,
    #[serde(skip)]
    gem_id_index: HashMap<String, usize>,
    #[serde(skip)]
    skill_index: HashMap<String, usize>,
    #[serde(skip)]
    affix_index: HashMap<String, usize>,
    #[serde(skip)]
    config_cache: ConfigCache,
    /// Lookup tables of the engine.
    #[serde(skip)]
    pub engine_tables: EngineTables,
}

/// Maps each key to its position. Returns an error naming the first duplicate key.
fn index_unique<'a>(
    kind: &str,
    keys: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, usize>, String> {
    let mut index = HashMap::new();
    for (position, key) in keys.enumerate() {
        if index.insert(key.to_owned(), position).is_some() {
            return Err(format!("duplicate {kind} {key}"));
        }
    }
    Ok(index)
}

/// Maps each gem name to its first position. Names are not unique in `PoE 2`.
fn index_first_names(gems: &[GemDef]) -> HashMap<String, usize> {
    let mut index = HashMap::with_capacity(gems.len());
    for (position, gem) in gems.iter().enumerate() {
        index.entry(gem.name.clone()).or_insert(position);
    }
    index
}

fn check_references(gems: &[GemDef], skills: &HashMap<String, usize>) -> Result<(), String> {
    for gem in gems {
        let effects =
            std::iter::once(&gem.granted_effect_id).chain(gem.secondary_granted_effect_id.as_ref());
        for effect in effects {
            if !skills.contains_key(effect) {
                return Err(format!("gem {} grants unknown skill {effect}", gem.id));
            }
        }
    }
    Ok(())
}

fn check_skills(
    game: Game,
    skills: &[SkillDef],
    minions: &BTreeMap<String, MinionDef>,
) -> Result<(), String> {
    for skill in skills {
        if game == Game::Poe1 && skill.stat_sets.is_empty() {
            return Err(format!("skill {} has no stat sets", skill.id));
        }
        let mut seen = HashSet::new();
        if !skill.levels.iter().all(|level| seen.insert(level.level)) {
            return Err(format!("skill {} has duplicate levels", skill.id));
        }
        for id in &skill.add_minion_list {
            if !minions.contains_key(id) {
                return Err(format!("skill {} adds unknown minion {id}", skill.id));
            }
        }
    }
    Ok(())
}

/// Checks that a `PoE` 2 bundle has valid exported jewel radii.
fn check_jewel_radii(game: Game, radii: &[JewelRadiusDef]) -> Result<(), String> {
    if game != Game::Poe2 {
        return Ok(());
    }
    if radii.is_empty() {
        return Err("PoE 2 data has no jewel_radii".to_owned());
    }
    for (index, radius) in radii.iter().enumerate() {
        if !radius.inner.is_finite()
            || !radius.outer.is_finite()
            || radius.inner < 0.0
            || radius.outer <= 0.0
            || radius.inner > radius.outer
            || !is_hex_color(&radius.color)
        {
            return Err(format!("invalid jewel_radii[{index}]"));
        }
    }
    Ok(())
}

/// Whether `color` is a `#rrggbb` color.
fn is_hex_color(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Checks that a `PoE` 2 bundle has exported default weapon attacks.
fn check_character_melee_skills(
    game: Game,
    skills: &BTreeMap<String, BTreeMap<String, Vec<String>>>,
) -> Result<(), String> {
    if game == Game::Poe2 && skills.is_empty() {
        return Err("PoE 2 data has no character_melee_skills".to_owned());
    }
    Ok(())
}

impl TryFrom<RawGameDataBundle> for GameDataBundle {
    type Error = String;

    fn try_from(raw: RawGameDataBundle) -> Result<Self, Self::Error> {
        let mut base_index = index_bases(raw.game, &raw.bases)?;
        for (old_name, new_name) in &raw.renamed_bases {
            if let Some(positions) = base_index.get(new_name).cloned() {
                base_index.insert(old_name.clone(), positions);
            }
        }
        let gem_id_index = index_unique("gem id", raw.gems.iter().map(|g| g.id.as_str()))?;
        let skill_index = index_unique("skill id", raw.skills.iter().map(|s| s.id.as_str()))?;
        let affix_index = index_unique(
            "affix id",
            raw.item_affixes.iter().map(|affix| affix.id.as_str()),
        )?;
        check_skills(raw.game, &raw.skills, &raw.minions)?;
        check_minions(raw.game, &raw.minions)?;
        boss_skills::check_boss_skills(&raw.boss_skills)?;
        check_jewel_radii(raw.game, &raw.jewel_radii)?;
        check_weapon_types(raw.game, &raw.weapon_types)?;
        check_character_melee_skills(raw.game, &raw.character_melee_skills)?;
        pantheons::check_pantheons(&raw.pantheons)?;
        if raw.game == Game::Poe2 && raw.character_skill_display_mods.is_empty() {
            return Err("PoE 2 data has no character_skill_display_mods".to_owned());
        }
        if raw.legion.nodes.is_empty() {
            return Err("no Legion passives".to_owned());
        }
        if raw.game == Game::Poe1 && raw.crucible.is_none() {
            return Err("PoE 1 data has no crucible".to_owned());
        }
        if raw.game == Game::Poe1 && raw.unique_valid_bases.is_none() {
            return Err("PoE 1 data has no unique_valid_bases".to_owned());
        }
        check_references(&raw.gems, &skill_index)?;
        let gem_name_index = index_first_names(&raw.gems);
        Ok(Self {
            base_names: BaseNames::new(base_index.keys().map(String::as_str)),
            game: raw.game,
            upstream_commit: raw.upstream_commit,
            bases: raw.bases,
            renamed_bases: raw.renamed_bases,
            character_melee_skills: raw.character_melee_skills,
            character_skill_display_mods: raw.character_skill_display_mods,
            charm_empowerments: raw.charm_empowerments,
            affinities: raw.affinities,
            stat_lookups: raw.stat_lookups,
            gems: raw.gems,
            skills: raw.skills,
            minions: raw.minions,
            runes: raw.runes,
            jewel_radii: raw.jewel_radii,
            weapon_types: raw.weapon_types,
            uniques: raw.uniques,
            rares: raw.rares,
            viscera: raw.viscera,
            pantheons: raw.pantheons,
            foulborn: raw.foulborn,
            item_affixes: raw.item_affixes,
            crucible: raw.crucible,
            enchantments: raw.enchantments,
            vestigial_mods: raw.vestigial_mods,
            unique_valid_bases: raw.unique_valid_bases.unwrap_or_default(),
            config_options: raw.config_options,
            boss_skills: raw.boss_skills,
            flavour_text: raw.flavour_text,
            costs: raw.costs,
            stat_descriptions: raw.stat_descriptions,
            mod_scalability: raw.mod_scalability,
            planner_mod_order: raw.planner_mod_order,
            cluster_jewels: raw.cluster_jewels,
            tattoos: raw.tattoos,
            legion: raw.legion.with_abyss_notable_names(),
            timeless_index: raw.timeless_index,
            timeless: TimelessLuts::default(),
            base_index,
            gem_name_index,
            gem_id_index,
            skill_index,
            affix_index,
            config_cache: ConfigCache::default(),
            engine_tables: EngineTables::default(),
        })
    }
}

impl GameDataBundle {
    /// Loads and validates a game data bundle from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, is not valid bundle JSON, has duplicate
    /// bases, gem ids, skill ids, or pantheon god ids, has a `PoE` 1 skill without stat sets or a
    /// skill with duplicate levels, has a gem that grants an unknown skill, has a pantheon god
    /// without souls, or has no Legion passives. Also returns a message if a `PoE` 1 bundle lacks
    /// its tattoos, pantheon gods, or its timeless jewel node index or lookup tables, or if a
    /// `PoE` 2 bundle lacks jewel radii or a minion lacks the stats of a specter or of a companion.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let mut bundle: Self = serde_json::from_slice(&bytes)
            .map_err(|err| format!("invalid game data in {}: {err}", path.display()))?;
        if bundle.game == Game::Poe1 {
            if bundle.timeless_index.nodes.is_empty() {
                return Err(format!("no timeless_index in {}", path.display()));
            }
            if bundle.tattoos.is_empty() {
                return Err(format!("no tattoos in {}", path.display()));
            }
            if bundle.enchantments.sources.is_empty() {
                return Err(format!("no enchantments in {}", path.display()));
            }
            if bundle.vestigial_mods.is_empty() {
                return Err(format!("no vestigial_mods in {}", path.display()));
            }
            if bundle.pantheons.is_empty() {
                return Err(format!("no pantheons in {}", path.display()));
            }
            bundle.timeless = TimelessLuts::new(path.with_file_name("timeless"));
            bundle.timeless.check_tables()?;
        }
        Ok(bundle)
    }

    /// Sets the directory of the timeless jewel lookup tables.
    #[must_use]
    pub fn with_timeless_dir(mut self, dir: PathBuf) -> Self {
        self.timeless = TimelessLuts::new(dir);
        self
    }

    /// Returns the lookup table of a Legion jewel type (1 to 6).
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn legion_lut(&self, jewel_type: u8) -> Result<LegionLut, String> {
        self.timeless.legion_lut(jewel_type, &self.timeless_index)
    }

    /// Returns the substitute or addition ids that a timeless jewel gives to a passive, or an
    /// empty list when the seed or passive is not in the table. Ids below the number of additions
    /// are additions. Higher ids substitute the passive. For Glorious Vanity the list is the
    /// whole entry, with rolls after the ids.
    #[must_use]
    pub fn timeless_lookup(&self, lut: &LegionLut, seed: u32, node_id: u32) -> Vec<u32> {
        let entry = lut.lookup(&self.timeless_index, seed, node_id);
        self.global_entry(lut.jewel_type(), entry)
    }

    /// Returns the [`Self::timeless_lookup`] entries of a passive for every seed, in seed order:
    /// the entry of the lowest seed first. A passive without data has no entries.
    #[must_use]
    pub fn timeless_node_lookups(&self, lut: &LegionLut, node_id: u32) -> Vec<Vec<u32>> {
        lut.node_entries(&self.timeless_index, node_id)
            .into_iter()
            .map(|entry| self.global_entry(lut.jewel_type(), entry))
            .collect()
    }

    /// Converts the local ids of a raw lookup table entry into global ids.
    fn global_entry(&self, jewel_type: u8, entry: Vec<u8>) -> Vec<u32> {
        let mut values: Vec<u32> = entry.into_iter().map(u32::from).collect();
        let converted = match (jewel_type, values.len()) {
            (1, 2 | 3) => 1,
            (1, 6 | 8) => values.len() / 2,
            (1, _) => 0,
            _ => values.len(),
        };
        for value in values.iter_mut().take(converted) {
            *value = self.timeless_index.global_id(jewel_type, *value);
        }
        values
    }

    /// Returns the lookup table of an Abyss jewel type (7 to 11).
    ///
    /// # Errors
    ///
    /// Returns a message that names the table file when it cannot be read.
    pub fn abyss_lut(&self, jewel_type: u8) -> Result<AbyssLut, String> {
        self.timeless.abyss_lut(jewel_type)
    }

    /// Returns the bases with the given name, with the default base first.
    pub fn bases_by_name(&self, name: &str) -> impl Iterator<Item = &BaseItemDef> {
        self.base_index
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|&i| self.bases.get(i))
    }

    /// Returns the default base item with the given name.
    #[must_use]
    pub fn base_by_name(&self, name: &str) -> Option<&BaseItemDef> {
        self.bases_by_name(name).next()
    }

    /// Returns the weapon type of an item type, or `None` when the item type is not a weapon type.
    #[must_use]
    pub fn weapon_type(&self, item_type: &str) -> Option<&WeaponTypeDef> {
        self.weapon_types.get(item_type)
    }

    /// Returns the longest base name that `text` contains.
    #[must_use]
    pub fn longest_base_name_in(&self, text: &str) -> Option<&str> {
        self.base_names.longest_in(text)
    }

    /// Returns the gem with the given display name.
    ///
    /// When several gems share a name, returns the first one in bundle order.
    #[must_use]
    pub fn gem_by_name(&self, name: &str) -> Option<&GemDef> {
        self.gem_name_index
            .get(name)
            .and_then(|&i| self.gems.get(i))
    }

    /// Returns the gem with the given upstream gem id.
    #[must_use]
    pub fn gem_by_id(&self, id: &str) -> Option<&GemDef> {
        self.gem_id_index.get(id).and_then(|&i| self.gems.get(i))
    }

    /// Returns the granted effect with the given id.
    #[must_use]
    pub fn skill_by_id(&self, id: &str) -> Option<&SkillDef> {
        self.skill_index.get(id).and_then(|&i| self.skills.get(i))
    }

    /// Returns the granted effect of a gem.
    #[must_use]
    pub fn skill_for_gem(&self, gem: &GemDef) -> Option<&SkillDef> {
        self.skill_by_id(&gem.granted_effect_id)
    }

    /// Returns the item affix definition with the given id.
    #[must_use]
    pub fn affix_by_id(&self, id: &str) -> Option<&ItemAffixDef> {
        self.affix_index
            .get(id)
            .and_then(|&i| self.item_affixes.get(i))
    }

    /// Returns the `PoE` 1 cluster jewel definition for the given base name.
    #[must_use]
    pub fn cluster_jewel_by_base(&self, base_name: &str) -> Option<&ClusterJewelDef> {
        self.cluster_jewels
            .iter()
            .find(|jewel| jewel.base_name.eq_ignore_ascii_case(base_name))
    }
}
