//! `PoE` 2 trade query-mod generator, ported from upstream `PathOfBuilding-PoE2`
//! `src/Classes/TradeQueryGenerator.lua`.

mod categories;
mod rules;
mod sources;

use std::collections::{BTreeMap, BTreeSet};

use self::categories::{CategoryIndex, MOD_GROUPS};
use self::rules::{HashLookup, apply_special_cases, resolve_mod_type, swap_inverse, tokenize};
#[cfg(test)]
pub(in crate::extract::data_files::trade) use self::rules::{
    extract_stat_hashes, swap_inverse as test_swap_inverse,
};
use super::api::TradeSiteCategory;
use super::{
    CommonInstallData, QueryModEntry, index_categories, init_mod_groups, strip_mod_text,
    update_category_range,
};
use crate::assets::game_files::OpenInstall;
use crate::extract::data_files::extract_runes_for_trade;
use crate::extract::data_files::runes::RuneTradeSlot;
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::EssenceTable;
use crate::game_data::BaseItemDef;

/// Inputs for the pure `PoE` 2 generator (also used directly in offline unit tests).
pub(super) struct Poe2Inputs<'a> {
    pub(super) pools: &'a BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    pub(super) bases: &'a [BaseItemDef],
    pub(super) essences: &'a EssenceTable,
    pub(super) rune_slots: &'a BTreeMap<String, Vec<RuneTradeSlot>>,
    pub(super) categories: &'a [TradeSiteCategory],
}

/// Generates all `PoE` 2 `query_mods` groups from an open install.
pub(super) fn generate(
    open: &OpenInstall,
    client_build: u32,
    categories: &[TradeSiteCategory],
) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
    let common = CommonInstallData::load(open, client_build)?;
    let runes = extract_runes_for_trade(open)?;
    Ok(generate_from_inputs(&Poe2Inputs {
        pools: &common.mods.pools,
        bases: &common.bases.bases,
        essences: &common.essences,
        rune_slots: &runes.trade_slots,
        categories,
    }))
}

/// Pure generator over already-extracted `PoE` 2 tables and trade stats categories.
pub(super) fn generate_from_inputs(
    inputs: &Poe2Inputs<'_>,
) -> BTreeMap<String, BTreeMap<String, QueryModEntry>> {
    let mut builder = Generator::new(inputs.bases, inputs.categories);
    let regular_mask = builder.category_index.all_category_names();

    builder.process_standard_pools(inputs.pools, &regular_mask);
    if let Some(item_pool) = inputs.pools.get("ModItem") {
        builder.process_breach_mods(item_pool, &regular_mask);
        builder.process_essences(inputs.essences, item_pool, &regular_mask);
    }
    builder.process_allocates_enchants(inputs.categories);
    builder.process_special_and_implicits(inputs.pools, inputs.bases, &regular_mask);
    builder.process_runes(inputs.rune_slots, &regular_mask);
    if let Some(item_pool) = inputs.pools.get("ModItem") {
        builder.process_rune_influences(item_pool, &regular_mask);
    }
    builder.mod_data
}

struct Generator<'a> {
    category_index: CategoryIndex,
    hash_lookups: BTreeMap<&'static str, HashLookup<'a>>,
    mod_data: BTreeMap<String, BTreeMap<String, QueryModEntry>>,
}

impl<'a> Generator<'a> {
    fn new(bases: &[BaseItemDef], categories: &'a [TradeSiteCategory]) -> Self {
        let by_cat = index_categories(categories);
        let hash_lookups = ["explicit", "implicit", "enchant", "rune"]
            .into_iter()
            .filter_map(|cat| Some((cat, HashLookup::build(by_cat.get(cat)?))))
            .collect();
        Self {
            category_index: CategoryIndex::build(bases),
            hash_lookups,
            mod_data: init_mod_groups(MOD_GROUPS),
        }
    }

