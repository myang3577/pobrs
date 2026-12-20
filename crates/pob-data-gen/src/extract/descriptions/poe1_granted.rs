//! `PoE` 1 granted-effect implicit description (`describeGrantedEffects`) and 3.30 stat formatter
//! lookups from upstream `PathOfBuilding` `src/Export/statdesc.lua`.

use std::collections::{HashMap, HashSet};

use pob_core::Game::Poe1;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{
    col_bool, col_int, col_key, col_key_list, col_str, read_optional_table,
};

use super::csd::StatDescriptorTable;
use super::csd_format::{DescribedStats, FormatterLookups, StatRange, describe_stats};
use super::mod_stats::{load_item_class_names, read_mod_stats};

/// Optional tables for `PoE` 1 granted-effect lines and formatter names.
pub(in crate::extract) struct Poe1ExtraLookups {
    pub(in crate::extract) buff_templates: Option<DatTable>,
    pub(in crate::extract) granted_effects_per_level: Option<DatTable>,
    pub(in crate::extract) granted_effects: Option<DatTable>,
    pub(in crate::extract) active_skills: Option<DatTable>,
    pub(in crate::extract) client_strings_by_id: HashMap<String, String>,
    pub(in crate::extract) granted_effect_names: HashMap<String, String>,
    pub(in crate::extract) formatters: FormatterLookups,
}

impl Poe1ExtraLookups {
    pub(in crate::extract) fn load(
        files: &GameFiles,
        schema: &SpecSchema,
        base_items: &DatTable,
    ) -> Result<Self, String> {
        let opt = |name: &str| read_optional_table(files, schema, Poe1, name);
        let buff_templates = opt("BuffTemplates")?;
        let granted_effects_per_level = opt("GrantedEffectsPerLevel")?;
        let granted_effects = opt("GrantedEffects")?;
        let active_skills = opt("ActiveSkills")?;
        let client_strings = opt("ClientStrings")?;
        let client_strings_by_id = load_client_strings(client_strings.as_ref())?;
        let granted_effect_names =
            load_granted_effect_names(files, schema, base_items, granted_effects.as_ref())?;
        let formatters = load_poe1_formatters(files, schema, client_strings.as_ref())?;
        Ok(Self {
            buff_templates,
            granted_effects_per_level,
            granted_effects,
            active_skills,
            client_strings_by_id,
            granted_effect_names,
            formatters,
        })
    }

    pub(in crate::extract) fn buff_template_stats(
        &self,
        mod_row: DatRow<'_>,
        stats_table: &DatTable,
    ) -> Result<HashSet<String>, String> {
        let mut skip = HashSet::new();
        let Some(templates) = self.buff_templates.as_ref() else {
            return Ok(skip);
        };
        for col in ["BuffTemplate1", "BuffTemplate2"] {
            if let Ok(Some(template_key)) = col_key(mod_row, col)
                && let Some(template_row) = templates.row(template_key)
            {
                for stat_key in col_key_list(template_row, "Stats")? {
                    if let Some(stat_row) = stats_table.row(stat_key) {
                        skip.insert(col_str(stat_row, "Id")?);
                    }
                }
            }
        }
        Ok(skip)
    }

    /// Loads `Poe1ExtraLookups` together with one `PoE` 1 `.csd` description file.
    pub(in crate::extract) fn load_with_csd(
        files: &GameFiles,
        schema: &SpecSchema,
        base_items: &DatTable,
        csd_path: &str,
    ) -> Result<(Self, StatDescriptorTable), String> {
        let lookups = Self::load(files, schema, base_items)?;
        let descriptors = StatDescriptorTable::load_files(files, Poe1, &[csd_path])?;
        Ok((lookups, descriptors))
    }

