//! `PoE` 2 base item extraction rules, ported from upstream `PathOfBuilding-PoE2`
//! `src/Export/Scripts/bases.lua`.

use std::collections::{HashMap, HashSet};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::poe2_stats::{build_armor, build_flask_or_charm, build_weapon};
use super::rules::{Directive, RuleSection};
use super::shared::{
    BaseEmitter, CommonTables, DisplaySkill, DisplaySkills, PreparedBase, RuleState,
    base_def_shell, lookups_with_classes,
};
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{FormatterLookups, describe_stats};
use crate::extract::descriptions::mod_stats::{
    load_item_class_names, read_mod_implicit_tags, read_mod_stats,
};
use crate::extract::tables::{
    col_bool, col_int, col_key, col_key_list, col_str, count_by_key, index_by_key, index_by_str,
    read_optional_table, read_table,
};
use crate::game_data::BaseItemDef;

struct Poe2Tables {
    common: CommonTables,
    mod_by_id: HashMap<String, usize>,
    mod_types: DatTable,
    item_spirit: DatTable,
    spirit_by_base: HashMap<usize, usize>,
    char_skill_display: DatTable,
    display_by_mod: HashMap<usize, usize>,
    inherent_skills: DatTable,
    inherent_by_base: HashMap<usize, usize>,
    skill_gems: DatTable,
    skill_gem_by_base: HashMap<usize, usize>,
    gem_effects: DatTable,
    granted_effects: DatTable,
    active_skills: DatTable,
    exp_counts_by_type: HashMap<usize, usize>,
    utility_buffs: DatTable,
    attr_reqs: DatTable,
    attr_by_base: HashMap<usize, usize>,
    lookups: FormatterLookups,
}

impl Poe2Tables {
    fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let t = |name: &str| read_table(files, schema, Game::Poe2, name);
        let common = CommonTables::load(files, schema, Game::Poe2)?;
        let mod_by_id = index_by_str(&common.mods, "Id")?;
        let mod_types = t("ModType")?;
        let item_spirit = t("ItemSpirit")?;
        let spirit_by_base = index_by_key(&item_spirit, "BaseItemType")?;
        let char_skill_display = t("CharacterSkillDisplayMods")?;
        let display_by_mod = index_by_key(&char_skill_display, "Mod")?;
        let inherent_skills = t("ItemInherentSkills")?;
        let inherent_by_base = index_by_key(&inherent_skills, "BaseItemType")?;
        let skill_gems = t("SkillGems")?;
        let skill_gem_by_base = index_by_key(&skill_gems, "BaseItemType")?;
        let gem_effects = t("GemEffects")?;
        let granted_effects = t("GrantedEffects")?;
        let active_skills = t("ActiveSkills")?;
        let exp_table = read_optional_table(files, schema, Game::Poe2, "ItemExperiencePerLevel")?;
        let exp_counts_by_type = match &exp_table {
            Some(table) => count_by_key(table, "ItemExperienceType")?,
            None => HashMap::new(),
        };
        let utility_buffs = t("UtilityFlaskBuffs")?;
        let attr_reqs = t("AttributeRequirements")?;
        let attr_by_base = index_by_key(&attr_reqs, "BaseType")?;
        let lookups = lookups_with_classes(load_item_class_names(files, schema, Game::Poe2)?);
        Ok(Self {
            common,
            mod_by_id,
            mod_types,
            item_spirit,
            spirit_by_base,
            char_skill_display,
            display_by_mod,
            inherent_skills,
            inherent_by_base,
            skill_gems,
            skill_gem_by_base,
            gem_effects,
            granted_effects,
            active_skills,
            exp_counts_by_type,
            utility_buffs,
            attr_reqs,
            attr_by_base,
            lookups,
        })
    }
}

struct Poe2Implicits {
    text: Option<String>,
    mod_types: Vec<Vec<String>>,
    /// The `Grants Skill: <name>` lines and the skills they show.
    display_skills: Vec<(String, DisplaySkill)>,
    no_reservation: bool,
}

pub(super) struct Poe2Emitter<'a> {
    tables: Poe2Tables,
    stat_desc: &'a StatDescriptorTable,
    explicit_ids: HashSet<String>,
    emitted_ids: HashSet<String>,
    pub(super) display_skills: DisplaySkills,
}

impl<'a> Poe2Emitter<'a> {
    pub(super) fn load(
        files: &GameFiles,
        schema: &SpecSchema,
        stat_desc: &'a StatDescriptorTable,
    ) -> Result<Self, String> {
        Ok(Self {
            tables: Poe2Tables::load(files, schema)?,
            stat_desc,
            explicit_ids: HashSet::new(),
            emitted_ids: HashSet::new(),
            display_skills: DisplaySkills::new(),
        })
    }

