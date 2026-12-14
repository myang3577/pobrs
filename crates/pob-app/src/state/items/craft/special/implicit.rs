//! `PoE` 1 Add Implicit dialog queries, previews, and edits (`Modules/AddImplicitPopup.lua`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use pob_poe2::item::parse_mod_line;
use serde::{Deserialize, Serialize};

use super::{
    SCOURGE, apply_item_edit, build_mod_previews, format_mod_with_tags, is_enchant,
    resolve_base_and_tags,
};
use crate::state::items::craft::affix::ItemAffixPreviews;
use crate::state::items::craft::affix::pool::{EffectiveItemTags, affix_spawn_weight};
use crate::state::items::craft::text::CraftText;
use crate::state::items::craft::{checked_text, invalid};
use crate::{AppError, AppState};

/// Source identifier in the `PoE` 1 Add Implicit dialog (`AddImplicitPopup.lua`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImplicitSourceId {
    /// Vestigial unique implicit modifier.
    Vestigial,
    /// Searing Exarch eldritch implicit modifier.
    Exarch,
    /// Eater of Worlds eldritch implicit modifier.
    Eater,
    /// Free-text custom implicit modifier.
    Custom,
}

/// One selectable implicit modifier tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImplicitModOption {
    /// Modifier ID (affix ID for Exarch/Eater, vestigial mod ID for Vestigial).
    pub id: String,
    /// Display label (`lines.join("/")`).
    pub label: String,
    /// Modifier text lines.
    pub lines: Vec<String>,
    /// Source unique title for Vestigial implicits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_title: Option<String>,
}

/// One group in the `Type:` drop-down (Exarch/Eater) or one ungrouped entry (Vestigial).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImplicitGroupOption {
    /// Group display label (`#` replacing numeric values for Exarch/Eater; full text for
    /// Vestigial).
    pub label: String,
    /// Tiers in upstream order.
    pub mods: Vec<ImplicitModOption>,
}

/// One available source in the Add Implicit dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImplicitSourceOptions {
    /// Source identifier.
    pub id: ImplicitSourceId,
    /// Upstream display label (`"Vestigial"`, `"Searing Exarch"`, `"Eater of Worlds"`, `"Custom"`).
    pub label: String,
    /// Modifier groups for this source (empty for `"Custom"`).
    pub groups: Vec<ImplicitGroupOption>,
}

/// Complete option data for the `PoE` 1 Add Implicit dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemImplicitOptions {
    /// Available sources in upstream order.
    pub sources: Vec<ImplicitSourceOptions>,
}

/// Request to add an implicit modifier to a `PoE` 1 item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum AddImplicitRequest {
    /// Add or replace a Searing Exarch eldritch implicit.
    Exarch {
        /// Eldritch affix ID.
        mod_id: String,
    },
    /// Add or replace an Eater of Worlds eldritch implicit.
    Eater {
        /// Eldritch affix ID.
        mod_id: String,
    },
    /// Replace implicits with a Vestigial unique implicit.
    Vestigial {
        /// Vestigial modifier ID.
        mod_id: String,
    },
    /// Append a custom implicit line (`{custom}...`).
    Custom {
        /// Single-line modifier text.
        text: String,
    },
}

fn is_vestigial_base_type(item_type: &str) -> bool {
    matches!(
        item_type,
        "Helmet" | "Body Armour" | "Gloves" | "Boots" | "Shield"
    )
}

fn is_eldritch_base_type(item_type: &str) -> bool {
    matches!(item_type, "Helmet" | "Body Armour" | "Gloves" | "Boots")
}

fn is_vestigial_eligible(
    rarity: &str,
    title: &str,
    base: &BaseItemDef,
    data: &GameDataBundle,
) -> bool {
    if rarity != "UNIQUE" || !is_vestigial_base_type(&base.item_type) {
        return false;
    }
    let title_lower = title.to_ascii_lowercase();
    data.uniques.iter().any(|unique| {
        unique.name.eq_ignore_ascii_case(&title_lower)
            && (unique.source.is_none() || title_lower == "stasis prison")
    })
}

fn is_numeric_token(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

fn numeric_range_end(rest: &str) -> Option<usize> {
    let close = rest.find(')')?;
    let (min, max) = rest[..close].split_once('-')?;
    (is_numeric_token(min) && is_numeric_token(max)).then_some(close)
}

fn collapse_numeric_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_num = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            if !in_num {
                out.push('#');
                in_num = true;
            }
        } else {
            in_num = false;
            out.push(ch);
        }
    }
    out
}

