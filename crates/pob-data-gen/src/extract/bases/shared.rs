//! Shared base-item extraction entry points, common table bundle, and helpers shared by `PoE` 1
//! and `PoE` 2.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};
use serde::Serialize;

use super::catalysts::catalysts;
use super::item_type_file::ItemTypeCache;
use super::item_types::{ClassesByType, item_types};
use super::rules::{Directive, RuleSection, matches_lua_pattern, rules_for_game};
use super::{poe1, poe2};
use crate::assets::game_files::GameInstall;
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::FormatterLookups;
use crate::extract::tables::{
    col_int, col_key, col_key_list, col_str, index_by_key, index_by_str, open_game_install,
    read_table,
};
use crate::game_data::{BaseItemDef, CatalystDef, ItemTypeDef};

/// Configuration of a base item extraction from a local game install.
#[derive(Debug, Clone)]
pub struct BasesConfig {
    /// Target game (`poe1` or `poe2`).
    pub game: Game,
    /// Local game install, pinned client build, and `.datc64` schema source.
    pub install: GameInstall,
}

/// Modifier IDs of a `PoE` 1 base item's implicit and enchant modifiers (`implicitIds` and
/// `enchantIds` of upstream `Data/Bases/*.lua`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseModIds {
    /// Mod IDs of `ImplicitMods` that produced at least one description line.
    pub implicit_ids: Vec<String>,
    /// Mod IDs of `EnchantMods` that produced at least one description line.
    pub enchant_ids: Vec<String>,
}

/// Extracted base items for one game.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedBases {
    /// Target game.
    pub game: Game,
    /// Client build number that the install matched.
    pub client_build: u32,
    /// Extracted base items in bundle order (`base_id` for `PoE` 2, `name` for `PoE` 1).
    pub bases: Vec<BaseItemDef>,
    /// The skills that the implicits of `PoE` 2 bases grant, by item type and implicit line
    /// (upstream `Data/CharacterSkillDisplayMods.lua`). Empty for `PoE` 1.
    pub display_skills: DisplaySkills,
    /// `PoE` 1 `implicitIds` and `enchantIds` by base display name. Empty for `PoE` 2.
    pub base_mod_ids: BTreeMap<String, BaseModIds>,
    /// The item class facts of each item type of the bases.
    pub item_types: BTreeMap<String, ItemTypeDef>,
    /// The catalysts of jewellery.
    pub catalysts: Vec<CatalystDef>,
}

/// A skill that an implicit modifier line of a base item grants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySkill {
    /// Base item ID of the skill gem.
    pub game_id: String,
    /// Whether only an item in the off hand grants it.
    pub off_hand_only: bool,
}

/// The display skills of each item type, by implicit line (`Grants Skill: <name>`).
pub type DisplaySkills = BTreeMap<String, BTreeMap<String, DisplaySkill>>;

/// Summary of a base item export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BasesSummary {
    /// Target game.
    pub game: Game,
    /// Client build number.
    pub client_build: u32,
    /// Number of extracted base items.
    pub base_count: usize,
}

/// Tables shared by both `PoE` 1 and `PoE` 2 base item extractors.
pub(super) struct CommonTables {
    pub(super) base_items: DatTable,
    pub(super) item_classes: DatTable,
    pub(super) base_by_id: HashMap<String, usize>,
    pub(super) tags: DatTable,
    pub(super) mods: DatTable,
    pub(super) stats: DatTable,
    pub(super) weapon_types: DatTable,
    pub(super) weapon_by_base: HashMap<usize, usize>,
    pub(super) armour_types: DatTable,
    pub(super) armour_by_base: HashMap<usize, usize>,
    pub(super) shield_types: DatTable,
    pub(super) shield_by_base: HashMap<usize, usize>,
    pub(super) flasks: DatTable,
    pub(super) flask_by_base: HashMap<usize, usize>,
    pub(super) buff_defs: DatTable,
    pub(super) charges: DatTable,
    pub(super) charges_by_base_id: HashMap<String, usize>,
}