    fn hash_lookup(&self, mod_type: &str) -> Option<&HashLookup<'a>> {
        let cat = match mod_type {
            "Explicit" | "HeartOfTheWell" | "AgainstTheDarkness" => "explicit",
            "Implicit" => "implicit",
            "Corrupted" | "AllocatesXEnchant" | "Enchant" => "enchant",
            "Rune" => "rune",
            _ => return None,
        };
        self.hash_lookups.get(cat)
    }

    fn generate_pool(
        &mut self,
        pool: &BTreeMap<String, ExportedMod>,
        mask: &BTreeSet<String>,
        override_cats: Option<&BTreeSet<String>>,
    ) {
        for m in pool.values() {
            self.process_mod(
                m.kind.as_deref(),
                &m.trade_hashes,
                &m.weight_key,
                &m.weight_val,
                mask,
                override_cats,
            );
        }
    }

    fn process_mod(
        &mut self,
        kind: Option<&str>,
        trade_hashes: &BTreeMap<u32, Vec<String>>,
        weight_key: &[String],
        weight_val: &[i32],
        item_categories_mask: &BTreeSet<String>,
        item_categories_override: Option<&BTreeSet<String>>,
    ) {
        let Some(mod_type) = resolve_mod_type(kind) else {
            return;
        };
        if !self.mod_data.contains_key(mod_type) {
            return;
        }
        for (&trade_hash, mod_lines) in trade_hashes {
            let raw_line = mod_lines.join(" ");
            if raw_line.contains("Grants Level") || raw_line.contains("inflict Decay") {
                continue;
            }
            self.process_hash_line(
                mod_type,
                trade_hash,
                &raw_line,
                weight_key,
                weight_val,
                item_categories_mask,
                item_categories_override,
            );
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal helper passing per-mod context"
    )]
    fn process_hash_line(
        &mut self,
        mod_type: &str,
        trade_hash: u32,
        raw_line: &str,
        weight_key: &[String],
        weight_val: &[i32],
        item_categories_mask: &BTreeSet<String>,
        item_categories_override: Option<&BTreeSet<String>>,
    ) {
        let (mut mod_line, special_singular, special_plural) = apply_special_cases(raw_line);
        let unique_index = trade_hash.to_string();
        let Some(invert) = self.ensure_entry(mod_type, &unique_index, trade_hash, &mod_line) else {
            return;
        };

        if let Some(entry) = self
            .mod_data
            .get_mut(mod_type)
            .and_then(|bucket| bucket.get_mut(&unique_index))
        {
            if let Some(singular) = special_singular {
                entry.override_singular = Some(singular);
            }
            if let Some(plural) = special_plural {
                entry.override_plural = Some(plural);
            }
            if invert {
                entry.invert_on_negative = true;
                mod_line = swap_inverse(&mod_line);
            }
        }

        let trade_text = self.mod_data[mod_type][&unique_index].text.clone();
        let Some((tokens, saw_plus)) = tokenize(&trade_text, &mod_line, invert) else {
            return;
        };
        if !matches!(tokens.len(), 0 | 2 | 4) {
            return;
        }

        let cats = self.eligible_categories(
            weight_key,
            weight_val,
            item_categories_mask,
            item_categories_override,
        );
        if let Some(entry) = self
            .mod_data
            .get_mut(mod_type)
            .and_then(|bucket| bucket.get_mut(&unique_index))
        {
            if saw_plus {
                entry.use_positive_sign = true;
            }
            for cat in cats {
                update_category_range(&mut entry.ranges, &cat, &tokens);
            }
        }
    }

    fn ensure_entry(
        &mut self,
        mod_type: &str,
        unique_index: &str,
        trade_hash: u32,
        mod_line: &str,
    ) -> Option<bool> {
        if let Some(existing) = self.mod_data[mod_type].get(unique_index) {
            let swapped = swap_inverse(mod_line);
            let invert =
                swapped != mod_line && strip_mod_text(&existing.text) == strip_mod_text(&swapped);
            return Some(invert);
        }
        let trade_mod = self.hash_lookup(mod_type)?.find(trade_hash)?;
        let stripped_line = strip_mod_text(mod_line);
        let stripped_trade = strip_mod_text(&trade_mod.text);
        let invert =
            stripped_trade != stripped_line && stripped_trade == swap_inverse(&stripped_line);
        if let Some(bucket) = self.mod_data.get_mut(mod_type) {
            bucket.insert(unique_index.to_owned(), QueryModEntry::from_stat(trade_mod));
        }
        Some(invert)
    }

    fn eligible_categories(
        &self,
        weight_key: &[String],
        weight_val: &[i32],
        item_categories_mask: &BTreeSet<String>,
        item_categories_override: Option<&BTreeSet<String>>,
    ) -> Vec<String> {
        match item_categories_override {
            Some(over) => over.iter().cloned().collect(),
            None => item_categories_mask
                .iter()
                .filter(|cat| {
                    self.category_index
                        .can_mod_spawn(weight_key, weight_val, cat)
                })
                .cloned()
                .collect(),
        }
    }
}