/// Replaces `(min-max)` ranges and numbers with `#`, matching `AddImplicitPopup.lua:119`.
fn group_placeholder_label(label: &str) -> String {
    let mut after_ranges = String::with_capacity(label.len());
    let mut idx = 0;
    while idx < label.len() {
        if let Some(rest) = label[idx..].strip_prefix('(')
            && let Some(close) = numeric_range_end(rest)
        {
            after_ranges.push('#');
            idx += close + 2;
            continue;
        }
        let ch = label[idx..].chars().next().unwrap_or(' ');
        after_ranges.push(ch);
        idx += ch.len_utf8();
    }
    collapse_numeric_runs(&after_ranges)
}

fn cmp_stat_orders(a: &[f64], b: &[f64]) -> std::cmp::Ordering {
    for (va, vb) in a.iter().zip(b.iter()) {
        let ord = va.total_cmp(vb);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

fn trailing_tier_number(id: &str) -> u32 {
    let start = id
        .bytes()
        .rposition(|b| !b.is_ascii_digit())
        .map_or(0, |pos| pos + 1);
    id[start..].parse().unwrap_or(0)
}

fn presence_rank(id: &str, group: &str) -> u8 {
    if group.contains("PinnaclePresence") || id.contains("PinnaclePresence") {
        2
    } else {
        u8::from(group.contains("UniquePresence") || id.contains("UniquePresence"))
    }
}

fn build_eldritch_groups(
    data: &GameDataBundle,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
    affix_type: AffixType,
) -> Vec<ImplicitGroupOption> {
    let mut by_group: BTreeMap<String, Vec<&ItemAffixDef>> = BTreeMap::new();
    for affix in &data.item_affixes {
        if affix.source == AffixSource::Eldritch
            && affix.affix_type == affix_type
            && affix_spawn_weight(affix, Some(base), tags).is_some()
        {
            let key = affix
                .group
                .replace("PinnaclePresence", "")
                .replace("UniquePresence", "");
            by_group.entry(key).or_default().push(affix);
        }
    }
    let mut groups: Vec<(&ItemAffixDef, Vec<&ItemAffixDef>)> = by_group
        .into_values()
        .map(|mut tiers| {
            tiers.sort_by(|a, b| {
                presence_rank(&a.id, &a.group)
                    .cmp(&presence_rank(&b.id, &b.group))
                    .then_with(|| cmp_stat_orders(&a.stat_order, &b.stat_order))
                    .then_with(|| trailing_tier_number(&a.id).cmp(&trailing_tier_number(&b.id)))
                    .then_with(|| b.level.cmp(&a.level))
                    .then_with(|| a.id.cmp(&b.id))
            });
            let first = tiers[0];
            (first, tiers)
        })
        .collect();
    groups.sort_by(|(a, _), (b, _)| {
        cmp_stat_orders(&a.stat_order, &b.stat_order)
            .then_with(|| b.level.cmp(&a.level))
            .then_with(|| a.id.cmp(&b.id))
    });
    groups
        .into_iter()
        .map(|(first, tiers)| {
            let label = group_placeholder_label(&first.lines.join("/"));
            let mods = tiers
                .into_iter()
                .map(|affix| ImplicitModOption {
                    id: affix.id.clone(),
                    label: affix.lines.join("/"),
                    lines: affix.lines.clone(),
                    unique_title: None,
                })
                .collect();
            ImplicitGroupOption { label, mods }
        })
        .collect()
}

fn build_vestigial_groups(
    title: &str,
    base: &BaseItemDef,
    data: &GameDataBundle,
) -> Vec<ImplicitGroupOption> {
    let mut entries: Vec<_> = data
        .vestigial_mods
        .iter()
        .filter(|entry| {
            !entry.unique_title.eq_ignore_ascii_case(title)
                && data.uniques.iter().any(|unique| {
                    unique.name.eq_ignore_ascii_case(&entry.unique_title)
                        && unique.item_type == base.item_type
                })
        })
        .collect();
    entries.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.id.cmp(&b.id)));
    entries
        .into_iter()
        .map(|entry| {
            let label = entry.lines.join("/");
            ImplicitGroupOption {
                label: label.clone(),
                mods: vec![ImplicitModOption {
                    id: entry.id.clone(),
                    label,
                    lines: entry.lines.clone(),
                    unique_title: Some(entry.unique_title.clone()),
                }],
            }
        })
        .collect()
}

