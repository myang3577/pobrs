//! Extracts `PoE` 1 tattoos and runegrafts from game files, matching upstream
//! `Export/Scripts/tattooPassives.lua`.

use std::collections::{BTreeMap, HashMap};

use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{StatRange, describe_stats};
use crate::extract::descriptions::poe1_granted::Poe1ExtraLookups;
use crate::extract::tables::{
    col_bool, col_int, col_int_list, col_key, col_key_list, col_str, index_by_key, index_by_str,
    read_table,
};
use crate::game_data::TattooDef;
use pob_core::Game::Poe1;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

struct TattooTables {
    stats: DatTable,
    overrides: DatTable,
    override_types: DatTable,
    override_limits: DatTable,
    tattoos: DatTable,
    target_sets: DatTable,
    passives: DatTable,
    base_items: DatTable,
    currency_exchange: DatTable,
    lookups: Poe1ExtraLookups,
    descriptors: StatDescriptorTable,
}

impl TattooTables {
    fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let table = |name| read_table(files, schema, Poe1, name);
        let base_items = table("BaseItemTypes")?;
        let (lookups, descriptors) = Poe1ExtraLookups::load_with_csd(
            files,
            schema,
            &base_items,
            "Metadata/StatDescriptions/passive_skill_stat_descriptions.csd",
        )?;
        Ok(Self {
            stats: table("Stats")?,
            overrides: table("PassiveSkillOverrides")?,
            override_types: table("PassiveSkillOverrideTypes")?,
            override_limits: table("PassiveOverrideLimits")?,
            tattoos: table("PassiveSkillTattoos")?,
            target_sets: table("PassiveSkillTattooTargetSets")?,
            passives: table("PassiveSkills")?,
            base_items,
            currency_exchange: table("CurrencyExchange")?,
            lookups,
            descriptors,
        })
    }

    fn describe_keystone(&self, passive_row: DatRow<'_>) -> Result<Vec<String>, String> {
        let mut lines_with_order: Vec<(String, f64)> = Vec::new();
        for (idx, stat_key) in col_key_list(passive_row, "Stats")?.into_iter().enumerate() {
            let Some(stat_row) = self.stats.row(stat_key) else {
                continue;
            };
            let stat_id = col_str(stat_row, "Id")?;
            let value = f64::from(col_int(passive_row, &format!("Stat{}", idx + 1))?);
            let one = HashMap::from([(
                stat_id,
                StatRange {
                    min: value,
                    max: value,
                },
            )]);
            let described = describe_stats(&self.descriptors, &one, &self.lookups.formatters);
            lines_with_order.extend(described.lines.into_iter().zip(described.orders));
        }
        lines_with_order.sort_by(|a, b| a.1.total_cmp(&b.1));
        Ok(lines_with_order.into_iter().map(|(line, _)| line).collect())
    }

    fn describe_override(&self, override_row: DatRow<'_>) -> Result<Vec<String>, String> {
        let stat_keys = col_key_list(override_row, "StatsKeys")?;
        let stat_vals = col_int_list(override_row, "StatValues")?;
        let mut stat_map = HashMap::new();
        for (idx, stat_key) in stat_keys.into_iter().enumerate() {
            let Some(stat_row) = self.stats.row(stat_key) else {
                continue;
            };
            let stat_id = col_str(stat_row, "Id")?;
            let value = f64::from(*stat_vals.get(idx).unwrap_or(&0));
            stat_map.insert(
                stat_id,
                StatRange {
                    min: value,
                    max: value,
                },
            );
        }
        let described = describe_stats(&self.descriptors, &stat_map, &self.lookups.formatters);
        let mut lines_with_order: Vec<(String, f64)> =
            described.lines.into_iter().zip(described.orders).collect();
        lines_with_order.sort_by(|a, b| a.1.total_cmp(&b.1));
        Ok(lines_with_order.into_iter().map(|(line, _)| line).collect())
    }
    fn build_tattoo(
        &self,
        override_row: DatRow<'_>,
        tattoo_idx: usize,
        limit_template: &str,
        base_by_name: &HashMap<String, usize>,
        exchange_by_base: &HashMap<usize, usize>,
    ) -> Result<Option<TattooDef>, String> {
        let override_id = col_str(override_row, "Id")?;
        let (target_type, target_value) = self.read_target_set(tattoo_idx)?;
        let type_key = col_key(override_row, "OverrideType")?
            .ok_or("PassiveSkillOverrides missing OverrideType")?;
        let override_type = col_str(
            self.override_types
                .row(type_key)
                .ok_or_else(|| format!("missing PassiveSkillOverrideTypes row {type_key}"))?,
            "Id",
        )?;
        let min_connected = u32::try_from(col_int(override_row, "MinimumConnected")?)
            .map_err(|err| format!("invalid MinimumConnected for {override_id}: {err}"))?;
        let limit_text = self.read_limit_text(override_row, limit_template)?;
        let active_effect_image = format!("{}.png", col_str(override_row, "Background")?);

        let is_keystone = override_type == "KeystoneTattoo";
        let (effective_id, name, raw_icon, mut stats) = if is_keystone {
            self.read_keystone_fields(override_row, &override_id)?
        } else {
            (
                override_id,
                col_str(override_row, "Name")?,
                col_str(override_row, "Icon")?,
                self.describe_override(override_row)?,
            )
        };
        if let Some(text) = limit_text {
            stats.push(text);
        }
        if effective_id == "DisplayRandomKeystone"
            || name.is_empty()
            || name.contains("DNT")
            || name.contains("of the Test")
        {
            return Ok(None);
        }

        let legacy =
            !is_keystone && self.is_legacy_tattoo(&name, base_by_name, exchange_by_base)?;
        let icon = raw_icon
            .strip_suffix(".dds")
            .map_or(raw_icon.clone(), |stem| format!("{stem}.png"));

        Ok(Some(TattooDef {
            name,
            icon,
            active_effect_image,
            stats,
            target_type,
            target_value,
            min_connected,
            legacy,
            override_type,
        }))
    }

    fn read_target_set(&self, tattoo_idx: usize) -> Result<(String, String), String> {
        let tattoo_row = self
            .tattoos
            .row(tattoo_idx)
            .ok_or_else(|| format!("missing PassiveSkillTattoos row {tattoo_idx}"))?;
        let target_key =
            col_key(tattoo_row, "NodeTarget")?.ok_or("PassiveSkillTattoos missing NodeTarget")?;
        let target_row = self
            .target_sets
            .row(target_key)
            .ok_or_else(|| format!("missing PassiveSkillTattooTargetSets row {target_key}"))?;
        Ok((col_str(target_row, "Type")?, col_str(target_row, "Value")?))
    }

    fn read_limit_text(
        &self,
        override_row: DatRow<'_>,
        limit_template: &str,
    ) -> Result<Option<String>, String> {
        let Some(limit_key) = col_key(override_row, "Limit")? else {
            return Ok(None);
        };
        let limit_row = self
            .override_limits
            .row(limit_key)
            .ok_or_else(|| format!("missing PassiveOverrideLimits row {limit_key}"))?;
        Ok(Some(
            limit_template.replace("{0}", &col_str(limit_row, "Description")?),
        ))
    }

    fn read_keystone_fields(
        &self,
        override_row: DatRow<'_>,
        override_id: &str,
    ) -> Result<(String, String, String, Vec<String>), String> {
        let passive_key = col_key(override_row, "PassiveSkill")?
            .ok_or_else(|| format!("keystone tattoo {override_id} missing PassiveSkill"))?;
        let passive_row = self
            .passives
            .row(passive_key)
            .ok_or_else(|| format!("missing PassiveSkills row {passive_key}"))?;
        Ok((
            col_str(passive_row, "Id")?,
            col_str(passive_row, "Name")?,
            col_str(passive_row, "Icon")?,
            self.describe_keystone(passive_row)?,
        ))
    }

    fn is_legacy_tattoo(
        &self,
        name: &str,
        base_by_name: &HashMap<String, usize>,
        exchange_by_base: &HashMap<usize, usize>,
    ) -> Result<bool, String> {
        let Some(&base_idx) = base_by_name.get(name) else {
            return Ok(false);
        };
        let Some(&exchange_idx) = exchange_by_base.get(&base_idx) else {
            return Ok(false);
        };
        let Some(exchange_row) = self.currency_exchange.row(exchange_idx) else {
            return Ok(false);
        };
        Ok(!col_bool(exchange_row, "EnabledInLeague")?)
    }
}

