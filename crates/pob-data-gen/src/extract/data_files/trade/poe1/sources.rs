//! `PoE` 1 specialized modifier sources: combined item mods, essences, drop-only mods, veiled,
//! cluster notables, Watcher's Eye, and base implicits/enchants.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::categories::{base_trade_categories, collect_trade_categories_for_type};
use super::{Generator, ModInput};
use crate::extract::bases::BaseModIds;
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::EssenceTable;
use crate::game_data::BaseItemDef;
use crate::rule_tables::DropOnly;

/// Combines `data.itemMods.Item` in upstream's exact overwrite order (`Data.lua:686-692`).
pub(super) fn build_combined_item_mods<'a>(
    pools: &'a BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
) -> HashMap<&'a str, &'a ExportedMod> {
    let mut combined = HashMap::new();
    for key in [
        "ModExplicit",
        "ModItemExclusive",
        "ModCorrupted",
        "ModDelve",
        "ModSynthesis",
        "ModScourge",
        "ModEldritch",
        "ModMercenary",
    ] {
        if let Some(pool) = pools.get(key) {
            for (id, m) in pool {
                combined.insert(id.as_str(), m);
            }
        }
    }
    combined
}

impl Generator<'_> {
    pub(super) fn process_standard_pools(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) {
        for pool_name in ["ModExplicit", "ModCorrupted", "ModDelve", "ModEldritch"] {
            if let Some(pool) = pools.get(pool_name) {
                self.generate_pool(pool, Some(regular_mask), None);
            }
        }
        if let Some(pool) = pools.get("ModJewel") {
            let mask = BTreeSet::from(["BaseJewel", "AnyJewel"]);
            self.generate_pool(pool, Some(&mask), None);
        }
        if let Some(pool) = pools.get("ModJewelAbyss") {
            let mask = BTreeSet::from(["AbyssJewel", "AnyJewel"]);
            let over = BTreeSet::from(["AbyssJewel"]);
            self.generate_pool(pool, Some(&mask), Some(&over));
        }
        if let Some(pool) = pools.get("ModFlask") {
            let mask = BTreeSet::from(["Flask"]);
            self.generate_pool(pool, Some(&mask), None);
        }
    }

    pub(super) fn process_veiled_and_unique_pools(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) {
        if let Some(pool) = pools.get("ModVeiled") {
            self.generate_pool(pool, Some(regular_mask), None);
        }
        if let Some(cluster_pool) = pools.get("ModJewelCluster") {
            for (mod_id, m) in cluster_pool {
                if mod_id.contains("AfflictionNotable") {
                    self.process_mod(Some(mod_id), &ModInput::from_exported(m), None, None);
                }
            }
        }
        if let Some(we_pool) = pools.get("Uniques/Special/WatchersEye") {
            let mask = BTreeSet::from(["BaseJewel", "AnyJewel"]);
            let over = BTreeSet::from(["AnyJewel"]);
            for (mod_id, m) in we_pool {
                if !mod_id.contains("SublimeVision") && !mod_id.contains("SummonArbalist") {
                    self.process_mod(
                        Some(mod_id),
                        &ModInput::from_exported_with_type(m, "WatchersEye"),
                        Some(&mask),
                        Some(&over),
                    );
                }
            }
        }
    }

    pub(super) fn process_essences(
        &mut self,
        essences: &EssenceTable,
        item_mods: &HashMap<&str, &ExportedMod>,
        regular_mask: &BTreeSet<&'static str>,
    ) {
        for essence in essences.values() {
            for (item_type, mod_id) in &essence.mods {
                let Some(m) = item_mods.get(mod_id.as_str()) else {
                    continue;
                };
                let mapped =
                    item_type.replace("Thrusting One Handed Sword", "One Handed Sword: Thrusting");
                let mut mask = BTreeSet::new();
                collect_trade_categories_for_type(&mut mask, &mapped);
                self.process_mod(
                    Some(mod_id),
                    &ModInput::from_exported(m),
                    Some(regular_mask),
                    Some(&mask),
                );
            }
        }
    }

    pub(super) fn process_drop_only(
        &mut self,
        drop_only: &DropOnly,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) {
        let delve_pool = pools.get("ModDelve");
        let explicit_pool = pools.get("ModExplicit");
        for list in [&drop_only.incursion, &drop_only.delve] {
            for (mod_id, cats) in list {
                let Some(m) = delve_pool
                    .and_then(|p| p.get(mod_id))
                    .or_else(|| explicit_pool.and_then(|p| p.get(mod_id)))
                else {
                    continue;
                };
                let mut mask = BTreeSet::new();
                for cat in cats {
                    collect_trade_categories_for_type(&mut mask, cat);
                }
                if !mask.is_empty() {
                    self.process_mod(
                        Some(mod_id),
                        &ModInput::from_exported(m),
                        Some(regular_mask),
                        Some(&mask),
                    );
                }
            }
        }
    }

    pub(super) fn process_base_implicits_and_enchants(
        &mut self,
        bases: &[BaseItemDef],
        base_mod_ids: &BTreeMap<String, BaseModIds>,
        exclusive_pool: Option<&BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        let Some(exclusive) = exclusive_pool else {
            return Ok(());
        };
        let by_name: BTreeMap<&str, &BaseItemDef> =
            bases.iter().map(|b| (b.name.as_str(), b)).collect();
        for (name, base) in by_name {
            if base.item_type == "Graft" {
                continue;
            }
            let Some(ids) = base_mod_ids.get(name) else {
                continue;
            };
            self.process_base_mod_list(
                base,
                "Implicit",
                &ids.implicit_ids,
                exclusive,
                regular_mask,
            )?;
            self.process_base_mod_list(base, "Enchant", &ids.enchant_ids, exclusive, regular_mask)?;
        }
        Ok(())
    }

    fn process_base_mod_list(
        &mut self,
        base: &BaseItemDef,
        mod_type: &str,
        mod_ids: &[String],
        exclusive: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        for mod_id in mod_ids {
            let m = exclusive.get(mod_id).ok_or_else(|| {
                format!(
                    "base {} mod id '{mod_id}' not in ModItemExclusive",
                    base.name
                )
            })?;
            let mask_override = base_trade_categories(base, mod_type == "Implicit");
            if !mask_override.is_empty() {
                self.process_mod(
                    Some(""),
                    &ModInput::from_exported_with_type(m, mod_type),
                    Some(regular_mask),
                    Some(&mask_override),
                );
            }
        }
        Ok(())
    }
}
