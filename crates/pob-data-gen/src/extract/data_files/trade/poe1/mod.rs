//! `PoE` 1 trade query-mod generator, ported from upstream `PathOfBuilding`
//! `src/Classes/TradeQueryGenerator.lua` and `TradeHelpers.swapInverse`, plus the
//! `PearlOfTsoatha` support-gem group.

mod categories;
mod rules;
mod sources;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;

pub(in crate::extract::data_files::trade) use self::categories::TRADE_CATEGORY_NAMES;
use self::categories::{BaseIndex, CraftedTypes, MOD_GROUPS, regular_item_mask};
#[cfg(test)]
pub(in crate::extract::data_files::trade) use self::rules::swap_inverse as test_swap_inverse;
use self::rules::{
    StatLookup, apply_special_cases, build_pearl_mods, format_stat_order, match_trade_stat,
    resolve_mod_type, swap_inverse, tokenize,
};
use self::sources::build_combined_item_mods;
use super::api::TradeSiteCategory;
use super::{
    CommonInstallData, QueryModEntry, init_mod_groups, required_category, required_pool,
    update_category_range,
};
use crate::assets::game_files::OpenInstall;
use crate::extract::bases::BaseModIds;
use crate::extract::data_files::extract_master_mods;
use crate::extract::data_files::master_mods::MasterMod;
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::EssenceTable;
use crate::extract::stat_descriptions::extract_stat_descriptions;
use crate::game_data::BaseItemDef;
use crate::rule_tables::{DropOnly, game_dir, read_drop_only};
use crate::stat_descriptions::StatDescriptions;

/// Unified mod view for both game-file `ExportedMod` and crafting-bench `MasterMod`.
pub(super) struct ModInput<'a> {
    kind: Option<&'a str>,
    pub(super) affix: &'a str,
    lines: &'a [String],
    stat_order: &'a [f64],
    group: &'a str,
    pub(super) weight_key: &'a [String],
    pub(super) weight_val: &'a [i32],
    pub(super) weight_multiplier_key: &'a [String],
    pub(super) weight_multiplier_val: &'a [i32],
    pub(super) crafted_types: Option<&'a CraftedTypes>,
}

impl<'a> ModInput<'a> {
    pub(super) fn from_exported(m: &'a ExportedMod) -> Self {
        Self {
            kind: m.kind.as_deref(),
            affix: &m.affix,
            lines: &m.lines,
            stat_order: &m.stat_order,
            group: &m.group,
            weight_key: &m.weight_key,
            weight_val: &m.weight_val,
            weight_multiplier_key: &m.weight_multiplier_key,
            weight_multiplier_val: &m.weight_multiplier_val,
            crafted_types: None,
        }
    }

    pub(super) fn from_exported_with_type(m: &'a ExportedMod, kind: &'a str) -> Self {
        let mut input = Self::from_exported(m);
        input.kind = Some(kind);
        input
    }

    fn from_master(m: &'a MasterMod) -> Self {
        Self {
            kind: m.kind,
            affix: &m.affix,
            lines: &m.lines,
            stat_order: &m.stat_order,
            group: &m.group,
            weight_key: &[],
            weight_val: &[],
            weight_multiplier_key: &[],
            weight_multiplier_val: &[],
            crafted_types: Some(&m.types),
        }
    }
}

/// All `PoE` 1 inputs needed to run the generator (also callable directly by offline unit tests).
pub(super) struct Poe1Inputs<'a> {
    pub(super) pools: &'a BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    pub(super) bases: &'a [BaseItemDef],
    pub(super) base_mod_ids: &'a BTreeMap<String, BaseModIds>,
    pub(super) essences: &'a EssenceTable,
    pub(super) drop_only: &'a DropOnly,
    pub(super) master_mods: &'a [MasterMod],
    pub(super) stat_descriptions: &'a StatDescriptions,
    pub(super) categories: &'a [TradeSiteCategory],
}

