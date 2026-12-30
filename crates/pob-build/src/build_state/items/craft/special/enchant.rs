//! `PoE` 1 Enchant Item dialog queries, previews, and edits (`ItemsTab.lua:2919-3133`).

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{BaseItemDef, EnchantmentSourceDef, GameDataBundle};
use pob_poe2::item::{LineFlag, parse_mod_line};

use super::{apply_item_edit, build_mod_previews, is_enchant};
use crate::build_state::edit::active_skill_set_ref;
use crate::build_state::items::craft::affix::ItemAffixPreviews;
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::invalid;
use crate::build_state::items::craft::text::CraftText;
use crate::{BuildError, BuildState};

/// Enchantment lines for one source (`Eternal Labyrinth`, `Harvest`, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnchantmentSourceEntry {
    /// Source key (for example `ENDGAME` or `HARVEST`).
    pub source_id: String,
    /// Display label in upstream `data.enchantmentSource`.
    pub label: String,
    /// Enchantment strings in upstream order (`/` separates two-line enchantments).
    pub lines: Vec<String>,
}

/// Enchantments for one active skill on a `PoE` 1 Helmet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnchantmentSkillGroup {
    /// Skill name (for example `Fireball`).
    pub skill: String,
    /// True when the active skill set uses this active skill.
    pub used_in_build: bool,
    /// Sources available for this skill, in upstream order.
    pub sources: Vec<EnchantmentSourceEntry>,
}

/// Structured enchantments for one `PoE` 1 item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemEnchantmentCatalog {
    /// Non-empty for Helmets (skill-grouped enchantments).
    pub skills: Vec<EnchantmentSkillGroup>,
    /// Non-empty for Boots, Gloves, Belt, Body Armor, Weapons, and Flasks.
    pub sources: Vec<EnchantmentSourceEntry>,
}

fn ordered_sources(
    order: &[EnchantmentSourceDef],
    map: &BTreeMap<String, Vec<String>>,
) -> Vec<EnchantmentSourceEntry> {
    order
        .iter()
        .filter_map(|source| {
            let lines = map.get(&source.id)?;
            (!lines.is_empty()).then(|| EnchantmentSourceEntry {
                source_id: source.id.clone(),
                label: source.label.clone(),
                lines: lines.clone(),
            })
        })
        .collect()
}

fn build_active_skill_names(doc: &BuildDocument, data: &GameDataBundle) -> HashSet<String> {
    let mut used = HashSet::new();
    let Some(skill_set) = active_skill_set_ref(doc) else {
        return used;
    };
    for group in &skill_set.groups {
        for gem in &group.gems {
            let gem_def = gem
                .gem_id
                .as_deref()
                .and_then(|id| data.gem_by_id(id))
                .or_else(|| {
                    (!gem.name_spec.is_empty())
                        .then(|| data.gem_by_name(&gem.name_spec))
                        .flatten()
                });
            let Some(gem_def) = gem_def else {
                continue;
            };
            let effect_ids = std::iter::once(gem_def.granted_effect_id.as_str())
                .chain(gem_def.secondary_granted_effect_id.as_deref())
                .chain(
                    gem_def
                        .additional_granted_effect_ids
                        .iter()
                        .map(String::as_str),
                );
            for effect_id in effect_ids {
                if let Some(skill) = data.skill_by_id(effect_id)
                    && !skill.is_support
                {
                    used.insert(skill.name.clone());
                }
            }
        }
    }
    used
}

/// The enchantments that an item of `base` can have. No skill of them is marked as used.
#[must_use]
pub fn base_enchantments(
    game_data: &crate::GameData,
    base: &BaseItemDef,
) -> ItemEnchantmentCatalog {
    let catalog = &game_data.data.enchantments;
    if base.item_type == "Helmet" {
        let skills = catalog
            .helmet
            .iter()
            .filter_map(|(skill, by_source)| {
                let sources = ordered_sources(&catalog.sources, by_source);
                (!sources.is_empty()).then(|| EnchantmentSkillGroup {
                    used_in_build: false,
                    skill: skill.clone(),
                    sources,
                })
            })
            .collect();
        return ItemEnchantmentCatalog {
            skills,
            sources: Vec::new(),
        };
    }
    let lookup_type = if base.flask.is_some() {
        "Flask"
    } else {
        base.item_type.as_str()
    };
    let sources = catalog
        .by_type
        .get(lookup_type)
        .map_or_default(|by_source| ordered_sources(&catalog.sources, by_source));
    ItemEnchantmentCatalog {
        skills: Vec::new(),
        sources,
    }
}

fn catalog_for_item(
    doc: &BuildDocument,
    game_data: &crate::GameData,
    raw: &RawItem,
) -> Result<ItemEnchantmentCatalog, BuildError> {
    if doc.game != Game::Poe1 {
        return Ok(ItemEnchantmentCatalog::default());
    }
    let editor = CraftText::new(doc.game, raw, Some(game_data));
    let base = resolve_item_base(doc.game, &raw.text, &editor.properties.base_name, game_data)
        .ok_or_else(|| {
            invalid(format!(
                "unknown base item '{}'",
                editor.properties.base_name
            ))
        })?;
    let mut catalog = base_enchantments(game_data, base);
    if !catalog.skills.is_empty() {
        let used_skills = build_active_skill_names(doc, &game_data.data);
        for group in &mut catalog.skills {
            group.used_in_build = used_skills.contains(&group.skill);
        }
    }
    Ok(catalog)
}