impl CommonTables {
    pub(super) fn load(files: &GameFiles, schema: &SpecSchema, game: Game) -> Result<Self, String> {
        let t = |name: &str| read_table(files, schema, game, name);
        let base_items = t("BaseItemTypes")?;
        let base_by_id = index_by_str(&base_items, "Id")?;
        let item_classes = t("ItemClasses")?;
        let tags = t("Tags")?;
        let mods = t("Mods")?;
        let stats = t("Stats")?;
        let weapon_types = t("WeaponTypes")?;
        let weapon_by_base = index_by_key(&weapon_types, "BaseItemType")?;
        let armour_types = t("ArmourTypes")?;
        let armour_by_base = index_by_key(&armour_types, "BaseItemType")?;
        let shield_types = t("ShieldTypes")?;
        let shield_by_base = index_by_key(&shield_types, "BaseItemType")?;
        let flasks = t("Flasks")?;
        let flask_by_base = index_by_key(&flasks, "BaseItemType")?;
        let buff_defs = t("BuffDefinitions")?;
        let charges = t("ComponentCharges")?;
        let charges_by_base_id = index_by_str(&charges, "BaseItemType")?;
        Ok(Self {
            base_items,
            item_classes,
            base_by_id,
            tags,
            mods,
            stats,
            weapon_types,
            weapon_by_base,
            armour_types,
            armour_by_base,
            shield_types,
            shield_by_base,
            flasks,
            flask_by_base,
            buff_defs,
            charges,
            charges_by_base_id,
        })
    }

    pub(super) fn weapon_row(&self, base_row_idx: usize) -> Option<DatRow<'_>> {
        self.weapon_by_base
            .get(&base_row_idx)
            .and_then(|&idx| self.weapon_types.row(idx))
    }

    pub(super) fn armor_row(&self, base_row_idx: usize) -> Option<DatRow<'_>> {
        self.armour_by_base
            .get(&base_row_idx)
            .and_then(|&idx| self.armour_types.row(idx))
    }

    pub(super) fn shield_block(&self, base_row_idx: usize) -> Result<f64, String> {
        match self
            .shield_by_base
            .get(&base_row_idx)
            .and_then(|&idx| self.shield_types.row(idx))
        {
            Some(row) => col_int(row, "Block").map(f64::from),
            None => Ok(0.0),
        }
    }

    pub(super) fn base_and_it_tags(
        &self,
        row: DatRow<'_>,
        it_tags: &[String],
    ) -> Result<BTreeSet<String>, String> {
        let mut tags: BTreeSet<String> = it_tags.iter().cloned().collect();
        for tag_key in col_key_list(row, "Tags")? {
            if let Some(tag_row) = self.tags.row(tag_key) {
                tags.insert(col_str(tag_row, "Id")?);
            }
        }
        Ok(tags)
    }

    pub(super) fn flask_vitals(
        &self,
        flask_row: DatRow<'_>,
        base_id: &str,
    ) -> Result<(f64, f64, f64, f64, f64), String> {
        let charges_row = self
            .charges_by_base_id
            .get(base_id)
            .and_then(|&idx| self.charges.row(idx))
            .ok_or_else(|| format!("missing ComponentCharges row for {base_id}"))?;
        Ok((
            f64::from(col_int(flask_row, "LifePerUse")?.max(0)),
            f64::from(col_int(flask_row, "ManaPerUse")?.max(0)),
            f64::from(col_int(flask_row, "RecoveryTime")?) / 10.0,
            f64::from(col_int(charges_row, "PerUse")?),
            f64::from(col_int(charges_row, "Max")?),
        ))
    }

    pub(super) fn compute_req_level(
        &self,
        row: DatRow<'_>,
        implicit_mod_keys: &[usize],
        equip_gate: bool,
        consumable_gate: bool,
    ) -> Result<u32, String> {
        let drop_level = u32::try_from(col_int(row, "DropLevel")?.max(0)).unwrap_or(0);
        let mut req_level = 1_u32;
        if equip_gate && drop_level > 4 {
            req_level = drop_level;
        }
        if consumable_gate && drop_level > 2 {
            req_level = drop_level;
        }
        for &mod_key in implicit_mod_keys {
            if let Some(mod_row) = self.mods.row(mod_key) {
                let mod_level = col_int(mod_row, "Level")?.max(0);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "mod_level is non-negative"
                )]
                let scaled = (f64::from(mod_level) * 0.8).floor() as u32;
                req_level = req_level.max(scaled);
            }
        }
        Ok(if req_level > 1 { req_level } else { 0 })
    }
}

/// Mutable state maintained while executing a rule section.
#[derive(Debug, Default)]
pub(super) struct RuleState {
    pub(super) item_type: String,
    pub(super) sub_type: Option<String>,
    pub(super) influence_base_tag: Option<String>,
    pub(super) socket_limit: Option<u32>,
    pub(super) force_show: bool,
    pub(super) force_hide: bool,
}