    pub(in crate::extract) fn describe_mod(
        &self,
        stat_desc: &StatDescriptorTable,
        stats_table: &DatTable,
        mod_row: DatRow<'_>,
    ) -> Result<DescribedStats, String> {
        let skip = self.buff_template_stats(mod_row, stats_table)?;
        let values = read_mod_stats(mod_row, stats_table, &skip)?;
        let mut desc = describe_stats(stat_desc, &values, &self.formatters);
        self.insert_granted_effects(stat_desc, stats_table, mod_row, &values, &mut desc)?;
        Ok(desc)
    }

    pub(in crate::extract) fn insert_granted_effects(
        &self,
        stat_desc: &StatDescriptorTable,
        stats_table: &DatTable,
        mod_row: DatRow<'_>,
        mod_stats: &HashMap<String, StatRange>,
        described: &mut DescribedStats,
    ) -> Result<(), String> {
        for (line, order) in
            self.describe_granted_effects(stat_desc, stats_table, mod_row, mod_stats)?
        {
            let pos = described
                .orders
                .iter()
                .position(|&existing| existing > order)
                .unwrap_or(described.orders.len());
            described.lines.insert(pos, line);
            described.orders.insert(pos, order);
        }
        Ok(())
    }

    fn describe_granted_effects(
        &self,
        stat_desc: &StatDescriptorTable,
        stats_table: &DatTable,
        mod_row: DatRow<'_>,
        mod_stats: &HashMap<String, StatRange>,
    ) -> Result<Vec<(String, f64)>, String> {
        let (Some(per_level_table), Some(effects_table)) = (
            self.granted_effects_per_level.as_ref(),
            self.granted_effects.as_ref(),
        ) else {
            return Ok(Vec::new());
        };
        let level = match find_display_level(stat_desc, stats_table, mod_row, mod_stats)? {
            DisplayLevel::Skip => return Ok(Vec::new()),
            DisplayLevel::FromEffect => None,
            DisplayLevel::Override(range) => Some(range),
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for level_key in col_key_list(mod_row, "GrantedEffect").unwrap_or_default() {
            if let Some(entry) = self.format_granted_entry(
                stat_desc,
                per_level_table,
                effects_table,
                level_key,
                level,
                &mut seen,
            )? {
                out.push(entry);
            }
        }
        Ok(out)
    }

    fn format_granted_entry(
        &self,
        stat_desc: &StatDescriptorTable,
        per_level_table: &DatTable,
        effects_table: &DatTable,
        level_key: usize,
        level: Option<StatRange>,
        seen: &mut HashSet<String>,
    ) -> Result<Option<(String, f64)>, String> {
        let Some(level_row) = per_level_table.row(level_key) else {
            return Ok(None);
        };
        let Some(effect_row) =
            col_key(level_row, "GrantedEffect")?.and_then(|k| effects_table.row(k))
        else {
            return Ok(None);
        };
        let is_support = col_bool(effect_row, "IsSupport")?;
        let Some((name, base_template, order_stat)) =
            self.resolve_effect_name(effect_row, is_support)?
        else {
            return Ok(None);
        };
        if !seen.insert(name.clone()) {
            return Ok(None);
        }
        let level_text = format_level_text(effect_row, level_row, is_support, level)?;
        let template_id = if level_text.is_some() {
            format!("{base_template}WithLevel")
        } else {
            base_template.to_owned()
        };
        let Some(template) = self.client_strings_by_id.get(&template_id) else {
            return Ok(None);
        };
        let Some(order) = stat_desc.stat_order(order_stat) else {
            return Ok(None);
        };
        let text = template
            .replace("{0}", &name)
            .replace("{1}", level_text.as_deref().unwrap_or(""));
        Ok(Some((text, f64::from(order))))
    }

    fn resolve_effect_name(
        &self,
        effect_row: DatRow<'_>,
        is_support: bool,
    ) -> Result<Option<(String, &'static str, &'static str)>, String> {
        let (name, template, order_stat) = if is_support {
            let effect_id = col_str(effect_row, "Id")?;
            (
                self.granted_effect_names.get(&effect_id).cloned(),
                "ModGrantsSupportEffect",
                "local_random_support_gem_level",
            )
        } else {
            let active_name = col_key(effect_row, "ActiveSkill")?
                .and_then(|k| self.active_skills.as_ref()?.row(k))
                .map(|r| col_str(r, "DisplayName"))
                .transpose()?;
            // The client removed the Frostbite descriptor. Ghostly Artillery now has its order.
            (
                active_name,
                "ModGrantsEffect",
                "local_display_grants_level_X_ghost_cannons",
            )
        };
        Ok(name
            .filter(|n| !n.is_empty())
            .map(|n| (n, template, order_stat)))
    }
}

enum DisplayLevel {
    Skip,
    FromEffect,
    Override(StatRange),
}

/// Determines whether granted effects should be described for `mod_row`.
fn find_display_level(
    stat_desc: &StatDescriptorTable,
    stats_table: &DatTable,
    mod_row: DatRow<'_>,
    mod_stats: &HashMap<String, StatRange>,
) -> Result<DisplayLevel, String> {
    let mut has_display_stat = false;
    let mut level = None;
    for i in 1..=6 {
        match inspect_display_stat(stat_desc, stats_table, mod_row, mod_stats, i)? {
            StatCheck::Abort => return Ok(DisplayLevel::Skip),
            StatCheck::Display(found) => {
                has_display_stat = true;
                if found.is_some() {
                    level = found;
                }
            }
            StatCheck::Other => {}
        }
    }
    let has_stat1 = col_key(mod_row, "Stat1")?.is_some();
    let show_granted = col_bool(mod_row, "ShowGrantedEffects").unwrap_or(false);
    if !has_display_stat && (has_stat1 || !show_granted) {
        return Ok(DisplayLevel::Skip);
    }
    Ok(level.map_or(DisplayLevel::FromEffect, DisplayLevel::Override))
}

enum StatCheck {
    Other,
    Display(Option<StatRange>),
    Abort,
}

fn inspect_display_stat(
    stat_desc: &StatDescriptorTable,
    stats_table: &DatTable,
    mod_row: DatRow<'_>,
    mod_stats: &HashMap<String, StatRange>,
    slot: usize,
) -> Result<StatCheck, String> {
    let Some(stat_row) = col_key(mod_row, &format!("Stat{slot}"))?.and_then(|k| stats_table.row(k))
    else {
        return Ok(StatCheck::Other);
    };
    let stat_id = col_str(stat_row, "Id")?;
    if !stat_id.starts_with("local_display_") {
        return Ok(StatCheck::Other);
    }
    if let Some(&range) = mod_stats.get(&stat_id)
        && (range.min != 0.0 || range.max != 0.0)
    {
        if stat_desc.stat_order(&stat_id).is_some() {
            return Ok(StatCheck::Abort);
        }
        return Ok(StatCheck::Display(Some(range)));
    }
    Ok(StatCheck::Display(None))
}

fn format_level_text(
    effect_row: DatRow<'_>,
    level_row: DatRow<'_>,
    is_support: bool,
    level: Option<StatRange>,
) -> Result<Option<String>, String> {
    if let Some(range) = level {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "granted skill level is an integer stat"
        )]
        let (lo, hi) = (range.min as i64, range.max as i64);
        return Ok(Some(if lo == hi {
            lo.to_string()
        } else {
            format!("({lo}-{hi})")
        }));
    }
    let cannot_support = col_bool(effect_row, "CannotBeSupported").unwrap_or(false);
    if is_support || !cannot_support {
        Ok(Some(col_int(level_row, "Level")?.to_string()))
    } else {
        Ok(None)
    }
}