/// Generates all `PoE` 1 `query_mods` groups (including `PearlOfTsoatha`) from an open install.
pub(super) fn generate(
    open: &OpenInstall,
    client_build: u32,
    data_src: &Path,
    categories: &[TradeSiteCategory],
) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
    let common = CommonInstallData::load(open, client_build)?;
    let master_mods = extract_master_mods(open)?;
    let drop_only = read_drop_only(&game_dir(data_src, Game::Poe1))?;
    let stat_descriptions = extract_stat_descriptions(
        Game::Poe1,
        &open.files,
        &open.schema,
        &BTreeSet::from(["stat_descriptions".to_owned()]),
    )?;
    generate_from_inputs(&Poe1Inputs {
        pools: &common.mods.pools,
        bases: &common.bases.bases,
        base_mod_ids: &common.bases.base_mod_ids,
        essences: &common.essences,
        drop_only: &drop_only,
        master_mods: &master_mods,
        stat_descriptions: &stat_descriptions,
        categories,
    })
}

/// Pure generator over already-extracted `PoE` 1 tables and trade stats categories.
pub(super) fn generate_from_inputs(
    inputs: &Poe1Inputs<'_>,
) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
    let mut builder = Generator::new(inputs.bases, inputs.categories)?;
    let mut regular_mask = regular_item_mask();

    builder.process_standard_pools(inputs.pools, &regular_mask)?;
    builder.process_essences(
        inputs.essences,
        &build_combined_item_mods(inputs.pools)?,
        &regular_mask,
    )?;
    builder.process_drop_only(inputs.drop_only, inputs.pools, &regular_mask)?;

    regular_mask.insert("Flask");
    for master in inputs.master_mods {
        builder.process_mod(
            None,
            &ModInput::from_master(master),
            Some(&regular_mask),
            None,
        );
    }
    builder.process_veiled_and_unique_pools(inputs.pools, &regular_mask)?;
    builder.process_base_implicits_and_enchants(
        inputs.bases,
        inputs.base_mod_ids,
        required_pool(inputs.pools, "ModItemExclusive")?,
        &regular_mask,
    )?;

    let pearl = build_pearl_mods(inputs.stat_descriptions)?;
    builder.mod_data.insert("PearlOfTsoatha".to_owned(), pearl);
    Ok(builder.mod_data)
}

struct Generator<'a> {
    base_index: BaseIndex,
    stat_lookups: BTreeMap<&'static str, StatLookup<'a>>,
    mod_data: BTreeMap<String, BTreeMap<String, QueryModEntry>>,
}

