//! `PoE` 2 trade query-mod generator, ported from upstream `PathOfBuilding-PoE2`
//! `src/Classes/TradeQueryGenerator.lua`.

mod categories;
mod options;
mod rules;
mod sources;

use std::collections::{BTreeMap, BTreeSet};

use self::categories::{CategoryIndex, MOD_GROUPS};
use self::options::named_options;
use self::rules::{HashLookup, apply_special_cases, resolve_mod_type, swap_inverse, tokenize};
#[cfg(test)]
pub(in crate::extract::data_files::trade) use self::rules::{
    extract_stat_hashes, swap_inverse as test_swap_inverse,
};
use super::api::TradeSiteCategory;
use super::{
    CommonInstallData, QueryModEntry, init_mod_groups, required_category, required_pool,
    strip_mod_text, update_category_range,
};
use crate::assets::game_files::OpenInstall;
use crate::extract::data_files::extract_runes_for_trade;
use crate::extract::data_files::runes::RuneTradeSlot;
use crate::extract::descriptions::poe2_lookups::{self, Poe2Names};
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
    pub(super) lookup_formats: &'a BTreeMap<&'a str, &'a str>,
    pub(super) names: &'a Poe2Names,
}

/// Generates all `PoE` 2 `query_mods` groups from an open install.
pub(super) fn generate(
    open: &OpenInstall,
    client_build: u32,
    categories: &[TradeSiteCategory],
) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
    let common = CommonInstallData::load(open, client_build)?;
    let runes = extract_runes_for_trade(open)?;
    let names = poe2_lookups::names(&open.files, &open.schema)?;
    generate_from_inputs(&Poe2Inputs {
        pools: &common.mods.pools,
        bases: &common.bases.bases,
        essences: &common.essences,
        rune_slots: &runes.trade_slots,
        categories,
        lookup_formats: &common.mods.lookup_formats(),
        names: &names,
    })
}

/// Pure generator over already-extracted `PoE` 2 tables and trade stats categories.
pub(super) fn generate_from_inputs(
    inputs: &Poe2Inputs<'_>,
) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
    let mut builder = Generator::new(inputs)?;
    let regular_mask = builder.category_index.all_category_names();
    let item_pool = required_pool(inputs.pools, "ModItem")?;

    builder.process_standard_pools(inputs.pools, &regular_mask)?;
    builder.process_breach_mods(item_pool, &regular_mask);
    builder.process_essences(inputs.essences, item_pool, &regular_mask)?;
    builder.process_allocates_enchants(required_category(inputs.categories, "enchant")?);
    builder.process_special_and_implicits(inputs.pools, inputs.bases, &regular_mask)?;
    builder.process_affinities(required_category(inputs.categories, "explicit")?);
    builder.process_runes(inputs.rune_slots, &regular_mask);
    builder.process_rune_influences(item_pool, &regular_mask);
    Ok(builder.mod_data)
}

struct Generator<'a> {
    category_index: CategoryIndex,
    hash_lookups: BTreeMap<&'static str, HashLookup<'a>>,
    mod_data: BTreeMap<String, BTreeMap<String, QueryModEntry>>,
    lookup_formats: &'a BTreeMap<&'a str, &'a str>,
    names: &'a Poe2Names,
}

impl<'a> Generator<'a> {
    fn new(inputs: &Poe2Inputs<'a>) -> Result<Self, String> {
        let hash_lookups = ["explicit", "implicit", "enchant", "rune"]
            .into_iter()
            .map(|cat| {
                Ok((
                    cat,
                    HashLookup::build(required_category(inputs.categories, cat)?),
                ))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            category_index: CategoryIndex::build(inputs.bases),
            hash_lookups,
            mod_data: init_mod_groups(MOD_GROUPS),
            lookup_formats: inputs.lookup_formats,
            names: inputs.names,
        })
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
            if let Some(options) = named_options(&raw_line, self.lookup_formats, self.names) {
                for (index, line) in options {
                    self.process_hash_line(
                        mod_type,
                        &format!("{trade_hash}|{index}"),
                        &line,
                        weight_key,
                        weight_val,
                        item_categories_mask,
                        item_categories_override,
                    );
                }
                continue;
            }
            if raw_line.contains("Grants Level") || raw_line.contains("inflict Decay") {
                continue;
            }
            self.process_hash_line(
                mod_type,
                &trade_hash.to_string(),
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
        unique_index: &str,
        raw_line: &str,
        weight_key: &[String],
        weight_val: &[i32],
        item_categories_mask: &BTreeSet<String>,
        item_categories_override: Option<&BTreeSet<String>>,
    ) {
        let (mut mod_line, special_singular, special_plural) = apply_special_cases(raw_line);
        let Some(invert) = self.ensure_entry(mod_type, unique_index, &mod_line) else {
            return;
        };

        if let Some(entry) = self
            .mod_data
            .get_mut(mod_type)
            .and_then(|bucket| bucket.get_mut(unique_index))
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

        let trade_text = self.mod_data[mod_type][unique_index].text.clone();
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
            .and_then(|bucket| bucket.get_mut(unique_index))
        {
            if saw_plus {
                entry.use_positive_sign = true;
            }
            for cat in cats {
                update_category_range(&mut entry.ranges, &cat, &tokens);
            }
        }
    }

    fn ensure_entry(&mut self, mod_type: &str, unique_index: &str, mod_line: &str) -> Option<bool> {
        if let Some(existing) = self.mod_data[mod_type].get(unique_index) {
            let swapped = swap_inverse(mod_line);
            let invert =
                swapped != mod_line && strip_mod_text(&existing.text) == strip_mod_text(&swapped);
            return Some(invert);
        }
        let trade_mod = self.hash_lookup(mod_type)?.find(unique_index)?;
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
