//! Tauri commands for non-mutating item equip previews and item/jewel pool CRUD.

pub(crate) mod affixes;
#[cfg(test)]
mod affixes_tests;
#[cfg(test)]
mod tests;

use pob_app::{
    CardLineRef, ComparedItem, ItemComparison, ItemCraftPatch, ItemDiffPreview, VariantSlot,
};
use pob_core::item::card::ItemCard;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn preview_equip_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, String> {
        self.lock()?
            .preview_equip_item(slot, raw_text)
            .map_err(|err| err.to_string())
    }

    /// Stat changes of `item` in each place that it fits, outside the session lock.
    pub(crate) fn compare_item(
        &self,
        item: &ComparedItem,
        slot: Option<&str>,
    ) -> Result<Vec<ItemComparison>, String> {
        let snapshot = self
            .lock()?
            .item_comparison_snapshot(item, slot)
            .map_err(|err| err.to_string())?;
        snapshot.compute().map_err(|err| err.to_string())
    }

    pub(crate) fn preview_update_item_text(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, String> {
        self.lock()?
            .preview_update_item_text(slot, raw_text)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn item_card(&self, raw_text: &str) -> Result<ItemCard, String> {
        self.lock()?
            .item_card(raw_text)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn migrated_item_text(&self, raw_text: &str) -> Result<String, String> {
        self.lock()?
            .migrated_item_text(raw_text)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn add_item(&self, raw_text: &str) -> Result<BuildView, String> {
        self.edit(|state| state.add_item(raw_text))
    }

    pub(crate) fn update_item_by_id(
        &self,
        item_id: u32,
        raw_text: &str,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_item_by_id(item_id, raw_text))
    }

    pub(crate) fn toggle_item_mod_line(
        &self,
        item_id: u32,
        line: &CardLineRef,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_item_mod_line(item_id, line))
    }

    pub(crate) fn delete_item(&self, item_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.delete_item(item_id))
    }

    pub(crate) fn delete_items(&self, item_ids: &[u32]) -> Result<BuildView, String> {
        self.edit(|state| state.delete_items(item_ids))
    }

    pub(crate) fn set_item_rune(
        &self,
        item_id: u32,
        socket_index: usize,
        rune_name: Option<String>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_item_rune(item_id, socket_index, rune_name))
    }

    pub(crate) fn set_character_rune(
        &self,
        slot: &str,
        rune_name: Option<&str>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_character_rune(slot, rune_name))
    }

    pub(crate) fn set_item_variant(&self, item_id: u32, variant: u32) -> Result<BuildView, String> {
        self.edit(|state| state.set_item_variant(item_id, variant))
    }

    pub(crate) fn set_item_mod_range(
        &self,
        item_id: u32,
        line_id: usize,
        value: f64,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_item_mod_range(item_id, line_id, value))
    }

    pub(crate) fn update_item_craft(
        &self,
        item_id: u32,
        patch: ItemCraftPatch,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_item_craft(item_id, patch))
    }

    pub(crate) fn set_item_variant_slot(
        &self,
        item_id: u32,
        slot: VariantSlot,
        variant_id: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_item_variant_slot(item_id, slot, variant_id))
    }

    pub(crate) fn equip_pool_item(&self, item_id: u32, slot: &str) -> Result<BuildView, String> {
        self.edit(|state| state.equip_pool_item(item_id, slot))
    }

    pub(crate) fn duplicate_pool_item(&self, item_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.duplicate_pool_item(item_id))
    }

    pub(crate) fn move_item(
        &self,
        item_id: u32,
        before_id: Option<u32>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.move_item(item_id, before_id))
    }
}

#[tauri::command]
pub(crate) async fn item_card(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<ItemCard, String> {
    run_blocking(state, move |desktop| desktop.item_card(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn toggle_item_mod_line(
    item_id: u32,
    line: CardLineRef,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_item_mod_line(item_id, &line)
    })
    .await
}

#[tauri::command]
pub(crate) async fn migrated_item_text(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| desktop.migrated_item_text(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn preview_equip_item(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_equip_item(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn compare_item(
    item: ComparedItem,
    slot: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Vec<ItemComparison>, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_item(&item, slot.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_update_item_text(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_update_item_text(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_item(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_item(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn update_item_by_id(
    item_id: u32,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_item_by_id(item_id, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_item(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.delete_item(item_id)).await
}

#[tauri::command]
pub(crate) async fn delete_items(
    item_ids: Vec<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.delete_items(&item_ids)).await
}

#[tauri::command]
pub(crate) async fn set_item_rune(
    item_id: u32,
    socket_index: usize,
    rune_name: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_item_rune(item_id, socket_index, rune_name)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_character_rune(
    slot: String,
    rune_name: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_character_rune(&slot, rune_name.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_item_variant(
    item_id: u32,
    variant: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_item_variant(item_id, variant)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_item_mod_range(
    item_id: u32,
    line_id: usize,
    value: f64,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_item_mod_range(item_id, line_id, value)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_item_craft(
    item_id: u32,
    patch: ItemCraftPatch,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_item_craft(item_id, patch)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_item_variant_slot(
    item_id: u32,
    slot: VariantSlot,
    variant_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_item_variant_slot(item_id, slot, variant_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn equip_pool_item(
    item_id: u32,
    slot: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.equip_pool_item(item_id, &slot)
    })
    .await
}

#[tauri::command]
pub(crate) async fn move_item(
    item_id: u32,
    before_id: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.move_item(item_id, before_id)).await
}

#[tauri::command]
pub(crate) async fn duplicate_pool_item(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.duplicate_pool_item(item_id)).await
}