impl RuleState {
    pub(super) fn apply(&mut self, directive: &Directive) {
        match directive {
            Directive::Type(value) => self.item_type.clone_from(value),
            Directive::SubType(value) => self.sub_type.clone_from(value),
            Directive::InfluenceBaseTag(value) => self.influence_base_tag = Some(value.clone()),
            Directive::SocketLimit(value) => self.socket_limit = Some(*value),
            Directive::ForceShow(value) => self.force_show = *value,
            Directive::ForceHide(value) => self.force_hide = *value,
            Directive::Base { .. } | Directive::BaseMatch { .. } => {}
        }
    }
}

/// Normalizes a base display name as upstream `bases.lua` does.
pub(super) fn normalize_display_name(
    raw: &str,
    item_type: &str,
    one_hand_sword_type: &str,
) -> String {
    let cleaned = raw.replace('\u{00F6}', "o");
    let trimmed = cleaned.trim();
    if trimmed == "Energy Blade" {
        if item_type == one_hand_sword_type {
            "Energy Blade One Handed".to_owned()
        } else {
            "Energy Blade Two Handed".to_owned()
        }
    } else {
        trimmed.to_owned()
    }
}

/// Prepared metadata for a single `BaseItemTypes` row.
pub(super) struct PreparedBase {
    pub(super) row_idx: usize,
    pub(super) base_id: String,
    pub(super) name: String,
    pub(super) it_data: super::item_type_file::ItemTypeData,
    pub(super) implicit_mod_keys: Vec<usize>,
}

/// Initializes a [`BaseItemDef`] with the common rule-state and requirement fields.
pub(super) fn base_def_shell(
    state: &RuleState,
    base_id: &str,
    name: String,
    tags: Vec<String>,
    reqs: (u32, u32, u32, u32),
    hidden: bool,
) -> BaseItemDef {
    BaseItemDef {
        name,
        base_id: Some(base_id.to_owned()),
        item_type: state.item_type.clone(),
        sub_type: state.sub_type.clone(),
        socket_limit: state.socket_limit,
        jewel_socket_limit: None,
        tags,
        influence_tags: BTreeMap::new(),
        implicit: None,
        implicit_mod_types: Vec::new(),
        spirit: None,
        charm_limit: None,
        quality: None,
        req_level: reqs.0,
        req_str: reqs.1,
        req_dex: reqs.2,
        req_int: reqs.3,
        hidden,
        granted_skills_have_no_reservation: false,
        weapon: None,
        armor: None,
        flask: None,
        charm: None,
        tincture: None,
        flavour_text: Vec::new(),
    }
}

/// Game-specific base builder driven by [`execute_sections`].
pub(super) trait BaseEmitter {
    fn common(&self) -> &CommonTables;
    fn one_hand_sword_type(&self) -> &'static str;
    fn on_section_start(&mut self, _section: &RuleSection) {}
    fn should_skip_match(&self, _id: &str) -> bool {
        false
    }
    fn build_base(
        &mut self,
        state: &RuleState,
        prepared: PreparedBase,
    ) -> Result<Option<(String, BaseItemDef)>, String>;
}

/// The bases that the rule sections build, with the item classes of each item type.
struct Emitted {
    bases: BTreeMap<String, BaseItemDef>,
    classes: ClassesByType,
}

/// Executes every rule section, building each `#base` and matched `#baseMatch` row. Returns the
/// bases and the facts of their item types.
pub(super) fn execute_sections(
    emitter: &mut impl BaseEmitter,
    type_files: &mut ItemTypeCache<'_>,
    sections: &[RuleSection],
) -> Result<(Vec<BaseItemDef>, BTreeMap<String, ItemTypeDef>), String> {
    let mut out = Emitted {
        bases: BTreeMap::new(),
        classes: ClassesByType::new(),
    };
    for section in sections {
        emitter.on_section_start(section);
        run_section_directives(emitter, type_files, section, &mut out)?;
    }
    let types = item_types(&out.classes, &emitter.common().item_classes)?;
    Ok((out.bases.into_values().collect(), types))
}