fn push_eldritch_source(
    sources: &mut Vec<ImplicitSourceOptions>,
    influences: &[String],
    id: ImplicitSourceId,
    label: &str,
    groups: Vec<ImplicitGroupOption>,
) {
    if influences.iter().any(|name| name == label) && !groups.is_empty() {
        sources.push(ImplicitSourceOptions {
            id,
            label: label.to_owned(),
            groups,
        });
    }
}

fn implicit_options_for_item(
    doc: &BuildDocument,
    data: &GameDataBundle,
    raw: &RawItem,
) -> Result<ItemImplicitOptions, AppError> {
    if doc.game != Game::Poe1 {
        return Ok(ItemImplicitOptions::default());
    }
    let editor = CraftText::new(doc.game, raw, Some(data));
    let craft = &editor.properties;
    let (base, tags) = resolve_base_and_tags(doc.game, raw, &editor, data)?;
    let mut sources = Vec::new();
    if is_vestigial_eligible(&craft.rarity, &craft.name, base, data) {
        let groups = build_vestigial_groups(&craft.name, base, data);
        if !groups.is_empty() {
            sources.push(ImplicitSourceOptions {
                id: ImplicitSourceId::Vestigial,
                label: "Vestigial".to_owned(),
                groups,
            });
        }
    }
    let is_unique = matches!(craft.rarity.as_str(), "UNIQUE" | "RELIC");
    if !is_unique && is_eldritch_base_type(&base.item_type) {
        push_eldritch_source(
            &mut sources,
            &craft.influences,
            ImplicitSourceId::Exarch,
            "Searing Exarch",
            build_eldritch_groups(data, base, &tags, AffixType::Exarch),
        );
        push_eldritch_source(
            &mut sources,
            &craft.influences,
            ImplicitSourceId::Eater,
            "Eater of Worlds",
            build_eldritch_groups(data, base, &tags, AffixType::Eater),
        );
    }
    sources.push(ImplicitSourceOptions {
        id: ImplicitSourceId::Custom,
        label: "Custom".to_owned(),
        groups: Vec::new(),
    });
    Ok(ItemImplicitOptions { sources })
}

fn apply_eldritch_implicit(editor: &mut CraftText, affix: &ItemAffixDef, flag: &str) {
    let existing: Vec<_> = editor
        .implicit_entries()
        .into_iter()
        .filter(|(_, _, text)| text.contains(flag))
        .collect();
    let new_lines: Vec<String> = affix
        .lines
        .iter()
        .map(|line| format_mod_with_tags(&affix.mod_tags, flag, line))
        .collect();
    if let Some(first_pos) = existing.first().map(|(pos, _, _)| *pos) {
        // Insert before removal: removal can also drop the group header above, which moves the
        // lines after it.
        editor.insert_implicit_lines_at(first_pos, new_lines);
        for (_, range, _) in &existing {
            editor.remove_source(range);
        }
    } else {
        for line in new_lines {
            editor.insert_mod(line, true);
        }
    }
    editor.refresh_implicit_header();
}

fn apply_custom_implicit(editor: &mut CraftText, text: &str) -> Result<(), AppError> {
    let clean = checked_text(text)?;
    if clean.starts_with('{') || parse_mod_line(clean).line != clean {
        return Err(invalid(
            "expected modifier text without item properties or tags",
        ));
    }
    editor.insert_mod(format!("{{custom}}{clean}"), true);
    editor.refresh_implicit_header();
    Ok(())
}

fn apply_eldritch_request(
    editor: &mut CraftText,
    data: &GameDataBundle,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
    expected_type: AffixType,
    mod_id: &str,
) -> Result<(), AppError> {
    let (flag, influence) = if expected_type == AffixType::Exarch {
        ("{exarch}", "Searing Exarch")
    } else {
        ("{eater}", "Eater of Worlds")
    };
    let has_influence = editor
        .properties
        .influences
        .iter()
        .any(|inf| inf == influence);
    if matches!(editor.properties.rarity.as_str(), "UNIQUE" | "RELIC")
        || !is_eldritch_base_type(&base.item_type)
        || !has_influence
    {
        return Err(invalid(format!("item does not have {influence} influence")));
    }
    let affix = data
        .affix_by_id(mod_id.trim())
        .ok_or_else(|| invalid(format!("unknown implicit modifier '{mod_id}'")))?;
    if affix.source != AffixSource::Eldritch
        || affix.affix_type != expected_type
        || affix_spawn_weight(affix, Some(base), tags).is_none()
    {
        return Err(invalid(format!(
            "implicit '{mod_id}' cannot be applied to '{}'",
            base.name
        )));
    }
    apply_eldritch_implicit(editor, affix, flag);
    Ok(())
}