fn load_client_strings(table: Option<&DatTable>) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    if let Some(table) = table {
        for row in table.rows() {
            map.entry(col_str(row, "Id")?)
                .or_insert(col_str(row, "Text")?);
        }
    }
    Ok(map)
}

fn load_granted_effect_names(
    files: &GameFiles,
    schema: &SpecSchema,
    base_items: &DatTable,
    granted_effects: Option<&DatTable>,
) -> Result<HashMap<String, String>, String> {
    let mut names = HashMap::new();
    let (Some(effects), Some(skill_gems), Some(gem_effects)) = (
        granted_effects,
        read_optional_table(files, schema, Poe1, "SkillGems")?,
        read_optional_table(files, schema, Poe1, "GemEffects")?,
    ) else {
        return Ok(names);
    };
    for gem in skill_gems.rows() {
        let Some(base_row) = col_key(gem, "BaseItemType")?.and_then(|k| base_items.row(k)) else {
            continue;
        };
        let gem_name = col_str(base_row, "Name")?;
        for variant_key in col_key_list(gem, "GemVariants")? {
            if let Some(variant) = gem_effects.row(variant_key) {
                record_variant_names(&mut names, variant, effects, &gem_name)?;
            }
        }
    }
    Ok(names)
}

fn record_variant_names(
    names: &mut HashMap<String, String>,
    variant: DatRow<'_>,
    effects: &DatTable,
    gem_name: &str,
) -> Result<(), String> {
    if let Some(ge) = col_key(variant, "GrantedEffect")?.and_then(|k| effects.row(k)) {
        names
            .entry(col_str(ge, "Id")?)
            .or_insert_with(|| gem_name.to_owned());
    }
    if let Some(ge2) = col_key(variant, "GrantedEffect2")?.and_then(|k| effects.row(k)) {
        let sec = col_str(variant, "SecondarySupportName")?;
        let label = if sec.is_empty() {
            gem_name.to_owned()
        } else {
            sec
        };
        names.entry(col_str(ge2, "Id")?).or_insert(label);
    }
    Ok(())
}