    /// Records the display skills of a base, as upstream `bases.lua` writes them to
    /// `Data/CharacterSkillDisplayMods.lua`.
    fn record_display_skills(
        &mut self,
        item_type: &str,
        found: Vec<(String, DisplaySkill)>,
    ) -> Result<(), String> {
        if found.is_empty() {
            return Ok(());
        }
        let skills = self.display_skills.entry(item_type.to_owned()).or_default();
        for (line, skill) in found {
            // Weapon types can show the same skill name with different gems, but not one type.
            if skills
                .get(&line)
                .is_some_and(|previous| previous.game_id != skill.game_id)
            {
                return Err(format!("ambiguous display skill for {item_type}: {line}"));
            }
            skills.insert(line, skill);
        }
        Ok(())
    }
}

impl BaseEmitter for Poe2Emitter<'_> {
    fn common(&self) -> &CommonTables {
        &self.tables.common
    }

    fn one_hand_sword_type(&self) -> &'static str {
        "One Hand Sword"
    }

    fn on_section_start(&mut self, section: &RuleSection) {
        for directive in &section.directives {
            if let Directive::Base { id, .. } = directive {
                self.explicit_ids.insert(id.clone());
            }
        }
    }

    fn should_skip_match(&self, id: &str) -> bool {
        self.explicit_ids.contains(id)
    }

    fn build_base(
        &mut self,
        state: &RuleState,
        prepared: PreparedBase,
    ) -> Result<Option<(String, BaseItemDef)>, String> {
        if prepared.name.contains("DNT") || !self.emitted_ids.insert(prepared.base_id.clone()) {
            return Ok(None);
        }
        let tables = &self.tables;
        let Some(row) = tables.common.base_items.row(prepared.row_idx) else {
            return Ok(None);
        };
        let tags = collect_tags(
            tables,
            row,
            &prepared.it_data.tags,
            &prepared.implicit_mod_keys,
        )?;
        let implicits = build_implicits(
            tables,
            self.stat_desc,
            state,
            prepared.row_idx,
            &prepared.implicit_mod_keys,
        )?;
        let weapon = build_weapon(
            &tables.common,
            prepared.row_idx,
            &prepared.implicit_mod_keys,
        )?;
        let armor = build_armor(&tables.common, prepared.row_idx)?;
        let (flask, charm) = build_flask_or_charm(
            &tables.common,
            &tables.utility_buffs,
            &tables.lookups,
            self.stat_desc,
            state,
            prepared.row_idx,
            &prepared.base_id,
        )?;
        let attr_row = tables
            .attr_by_base
            .get(&prepared.row_idx)
            .and_then(|&idx| tables.attr_reqs.row(idx));
        let req_level = tables.common.compute_req_level(
            row,
            &prepared.implicit_mod_keys,
            weapon.is_some()
                || armor.is_some()
                || tables.inherent_by_base.contains_key(&prepared.row_idx)
                || attr_row.is_some(),
            state.item_type == "Flask" || state.item_type == "Charm",
        )?;
        let (req_str, req_dex, req_int) = read_attr_reqs(attr_row)?;
        let spirit = tables
            .spirit_by_base
            .get(&prepared.row_idx)
            .and_then(|&idx| tables.item_spirit.row(idx))
            .map(|spirit_row| col_int(spirit_row, "Value").map(f64::from))
            .transpose()?;
        let hidden =
            (state.force_hide && !prepared.base_id.contains("Talisman") && !state.force_show)
                || prepared.base_id.contains("Unique")
                || prepared.name.contains("Runemastered");

        let mut base = base_def_shell(
            state,
            &prepared.base_id,
            prepared.name,
            tags,
            (req_level, req_str, req_dex, req_int),
            hidden,
        );
        if is_bejewelled(tables, &prepared.implicit_mod_keys)? {
            base.socket_limit = Some(1);
            base.jewel_socket_limit = Some(1);
        }
        base.implicit = implicits.text;
        base.implicit_mod_types = implicits.mod_types;
        base.spirit = spirit;
        base.charm_limit = (state.item_type == "Belt").then_some(0);
        base.quality =
            (prepared.it_data.max_quality != 0.0).then_some(prepared.it_data.max_quality);
        base.granted_skills_have_no_reservation = implicits.no_reservation;
        self.record_display_skills(&state.item_type, implicits.display_skills)?;
        base.weapon = weapon;
        base.armor = armor;
        base.flask = flask;
        base.charm = charm;
        Ok(Some((prepared.base_id, base)))
    }
}