impl<'a> Generator<'a> {
    fn new(bases: &[BaseItemDef], categories: &'a [TradeSiteCategory]) -> Result<Self, String> {
        let stat_lookups = ["explicit", "implicit", "enchant"]
            .into_iter()
            .map(|cat| Ok((cat, StatLookup::build(required_category(categories, cat)?))))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            base_index: BaseIndex::build(bases)?,
            stat_lookups,
            mod_data: init_mod_groups(MOD_GROUPS),
        })
    }

    fn stat_lookup(&self, mod_type: &str) -> Option<&StatLookup<'a>> {
        let cat = match mod_type {
            "Explicit" | "WatchersEye" | "PassiveNode" => "explicit",
            "Implicit" | "Corrupted" | "Eater" | "Exarch" => "implicit",
            "Enchant" => "enchant",
            _ => return None,
        };
        self.stat_lookups.get(cat)
    }

    fn generate_pool(
        &mut self,
        pool: &BTreeMap<String, ExportedMod>,
        mask: Option<&BTreeSet<&'static str>>,
        override_cats: Option<&BTreeSet<&'static str>>,
    ) {
        for (mod_id, m) in pool {
            self.process_mod(
                Some(mod_id),
                &ModInput::from_exported(m),
                mask,
                override_cats,
            );
        }
    }

    fn process_mod(
        &mut self,
        mod_id: Option<&str>,
        m: &ModInput<'_>,
        item_categories_mask: Option<&BTreeSet<&'static str>>,
        item_categories_override: Option<&BTreeSet<&'static str>>,
    ) {
        if mod_id.is_some_and(|id| id.contains("HellscapeDownside")) {
            return;
        }
        let mod_type = resolve_mod_type(m.kind, mod_id);
        if !self.mod_data.contains_key(mod_type) {
            return;
        }
        for (index, raw_line) in m.lines.iter().enumerate() {
            if raw_line.contains("Grants Level") || raw_line.contains("inflict Decay") {
                continue;
            }
            self.process_mod_line(
                m,
                mod_type,
                index,
                raw_line,
                item_categories_mask,
                item_categories_override,
            );
        }
    }

    fn process_mod_line(
        &mut self,
        m: &ModInput<'_>,
        mod_type: &str,
        index: usize,
        raw_line: &str,
        item_categories_mask: Option<&BTreeSet<&'static str>>,
        item_categories_override: Option<&BTreeSet<&'static str>>,
    ) {
        let order_idx = if raw_line.contains("Nearby Enemies have -") {
            index + 1
        } else {
            index
        };
        let stat_order = m
            .stat_order
            .get(order_idx)
            .copied()
            .map_or_else(|| "nil".to_owned(), format_stat_order);
        let unique_index = format!("{stat_order}_{}", m.group);
        let (mut mod_line, special_override, special_singular) =
            apply_special_cases(raw_line, m.group);

        let Some(inverse) = self.ensure_entry(
            mod_type,
            &unique_index,
            m.group,
            &mut mod_line,
            special_override,
            special_singular,
        ) else {
            return;
        };

        let trade_text = self.mod_data[mod_type][&unique_index].text.clone();
        let Some((tokens, last_sign)) = tokenize(&trade_text, &mod_line, inverse) else {
            return;
        };
        if !matches!(tokens.len(), 0 | 2 | 4) {
            return;
        }

        let cats = self.eligible_categories(m, item_categories_mask, item_categories_override);
        if let Some(entry) = self
            .mod_data
            .get_mut(mod_type)
            .and_then(|bucket| bucket.get_mut(&unique_index))
        {
            if let Some(sign) = last_sign {
                entry.sign = if sign.is_empty() { None } else { Some(sign) };
            }
            for cat in cats {
                update_category_range(&mut entry.ranges, cat, &tokens);
            }
        }
    }

    fn ensure_entry(
        &mut self,
        mod_type: &str,
        unique_index: &str,
        group: &str,
        mod_line: &mut String,
        special_override: Option<String>,
        special_singular: Option<String>,
    ) -> Option<bool> {
        if let Some(existing) = self.mod_data[mod_type].get(unique_index) {
            if let Some(inv_key) = existing.inverse_key.as_deref()
                && mod_line.contains(inv_key)
            {
                *mod_line = swap_inverse(mod_line).0;
                return Some(true);
            }
            return Some(false);
        }
        let lookup = self.stat_lookup(mod_type)?;
        let matched = match_trade_stat(lookup, group, mod_line)?;
        let mut entry = QueryModEntry::from_stat(matched.stat);
        entry.inverse_key = matched.inverse_key.map(str::to_owned);
        entry.override_line = matched.local_override.or(special_override);
        entry.override_singular = special_singular;
        if let Some(bucket) = self.mod_data.get_mut(mod_type) {
            bucket.insert(unique_index.to_owned(), entry);
        }
        Some(matched.inverse)
    }

    fn eligible_categories(
        &self,
        m: &ModInput<'_>,
        item_categories_mask: Option<&BTreeSet<&'static str>>,
        item_categories_override: Option<&BTreeSet<&'static str>>,
    ) -> Vec<&'static str> {
        if let Some(over) = item_categories_override {
            return over.iter().copied().collect();
        }
        let candidates: Vec<&'static str> = match item_categories_mask {
            Some(mask) => mask.iter().copied().collect(),
            None => TRADE_CATEGORY_NAMES.iter().map(|(cat, _)| *cat).collect(),
        };
        candidates
            .into_iter()
            .filter(|cat| self.base_index.can_mod_spawn(m, cat))
            .collect()
    }
}
