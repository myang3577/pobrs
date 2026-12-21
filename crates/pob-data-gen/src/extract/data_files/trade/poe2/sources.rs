//! `PoE` 2 specialized modifier sources: breach/genesis tree mods, essences, allocates enchants,
//! unique jewels, base implicits, runes, and rune influences.

use std::collections::{BTreeMap, BTreeSet};

use super::Generator;
use super::categories::{ESSENCE_CATEGORIES, MARTIAL_WEAPONS, RUNE_INFLUENCES, str_set};
use crate::extract::data_files::runes::RuneTradeSlot;
use crate::extract::data_files::trade::api::TradeSiteStat;
use crate::extract::data_files::trade::{QueryModEntry, required_pool};
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::EssenceTable;
use crate::game_data::BaseItemDef;

impl Generator<'_> {
    pub(super) fn process_affinities(&mut self, explicit: &[TradeSiteStat]) {
        let names: BTreeSet<_> = self
            .names
            .iter()
            .filter(|(formatter, _)| formatter.ends_with("_affinity"))
            .flat_map(|(_, names)| names.values().map(|name| name.to_lowercase()))
            .collect();
        let bucket = self
            .mod_data
            .entry("PaleSovereignsDemand".to_owned())
            .or_default();
        for stat in explicit {
            if let Some(name) = stat.text.strip_prefix("Grants ")
                && name.ends_with(" Affinity")
                && names.contains(&name.to_lowercase())
            {
                let mut entry = QueryModEntry::from_stat(stat);
                entry.ranges.insert("AnyJewel".to_owned(), [1.0, 1.0]);
                bucket.insert(stat.id.clone(), entry);
            }
        }
    }

    pub(super) fn process_standard_pools(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<String>,
    ) -> Result<(), String> {
        for pool_name in ["ModItem", "ModVeiled", "ModBloodmarked", "ModCorrupted"] {
            self.generate_pool(required_pool(pools, pool_name)?, regular_mask, None);
        }
        let jewel_mask = str_set(&["BaseJewel", "AnyJewel", "RadiusJewel"]);
        self.generate_pool(required_pool(pools, "ModJewel")?, &jewel_mask, None);
        let flask_mask = str_set(&["LifeFlask", "ManaFlask"]);
        self.generate_pool(required_pool(pools, "ModFlask")?, &flask_mask, None);
        let charm_mask = str_set(&["Charm"]);
        self.generate_pool(required_pool(pools, "ModCharm")?, &charm_mask, None);
        Ok(())
    }

    pub(super) fn process_special_and_implicits(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        bases: &[BaseItemDef],
        regular_mask: &BTreeSet<String>,
    ) -> Result<(), String> {
        self.process_prefixed_jewel_mods(
            required_pool(pools, "ModVeiled")?,
            "UniqueHeart",
            "HeartOfTheWell",
            &str_set(&["BaseJewel", "AnyJewel"]),
        );
        let exclusive_pool = required_pool(pools, "ModItemExclusive")?;
        self.process_prefixed_jewel_mods(
            exclusive_pool,
            "UniqueJewelRadius",
            "AgainstTheDarkness",
            &str_set(&["RadiusJewel", "AnyJewel"]),
        );
        self.process_base_implicits(bases, exclusive_pool, regular_mask);
        Ok(())
    }

    pub(super) fn process_breach_mods(
        &mut self,
        item_pool: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<String>,
    ) {
        for (name, m) in item_pool {
            if let Some(slots) = breach_override_slots(name, m) {
                self.process_mod(
                    m.kind.as_deref(),
                    &m.trade_hashes,
                    &m.weight_key,
                    &m.weight_val,
                    regular_mask,
                    Some(&slots),
                );
            }
        }
    }

    pub(super) fn process_essences(
        &mut self,
        essences: &EssenceTable,
        item_pool: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<String>,
    ) -> Result<(), String> {
        for (name, essence) in essences {
            if !name.contains("Perfect")
                || name == "Metadata/Items/Currency/CurrencyPerfectEssenceAttribute"
            {
                continue;
            }
            for (item_type, mod_name) in &essence.mods {
                let m = item_pool
                    .get(mod_name)
                    .ok_or_else(|| format!("{name} mod '{mod_name}' is not in ModItem"))?;
                let mapped = ESSENCE_CATEGORIES
                    .iter()
                    .find(|(from, _)| from == item_type)
                    .map_or(item_type.as_str(), |(_, to)| *to);
                let mask = BTreeSet::from([mapped.to_owned()]);
                self.process_mod(
                    m.kind.as_deref(),
                    &m.trade_hashes,
                    &m.weight_key,
                    &m.weight_val,
                    regular_mask,
                    Some(&mask),
                );
            }
        }
        let amulet = str_set(&["Amulet"]);
        for mod_name in [
            "EssencePercentStrength1",
            "EssencePercentDexterity1",
            "EssencePercentIntelligence1",
        ] {
            let m = item_pool
                .get(mod_name)
                .ok_or_else(|| format!("essence mod '{mod_name}' is not in ModItem"))?;
            self.process_mod(
                m.kind.as_deref(),
                &m.trade_hashes,
                &m.weight_key,
                &m.weight_val,
                regular_mask,
                Some(&amulet),
            );
        }
        Ok(())
    }

    pub(super) fn process_allocates_enchants(&mut self, enchants: &[TradeSiteStat]) {
        let bucket = self
            .mod_data
            .entry("AllocatesXEnchant".to_owned())
            .or_default();
        for entry in enchants {
            if entry.text.starts_with("Allocates ")
                && let Some(pipe) = entry.id.find('|')
            {
                bucket.insert(
                    entry.id[pipe + 1..].to_owned(),
                    QueryModEntry::from_stat(entry),
                );
            }
        }
    }

    fn process_prefixed_jewel_mods(
        &mut self,
        pool: &BTreeMap<String, ExportedMod>,
        prefix: &str,
        mod_type: &str,
        mask: &BTreeSet<String>,
    ) {
        let over = str_set(&["AnyJewel"]);
        for (name, m) in pool {
            if name.starts_with(prefix) {
                self.process_mod(
                    Some(mod_type),
                    &m.trade_hashes,
                    &m.weight_key,
                    &m.weight_val,
                    mask,
                    Some(&over),
                );
            }
        }
    }

    fn process_base_implicits(
        &mut self,
        bases: &[BaseItemDef],
        exclusive_pool: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<String>,
    ) {
        let by_id: BTreeMap<&str, &BaseItemDef> = bases
            .iter()
            .filter_map(|b| Some((b.base_id.as_deref()?, b)))
            .collect();
        for base in by_id.values() {
            let Some(implicit) = base.implicit.as_deref() else {
                continue;
            };
            if base.item_type == "Transcendent Limb" {
                continue;
            }
            let Some(m) = match_base_implicit_mod(implicit, exclusive_pool) else {
                continue;
            };
            let mask_override = self.category_index.categories_for_base(base);
            if !mask_override.is_empty() {
                self.process_mod(
                    Some("Implicit"),
                    &m.trade_hashes,
                    &m.weight_key,
                    &m.weight_val,
                    regular_mask,
                    Some(&mask_override),
                );
            }
        }
    }

    pub(super) fn process_runes(
        &mut self,
        rune_slots: &BTreeMap<String, Vec<RuneTradeSlot>>,
        regular_mask: &BTreeSet<String>,
    ) {
        for slot in rune_slots.values().flatten().filter(|s| s.has_lines) {
            let matched = self.category_index.categories_for_rune_slot(&slot.slot);
            if !matched.is_empty() {
                self.process_mod(
                    Some("Rune"),
                    &slot.trade_hashes,
                    &[],
                    &[],
                    regular_mask,
                    Some(&matched),
                );
            }
        }
    }

    pub(super) fn process_rune_influences(
        &mut self,
        item_pool: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<String>,
    ) {
        let martial = str_set(MARTIAL_WEAPONS);
        for &(slot, tags) in RUNE_INFLUENCES {
            let item_categories = if slot == "Weapon" {
                martial.clone()
            } else {
                BTreeSet::from([slot.to_owned()])
            };
            for &tag in tags {
                for m in item_pool.values() {
                    let has_tag = m
                        .weight_key
                        .iter()
                        .zip(&m.weight_val)
                        .any(|(k, &v)| k == tag && v > 0);
                    if has_tag {
                        self.process_mod(
                            m.kind.as_deref(),
                            &m.trade_hashes,
                            &m.weight_key,
                            &m.weight_val,
                            regular_mask,
                            Some(&item_categories),
                        );
                    }
                }
            }
        }
    }
}