fn apply_vestigial_request(
    editor: &mut CraftText,
    data: &GameDataBundle,
    base: &BaseItemDef,
    mod_id: &str,
) -> Result<(), AppError> {
    let craft = &editor.properties;
    if !is_vestigial_eligible(&craft.rarity, &craft.name, base, data) {
        return Err(invalid("this item cannot receive a vestigial implicit"));
    }
    let entry = data
        .vestigial_mods
        .iter()
        .find(|entry| entry.id == mod_id.trim())
        .ok_or_else(|| invalid(format!("unknown vestigial modifier '{mod_id}'")))?;
    let valid_source = !entry.unique_title.eq_ignore_ascii_case(&craft.name)
        && data.uniques.iter().any(|unique| {
            unique.name.eq_ignore_ascii_case(&entry.unique_title)
                && unique.item_type == base.item_type
        });
    if !valid_source {
        return Err(invalid(format!(
            "vestigial modifier '{mod_id}' is not valid for '{}'",
            craft.name
        )));
    }
    // Mirrors AddImplicitPopup.lua:201-203: replaces all implicitModLines.
    editor.remove_implicit_lines(|text, line| !is_enchant(line) && !text.contains(SCOURGE));
    for line in &entry.lines {
        editor.insert_mod(
            format_mod_with_tags(&entry.mod_tags, "{vestigial}", line),
            true,
        );
    }
    editor.refresh_implicit_header();
    Ok(())
}

fn item_with_implicit(
    doc: &BuildDocument,
    data: &GameDataBundle,
    raw: &RawItem,
    request: &AddImplicitRequest,
) -> Result<RawItem, AppError> {
    if doc.game != Game::Poe1 {
        return Err(invalid("Add Implicit is only supported for PoE 1"));
    }
    let mut editor = CraftText::new(doc.game, raw, Some(data));
    if !editor.properties.can_add_implicit {
        return Err(invalid("implicits cannot be added to this item"));
    }
    let (base, tags) = resolve_base_and_tags(doc.game, raw, &editor, data)?;
    match request {
        AddImplicitRequest::Custom { text } => apply_custom_implicit(&mut editor, text)?,
        AddImplicitRequest::Exarch { mod_id } => {
            apply_eldritch_request(&mut editor, data, base, &tags, AffixType::Exarch, mod_id)?;
        }
        AddImplicitRequest::Eater { mod_id } => {
            apply_eldritch_request(&mut editor, data, base, &tags, AffixType::Eater, mod_id)?;
        }
        AddImplicitRequest::Vestigial { mod_id } => {
            apply_vestigial_request(&mut editor, data, base, mod_id)?;
        }
    }
    Ok(editor.finish(doc.game, raw, Some(data)))
}

impl AppState {
    /// Returns the available implicit sources and modifiers for `item_id` (`PoE` 1).
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` or its base is unknown.
    pub fn item_implicit_options(&self, item_id: u32) -> Result<ItemImplicitOptions, AppError> {
        let (doc, data, raw) = self.item_and_data(item_id)?;
        implicit_options_for_item(doc, data, raw)
    }

    /// Adds an implicit modifier to `item_id` (`PoE` 1) and records one undo step.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, the item cannot accept the implicit, or the
    /// modifier is invalid.
    pub fn add_item_implicit(
        &mut self,
        item_id: u32,
        request: &AddImplicitRequest,
    ) -> Result<(), AppError> {
        apply_item_edit(self, item_id, |doc, data, raw| {
            item_with_implicit(doc, data, raw, request)
        })
    }

    /// Returns the item text after applying each implicit modifier of `mod_ids` from `source`,
    /// for sorting by stat impact and hover comparison tooltips.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` is unknown.
    pub fn implicit_mod_previews(
        &self,
        item_id: u32,
        source: ImplicitSourceId,
        mod_ids: &[String],
    ) -> Result<ItemAffixPreviews, AppError> {
        build_mod_previews(self, item_id, mod_ids, |doc, data, raw, id| {
            let request = match source {
                ImplicitSourceId::Exarch => AddImplicitRequest::Exarch { mod_id: id.clone() },
                ImplicitSourceId::Eater => AddImplicitRequest::Eater { mod_id: id.clone() },
                ImplicitSourceId::Vestigial => AddImplicitRequest::Vestigial { mod_id: id.clone() },
                ImplicitSourceId::Custom => AddImplicitRequest::Custom { text: id.clone() },
            };
            item_with_implicit(doc, data, raw, &request)
                .ok()
                .map(|item| item.text)
        })
    }
}