fn load_poe1_formatters(
    files: &GameFiles,
    schema: &SpecSchema,
    client_strings: Option<&DatTable>,
) -> Result<FormatterLookups, String> {
    let item_classes = load_item_class_names(files, schema, Poe1)?;
    let mut poe1_formatters = HashMap::new();
    if let Some(cs) = client_strings {
        poe1_formatters.insert("pelagic_pearl_slot".to_owned(), collect_pearl_slots(cs)?);
        if let Some(radii) = read_optional_table(files, schema, Poe1, "PassiveJewelRadii")? {
            poe1_formatters.insert(
                "passive_jewel_radius".to_owned(),
                collect_radii_names(&radii, cs)?,
            );
        }
    }
    for (formatter, table_name, col) in [
        ("fishing_lure_type", "FishingLureTypes", "Name"),
        ("fishing_hook_type", "FishingHookTypes", "Name"),
        (
            "shaper_apparition_ability",
            "ShaperApparitionAbility",
            "Name",
        ),
        ("minion_doubling_type", "MinionDoublingStatTypes", "Name"),
        ("atlas_exile_citadel_index", "AtlasExiles", "CitadelName"),
        ("elder_guardian_index", "ElderGuardians", "Name"),
    ] {
        if let Some(table) = read_optional_table(files, schema, Poe1, table_name)? {
            poe1_formatters.insert(formatter.to_owned(), collect_column_strings(&table, col)?);
        }
    }
    Ok(FormatterLookups {
        item_classes,
        poe1_formatters,
    })
}

fn collect_pearl_slots(cs: &DatTable) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for row in cs.rows() {
        if col_str(row, "Id")?.starts_with("PelagicPearlSlotType") {
            out.push(col_str(row, "Text")?);
        }
    }
    Ok(out)
}

fn collect_radii_names(radii: &DatTable, cs: &DatTable) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(radii.row_count());
    for row in radii.rows() {
        if let Some(cs_row) = col_key(row, "Name")?.and_then(|k| cs.row(k)) {
            out.push(col_str(cs_row, "Text")?);
        }
    }
    Ok(out)
}

fn collect_column_strings(table: &DatTable, col: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(table.row_count());
    for row in table.rows() {
        out.push(col_str(row, col)?);
    }
    Ok(out)
}