fn breach_override_slots(name: &str, m: &ExportedMod) -> Option<BTreeSet<String>> {
    let mut tree_mod = false;
    let mut slots = str_set(&["Ring", "Belt"]);
    for (key, &val) in m.weight_key.iter().zip(&m.weight_val) {
        if key == "genesis_tree_minion" || key == "genesis_tree_caster" {
            tree_mod = true;
        }
        if key == "belt" && val == 0 {
            slots.remove("Belt");
        }
        if key == "ring" && val == 0 {
            slots.remove("Ring");
        }
    }
    if tree_mod {
        return Some(slots);
    }
    if name.starts_with("GenesisTreeRing") {
        return Some(str_set(&["Ring"]));
    }
    if name.starts_with("GenesisTreeBelt") {
        return Some(str_set(&["Belt"]));
    }
    None
}

/// Matches a base item's implicit text against `ModItemExclusive`, requiring all lines of the
/// candidate mod to appear contiguously starting at the matched line (longest match wins).
fn match_base_implicit_mod<'a>(
    implicit: &str,
    exclusive_pool: &'a BTreeMap<String, ExportedMod>,
) -> Option<&'a ExportedMod> {
    let implicit_lines: Vec<&str> = implicit.split('\n').filter(|l| !l.is_empty()).collect();
    if implicit_lines.iter().any(|l| l.contains("Grants Skill:")) {
        return None;
    }
    let mut matched: Option<&ExportedMod> = None;
    for i in 0..implicit_lines.len() {
        let tail = &implicit_lines[i..];
        if let Some(found) = longest_prefix_mod(tail, exclusive_pool) {
            matched = Some(found);
        }
    }
    matched
}

fn longest_prefix_mod<'a>(
    tail: &[&str],
    exclusive_pool: &'a BTreeMap<String, ExportedMod>,
) -> Option<&'a ExportedMod> {
    let mut best: Option<&ExportedMod> = None;
    for v in exclusive_pool.values() {
        if !v.lines.is_empty()
            && v.lines.len() <= tail.len()
            && v.lines.iter().zip(tail).all(|(a, b)| a == b)
            && best.is_none_or(|prev| v.lines.len() > prev.lines.len())
        {
            best = Some(v);
        }
    }
    best
}
