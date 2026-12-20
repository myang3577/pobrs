//! `PoE` 1 specialized modifier sources: combined item mods, essences, drop-only mods, veiled,
//! cluster notables, Watcher's Eye, and base implicits/enchants.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::super::required_pool;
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
) -> Result<HashMap<&'a str, &'a ExportedMod>, String> {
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
        for (id, m) in required_pool(pools, key)? {
            combined.insert(id.as_str(), m);
        }
    }
    Ok(combined)
}

impl Generator<'_> {
    pub(super) fn process_standard_pools(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        for pool_name in ["ModExplicit", "ModCorrupted", "ModDelve", "ModEldritch"] {
            self.generate_pool(required_pool(pools, pool_name)?, Some(regular_mask), None);
        }
        let jewel_mask = BTreeSet::from(["BaseJewel", "AnyJewel"]);
        self.generate_pool(required_pool(pools, "ModJewel")?, Some(&jewel_mask), None);
        let abyss_mask = BTreeSet::from(["AbyssJewel", "AnyJewel"]);
        let abyss_over = BTreeSet::from(["AbyssJewel"]);
        self.generate_pool(
            required_pool(pools, "ModJewelAbyss")?,
            Some(&abyss_mask),
            Some(&abyss_over),
        );
        let flask_mask = BTreeSet::from(["Flask"]);
        self.generate_pool(required_pool(pools, "ModFlask")?, Some(&flask_mask), None);
        Ok(())
    }

    pub(super) fn process_veiled_and_unique_pools(
        &mut self,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        self.generate_pool(required_pool(pools, "ModVeiled")?, Some(regular_mask), None);
        for (mod_id, m) in required_pool(pools, "ModJewelCluster")? {
            if mod_id.contains("AfflictionNotable") {
                self.process_mod(Some(mod_id), &ModInput::from_exported(m), None, None);
            }
        }
        let mask = BTreeSet::from(["BaseJewel", "AnyJewel"]);
        let over = BTreeSet::from(["AnyJewel"]);
        for (mod_id, m) in required_pool(pools, "Uniques/Special/WatchersEye")? {
            if !mod_id.contains("SublimeVision") && !mod_id.contains("SummonArbalist") {
                self.process_mod(
                    Some(mod_id),
                    &ModInput::from_exported_with_type(m, "WatchersEye"),
                    Some(&mask),
                    Some(&over),
                );
            }
        }
        Ok(())
    }

    pub(super) fn process_essences(
        &mut self,
        essences: &EssenceTable,
        item_mods: &HashMap<&str, &ExportedMod>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        for essence in essences.values() {
            for (item_type, mod_id) in &essence.mods {
                let m = item_mods
                    .get(mod_id.as_str())
                    .ok_or_else(|| format!("{} mod '{mod_id}' is not an item mod", essence.name))?;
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
        Ok(())
    }

    pub(super) fn process_drop_only(
        &mut self,
        drop_only: &DropOnly,
        pools: &BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
        let delve_pool = required_pool(pools, "ModDelve")?;
        let explicit_pool = required_pool(pools, "ModExplicit")?;
        for list in [&drop_only.incursion, &drop_only.delve] {
            for (mod_id, cats) in list {
                let m = delve_pool
                    .get(mod_id)
                    .or_else(|| explicit_pool.get(mod_id))
                    .ok_or_else(|| {
                        format!("drop-only mod '{mod_id}' is not in ModDelve or ModExplicit")
                    })?;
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
        Ok(())
    }

    pub(super) fn process_base_implicits_and_enchants(
        &mut self,
        bases: &[BaseItemDef],
        base_mod_ids: &BTreeMap<String, BaseModIds>,
        exclusive: &BTreeMap<String, ExportedMod>,
        regular_mask: &BTreeSet<&'static str>,
    ) -> Result<(), String> {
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