/// Extracts all named `PoE` 1 tattoos and runegrafts sorted by display name.
///
/// # Errors
///
/// Returns an error if any required `.datc64` or `.csd` file is missing or malformed.
pub(crate) fn extract_tattoos(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<TattooDef>, String> {
    let ctx = TattooTables::load(files, schema)?;
    let limit_template = ctx
        .lookups
        .client_strings_by_id
        .get("PassiveSkillTattooLimitReminder")
        .ok_or("missing ClientStrings row PassiveSkillTattooLimitReminder")?;
    let base_by_name = index_by_str(&ctx.base_items, "Name")?;
    let exchange_by_base = index_by_key(&ctx.currency_exchange, "BaseItemType")?;

    let mut tattoo_by_override_id: HashMap<String, usize> = HashMap::new();
    for tattoo_row in ctx.tattoos.rows() {
        if let Some(override_key) = col_key(tattoo_row, "Override")?
            && let Some(override_row) = ctx.overrides.row(override_key)
        {
            tattoo_by_override_id.insert(col_str(override_row, "Id")?, tattoo_row.index());
        }
    }
    let fallback_tattoo = tattoo_by_override_id
        .get("DisplayRandomKeystone")
        .copied()
        .ok_or("missing DisplayRandomKeystone in PassiveSkillTattoos")?;

    let mut by_name: BTreeMap<String, TattooDef> = BTreeMap::new();
    for override_row in ctx.overrides.rows() {
        let override_id = col_str(override_row, "Id")?;
        let tattoo_idx = tattoo_by_override_id
            .get(&override_id)
            .copied()
            .unwrap_or(fallback_tattoo);
        if let Some(tattoo) = ctx.build_tattoo(
            override_row,
            tattoo_idx,
            limit_template,
            &base_by_name,
            &exchange_by_base,
        )? {
            by_name.insert(tattoo.name.clone(), tattoo);
        }
    }

    Ok(by_name.into_values().collect())
}