/// Whether an implicit marks a Bejewelled base, which has one augment socket and one jewel socket.
fn is_bejewelled(tables: &Poe2Tables, implicit_mod_keys: &[usize]) -> Result<bool, String> {
    for &mod_key in implicit_mod_keys {
        let Some(mod_row) = tables.common.mods.row(mod_key) else {
            continue;
        };
        if let Some(row) = col_key(mod_row, "Type")?.and_then(|key| tables.mod_types.row(key))
            && col_str(row, "Id")? == "DummyBejewelledDescription"
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collect_tags(
    tables: &Poe2Tables,
    row: DatRow<'_>,
    it_tags: &[String],
    implicit_mod_keys: &[usize],
) -> Result<Vec<String>, String> {
    let mut tags = tables.common.base_and_it_tags(row, it_tags)?;
    for &mod_key in implicit_mod_keys {
        if let Some(mod_row) = tables.common.mods.row(mod_key) {
            for tag_key in col_key_list(mod_row, "Tags")? {
                if let Some(tag_row) = tables.common.tags.row(tag_key) {
                    tags.insert(col_str(tag_row, "Id")?);
                }
            }
        }
    }
    if tags.contains("belt") || tags.contains("ring") {
        tags.insert("genesis_tree_minion".to_owned());
        tags.insert("genesis_tree_caster".to_owned());
    }
    Ok(tags.into_iter().collect())
}

fn build_implicits(
    tables: &Poe2Tables,
    stat_desc: &StatDescriptorTable,
    state: &RuleState,
    row_idx: usize,
    base_implicit_mods: &[usize],
) -> Result<Poe2Implicits, String> {
    let mod_keys = resolve_implicit_mod_keys(tables, state, base_implicit_mods)?;
    let described = describe_sorted_implicits(tables, stat_desc, &mod_keys)?;
    let mut implicit_lines = Vec::new();
    let mut implicit_mod_types = Vec::new();
    let mut display_skills = Vec::new();
    for (_, mod_key, lines, mod_tags, is_unscalable) in described {
        for line in lines {
            while implicit_mod_types.len() < implicit_lines.len() {
                implicit_mod_types.push(Vec::new());
            }
            let text = if is_unscalable {
                format!("{{unscalable}}{line}")
            } else {
                line
            };
            implicit_lines.push(text);
            implicit_mod_types.push(mod_tags.clone());
        }
        if let Some((skill_line, skill)) = display_skill(tables, mod_key)? {
            implicit_lines.push(skill_line.clone());
            display_skills.push((skill_line, skill));
        }
    }
    let no_reservation = append_inherent_skills(tables, row_idx, &mut implicit_lines)?;
    Ok(Poe2Implicits {
        text: (!implicit_lines.is_empty()).then(|| implicit_lines.join("\n")),
        mod_types: implicit_mod_types,
        display_skills,
        no_reservation,
    })
}

fn resolve_implicit_mod_keys(
    tables: &Poe2Tables,
    state: &RuleState,
    base_implicit_mods: &[usize],
) -> Result<Vec<usize>, String> {
    let mut mod_keys = base_implicit_mods.to_vec();
    let has_charm_slots = mod_keys.iter().try_fold(false, |found, &mod_key| {
        if found {
            return Ok(true);
        }
        let Some(mod_row) = tables.common.mods.row(mod_key) else {
            return Ok(false);
        };
        let is_charm = col_key(mod_row, "Type")?
            .and_then(|k| tables.mod_types.row(k))
            .map(|row| col_str(row, "Id"))
            .transpose()?
            .is_some_and(|id| id == "CharmSlots");
        Ok::<bool, String>(is_charm)
    })?;
    if state.item_type == "Belt"
        && !has_charm_slots
        && let Some(&charm_mod_key) = tables.mod_by_id.get("BeltImplicitCharmSlots3")
    {
        mod_keys.push(charm_mod_key);
    }
    Ok(mod_keys)
}

type DescribedMod = (f64, usize, Vec<String>, Vec<String>, bool);

fn describe_sorted_implicits(
    tables: &Poe2Tables,
    stat_desc: &StatDescriptorTable,
    mod_keys: &[usize],
) -> Result<Vec<DescribedMod>, String> {
    let empty_skip = HashSet::new();
    let mut described = Vec::with_capacity(mod_keys.len());
    for &mod_key in mod_keys {
        let Some(mod_row) = tables.common.mods.row(mod_key) else {
            continue;
        };
        let mod_stats = read_mod_stats(mod_row, &tables.common.stats, &empty_skip)?;
        let desc = describe_stats(stat_desc, &mod_stats, &tables.lookups);
        let mod_tags = read_mod_implicit_tags(mod_row, &tables.common.tags)?;
        let is_unscalable = col_bool(mod_row, "IsUnscalable")?;
        let first_order = desc.orders.first().copied().unwrap_or(0.0);
        described.push((first_order, mod_key, desc.lines, mod_tags, is_unscalable));
    }
    described.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(described)
}

fn display_skill(
    tables: &Poe2Tables,
    mod_key: usize,
) -> Result<Option<(String, DisplaySkill)>, String> {
    let Some(display_row) = tables
        .display_by_mod
        .get(&mod_key)
        .and_then(|&idx| tables.char_skill_display.row(idx))
    else {
        return Ok(None);
    };
    let Some(gem_row) = col_key(display_row, "SkillGem")?.and_then(|k| tables.skill_gems.row(k))
    else {
        return Ok(None);
    };
    let Some(gem_base) =
        col_key(gem_row, "BaseItemType")?.and_then(|k| tables.common.base_items.row(k))
    else {
        return Ok(None);
    };
    Ok(Some((
        format!("Grants Skill: {}", col_str(gem_base, "Name")?),
        DisplaySkill {
            game_id: col_str(gem_base, "Id")?,
            off_hand_only: col_bool(display_row, "OffHandOnly")?,
        },
    )))
}

fn append_inherent_skills(
    tables: &Poe2Tables,
    row_idx: usize,
    implicit_lines: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(inherent_row) = tables
        .inherent_by_base
        .get(&row_idx)
        .and_then(|&idx| tables.inherent_skills.row(idx))
    else {
        return Ok(false);
    };
    let no_reservation = col_bool(inherent_row, "NoReservation")?;
    let skill_keys = col_key_list(inherent_row, "Skill")?;
    let has_variants = skill_keys.len() > 1;
    for (index, skill_key) in skill_keys.into_iter().enumerate() {
        if let Some(line) = format_inherent_skill(tables, skill_key, has_variants, index + 1)? {
            implicit_lines.push(line);
        }
    }
    Ok(no_reservation)
}

fn format_inherent_skill(
    tables: &Poe2Tables,
    skill_key: usize,
    has_variants: bool,
    variant_index: usize,
) -> Result<Option<String>, String> {
    let Some(skill_gem) = tables
        .skill_gems
        .row(skill_key)
        .and_then(|row| col_key(row, "BaseItemType").transpose())
        .transpose()?
        .and_then(|base_key| tables.skill_gem_by_base.get(&base_key))
        .and_then(|&idx| tables.skill_gems.row(idx))
    else {
        return Ok(None);
    };
    let Some(first_effect) = col_key_list(skill_gem, "GemEffects")?.first().copied() else {
        return Ok(None);
    };
    let Some(active_row) = tables
        .gem_effects
        .row(first_effect)
        .and_then(|r| col_key(r, "GrantedEffect").ok().flatten())
        .and_then(|k| tables.granted_effects.row(k))
        .and_then(|r| col_key(r, "ActiveSkill").ok().flatten())
        .and_then(|k| tables.active_skills.row(k))
    else {
        return Ok(None);
    };
    let skill_name = col_str(active_row, "DisplayName")?;
    let max_level = if col_bool(skill_gem, "IsSupport")? {
        1
    } else {
        col_key(skill_gem, "GemLevelProgression")?
            .and_then(|k| tables.exp_counts_by_type.get(&k).copied())
            .filter(|&count| count > 0)
            .unwrap_or(1)
    };
    let mut line = if max_level == 1 {
        format!("Grants Skill: {skill_name}")
    } else {
        format!("Grants Skill: Level (1-{max_level}) {skill_name}")
    };
    if has_variants {
        line = format!("{{variant:{variant_index}}}{line}");
    }
    Ok(Some(line))
}

fn read_attr_reqs(attr_row: Option<DatRow<'_>>) -> Result<(u32, u32, u32), String> {
    let Some(attr) = attr_row else {
        return Ok((0, 0, 0));
    };
    Ok((
        u32::try_from(col_int(attr, "ReqStr")?.max(0)).unwrap_or(0),
        u32::try_from(col_int(attr, "ReqDex")?.max(0)).unwrap_or(0),
        u32::try_from(col_int(attr, "ReqInt")?.max(0)).unwrap_or(0),
    ))
}