fn catalog_contains_line(catalog: &ItemEnchantmentCatalog, line: &str) -> bool {
    catalog
        .sources
        .iter()
        .chain(catalog.skills.iter().flat_map(|skill| skill.sources.iter()))
        .any(|source| source.lines.iter().any(|entry| entry == line))
}

fn existing_enchant_entries(editor: &CraftText) -> Vec<(usize, Range<usize>)> {
    editor
        .implicit_entries()
        .into_iter()
        .filter(|(_, _, text)| {
            let parsed = parse_mod_line(text);
            !parsed.has(LineFlag::Rune) && is_enchant(&parsed)
        })
        .map(|(idx, range, _)| (idx, range))
        .collect()
}

fn clear_existing_enchants(editor: &mut CraftText, existing: &[(usize, Range<usize>)]) {
    for (_, range) in existing {
        editor.remove_source(range);
    }
}

fn remove_enchant_slot(
    editor: &mut CraftText,
    existing: &[(usize, Range<usize>)],
    slot: usize,
    can_have_two: bool,
) {
    if can_have_two {
        if let Some((_, range)) = existing.get(slot) {
            editor.remove_source(range);
        }
    } else {
        clear_existing_enchants(editor, existing);
    }
}

fn insert_enchant_text(
    editor: &mut CraftText,
    existing: &[(usize, Range<usize>)],
    slot: usize,
    can_have_two: bool,
    text: &str,
) {
    if let Some((first, second)) = text.split_once('/') {
        clear_existing_enchants(editor, existing);
        let pos = editor.first_implicit_position();
        editor.insert_implicit_lines_at(
            pos,
            [
                format!("{{crafted}}{first}"),
                format!("{{crafted}}{second}"),
            ],
        );
        return;
    }
    if !can_have_two && existing.len() > 1 {
        clear_existing_enchants(editor, existing);
        let pos = editor.first_implicit_position();
        editor.insert_implicit_lines_at(pos, [format!("{{crafted}}{text}")]);
        return;
    }
    if let Some((line_idx, _)) = existing.get(slot) {
        editor.replace_line(*line_idx, format!("{{crafted}}{text}"));
        return;
    }
    let pos = existing
        .last()
        .map_or_else(|| editor.first_implicit_position(), |(idx, _)| idx + 1);
    editor.insert_implicit_lines_at(pos, [format!("{{crafted}}{text}")]);
}

/// Applies or removes an enchantment on a copy of `raw`, mirroring upstream `enchantItem`
/// (`ItemsTab.lua:2987-3016`).
fn enchanted_item(
    doc: &BuildDocument,
    game_data: &crate::GameData,
    raw: &RawItem,
    slot: usize,
    line: Option<&str>,
) -> Result<RawItem, BuildError> {
    if doc.game != Game::Poe1 {
        return Err(invalid("enchantments are only supported for PoE 1"));
    }
    if slot > 1 {
        return Err(invalid(format!("invalid enchantment slot {slot}")));
    }
    let mut editor = CraftText::new(doc.game, raw, Some(game_data));
    let can_have_two = editor.enchant_limit >= 2;
    if slot == 1 && !can_have_two {
        return Err(invalid("this item cannot have a second enchantment"));
    }
    let existing = existing_enchant_entries(&editor);
    match line {
        None => remove_enchant_slot(&mut editor, &existing, slot, can_have_two),
        Some(raw_text) => {
            let text = raw_text.trim();
            if text.is_empty() {
                return Err(invalid("enchantment text cannot be empty"));
            }
            let catalog = catalog_for_item(doc, game_data, raw)?;
            if !catalog_contains_line(&catalog, text) {
                return Err(invalid(format!(
                    "enchantment '{text}' is not valid for this item"
                )));
            }
            insert_enchant_text(&mut editor, &existing, slot, can_have_two, text);
        }
    }
    editor.refresh_implicit_header();
    Ok(editor.finish(doc.game, raw, Some(game_data)))
}

impl BuildState {
    /// Returns the structured `PoE` 1 enchantment options for `item_id`.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` or its base is unknown.
    pub fn item_enchantments(&self, item_id: u32) -> Result<ItemEnchantmentCatalog, BuildError> {
        let (doc, data, raw) = self.item_and_data(item_id)?;
        catalog_for_item(doc, data, raw)
    }

    /// Applies or removes an enchantment at zero-based `slot` (0 or 1) on `item_id`, recording
    /// one undo step.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, the game is not `PoE` 1, `slot` is out of range,
    /// or `line` is not a valid enchantment for the item.
    pub fn enchant_item(
        &mut self,
        item_id: u32,
        slot: usize,
        line: Option<&str>,
    ) -> Result<(), BuildError> {
        apply_item_edit(self, item_id, |doc, data, raw| {
            enchanted_item(doc, data, raw, slot, line)
        })
    }

    /// Returns the item text after applying each enchantment of `lines` at `slot`, for sorting
    /// by stat impact and hover comparison tooltips.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` is unknown.
    pub fn enchant_item_previews(
        &self,
        item_id: u32,
        slot: usize,
        lines: &[String],
    ) -> Result<ItemAffixPreviews, BuildError> {
        build_mod_previews(self, item_id, lines, |doc, data, raw, line| {
            enchanted_item(doc, data, raw, slot, Some(line))
                .ok()
                .map(|item| item.text)
        })
    }
}