fn run_section_directives(
    emitter: &mut impl BaseEmitter,
    type_files: &mut ItemTypeCache<'_>,
    section: &RuleSection,
    out: &mut Emitted,
) -> Result<(), String> {
    let mut state = RuleState::default();
    for directive in &section.directives {
        match directive {
            Directive::Base { id, display_name } => {
                if let Some(&row_idx) = emitter.common().base_by_id.get(id) {
                    emit_one(
                        emitter,
                        type_files,
                        &state,
                        row_idx,
                        id,
                        display_name.as_deref(),
                        out,
                    )?;
                }
            }
            Directive::BaseMatch { column, pattern } => {
                let matches = matching_base_rows(&emitter.common().base_items, column, pattern)?;
                for (row_idx, id) in matches {
                    if !emitter.should_skip_match(&id) {
                        emit_one(emitter, type_files, &state, row_idx, &id, None, out)?;
                    }
                }
            }
            other => state.apply(other),
        }
    }
    Ok(())
}

fn emit_one(
    emitter: &mut impl BaseEmitter,
    type_files: &mut ItemTypeCache<'_>,
    state: &RuleState,
    row_idx: usize,
    base_id: &str,
    display_override: Option<&str>,
    out: &mut Emitted,
) -> Result<(), String> {
    let Some(row) = emitter.common().base_items.row(row_idx) else {
        return Ok(());
    };
    let raw_name = match display_override {
        Some(name) => name.to_owned(),
        None => col_str(row, "Name")?,
    };
    let name = normalize_display_name(&raw_name, &state.item_type, emitter.one_hand_sword_type());
    let it_data = type_files
        .get(&col_str(row, "BaseType")?)?
        .unwrap_or_default();
    let implicit_mod_keys = col_key_list(row, "ImplicitMods")?;
    let item_class = col_key(row, "ItemClass")?;
    let prepared = PreparedBase {
        row_idx,
        base_id: base_id.to_owned(),
        name,
        it_data,
        implicit_mod_keys,
    };
    if let Some((key, base)) = emitter.build_base(state, prepared)? {
        if let Some(class) = item_class {
            out.classes
                .entry(base.item_type.clone())
                .or_default()
                .insert(class);
        }
        out.bases.insert(key, base);
    }
    Ok(())
}

fn matching_base_rows(
    bases_table: &DatTable,
    column: &str,
    pattern: &str,
) -> Result<Vec<(usize, String)>, String> {
    let mut matches = Vec::new();
    for row in bases_table.rows() {
        let cell = col_str(row, column)?;
        if matches_lua_pattern(&cell, pattern)? {
            let id = if column == "Id" {
                cell
            } else {
                col_str(row, "Id")?
            };
            matches.push((row.index(), id));
        }
    }
    Ok(matches)
}

/// Opens the game install, validates `client_build`, and extracts all base items.
///
/// # Errors
///
/// Returns an error if the client build differs from the pin, the install has not finished its
/// update (`UpdateNotFinished`), or reading/parsing game files fails.
pub fn extract_bases(config: &BasesConfig) -> Result<ExtractedBases, String> {
    let (files, schema) = open_game_install(config.game, &config.install)?;
    extract_bases_from_files(&files, &schema, config.game, config.install.client_build)
}

/// Extracts all base items from an already-opened [`GameFiles`] and [`SpecSchema`].
///
/// # Errors
///
/// Returns an error if any required table, `.csd` file, or rule directive fails to read or parse.
pub fn extract_bases_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    client_build: u32,
) -> Result<ExtractedBases, String> {
    let sections = rules_for_game(game)?;
    let stat_desc = StatDescriptorTable::load(files, game)?;
    let mut type_files = ItemTypeCache::new(files);
    let (bases, item_types, display_skills, base_mod_ids, catalysts) = match game {
        Game::Poe1 => {
            let mut emitter = poe1::Poe1Emitter::load(files, schema, &stat_desc)?;
            let (bases, types) = execute_sections(&mut emitter, &mut type_files, &sections)?;
            let catalysts = catalysts(game, files, schema, emitter.common())?;
            let mod_ids = emitter.base_mod_ids;
            (bases, types, DisplaySkills::new(), mod_ids, catalysts)
        }
        Game::Poe2 => {
            let mut emitter = poe2::Poe2Emitter::load(files, schema, &stat_desc)?;
            let (bases, types) = execute_sections(&mut emitter, &mut type_files, &sections)?;
            let catalysts = catalysts(game, files, schema, emitter.common())?;
            (
                bases,
                types,
                emitter.display_skills,
                BTreeMap::new(),
                catalysts,
            )
        }
    };
    Ok(ExtractedBases {
        game,
        client_build,
        bases,
        display_skills,
        base_mod_ids,
        item_types,
        catalysts,
    })
}

pub(super) fn lookups_with_classes(item_classes: Vec<String>) -> FormatterLookups {
    FormatterLookups {
        item_classes,
        ..FormatterLookups::default()
    }
}
