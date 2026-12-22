//! Item header identity and the text edits for rarity, title, and base.

use pob_core::Game;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use pob_poe2::item::{parse_item_with_data, parse_mod_line};

use super::properties::is_property;
use super::text::CraftText;
use super::{ItemCraftPatch, checked_text, invalid};
use crate::BuildError;
use crate::build_state::jewels::is_jewel_text;

pub(super) struct Identity {
    rarity_line: Option<usize>,
    pub(super) name_line: Option<usize>,
    base_line: Option<usize>,
    pub(super) body: usize,
    pub(super) name: String,
    pub(super) base: String,
    pub(super) synthesized_prefix: bool,
    pub(super) unidentified: bool,
}

impl Identity {
    pub(super) fn read(text: &str, rarity: &str, resolved: Option<&str>) -> Self {
        let mut lines = text
            .lines()
            .map(str::trim)
            .enumerate()
            .filter(|(_, line)| !line.is_empty())
            .peekable();
        if lines
            .peek()
            .is_some_and(|(_, line)| line.starts_with("Item Class:"))
        {
            lines.next();
        }
        let rarity_line = lines
            .next_if(|(_, line)| line.starts_with("Rarity:"))
            .map(|(index, _)| index);
        lines.next_if(|(_, line)| *line == "--------");
        let name = lines.next();
        let unidentified = text.lines().any(|line| line.trim() == "Unidentified");
        let title = named(rarity) && !unidentified;
        let base = if title {
            lines.next_if(|(_, line)| {
                *line != "--------" && !is_property(line) && !line.starts_with(['{', '+', '-', '('])
            })
        } else {
            name
        };
        let body = base
            .or(name)
            .or(rarity_line.map(|index| (index, "")))
            .map_or(0, |(index, _)| index + 1);
        Self {
            rarity_line,
            name_line: name.map(|(index, _)| index),
            base_line: base.map(|(index, _)| index),
            body,
            synthesized_prefix: base.is_some_and(|(_, text)| text.starts_with("Synthesised ")),
            unidentified,
            name: name.map_or("", |(_, value)| value).to_owned(),
            base: resolved
                .or(base.map(|(_, value)| value))
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

fn named(rarity: &str) -> bool {
    matches!(rarity, "RARE" | "UNIQUE" | "RELIC")
}

fn checked_rarity(rarity: Option<&str>) -> Result<Option<String>, BuildError> {
    let Some(text) = rarity else { return Ok(None) };
    let upper = text.trim().to_ascii_uppercase();
    if !matches!(upper.as_str(), "NORMAL" | "MAGIC" | "RARE" | "UNIQUE") {
        return Err(invalid("rarity must be NORMAL, MAGIC, RARE, or UNIQUE"));
    }
    Ok(Some(upper))
}

fn format_name_line(
    has_title: bool,
    was_named: bool,
    effective_rarity: &str,
    old_name: &str,
    old_base: &str,
    title: &str,
    base: &str,
) -> String {
    if has_title {
        title.to_owned()
    } else if !was_named
        && effective_rarity == "MAGIC"
        && !old_base.is_empty()
        && old_name.contains(old_base)
    {
        old_name.replacen(old_base, base, 1)
    } else {
        base.to_owned()
    }
}

impl CraftText {
    pub(super) fn edit_identity(&mut self, patch: &ItemCraftPatch) -> Result<(), BuildError> {
        if patch.rarity.is_none() && patch.name.is_none() {
            return Ok(());
        }
        let rarity = checked_rarity(patch.rarity.as_deref())?;
        let effective_rarity = rarity.as_deref().unwrap_or(&self.properties.rarity);
        let was_named = named(&self.properties.rarity) && !self.identity.unidentified;
        let has_title = named(effective_rarity) && !self.identity.unidentified;
        if patch.name.is_some() && !has_title {
            return Err(invalid(
                "a custom title requires an identified rare or unique item",
            ));
        }
        let name_line = self
            .identity
            .name_line
            .ok_or_else(|| invalid("item has no name line"))?;
        let base = self.properties.base_name.clone();
        let title = patch
            .name
            .as_deref()
            .map(checked_text)
            .transpose()?
            .unwrap_or(&self.properties.name);
        let base_line = self.identity.base_line.filter(|&line| line != name_line);
        let new_name = format_name_line(
            has_title,
            was_named,
            effective_rarity,
            &self.properties.name,
            &self.properties.base_name,
            title,
            &base,
        );
        let new_base = (has_title && !base.is_empty()).then(|| base.clone());
        self.replace_line(name_line, new_name);
        match (base_line, new_base) {
            (Some(index), None) => self.remove_identity(index),
            (None, Some(base)) if !was_named => self.insert_identity(name_line + 1, base),
            _ => {}
        }
        if let Some(rarity) = rarity {
            self.write_rarity(name_line, &rarity);
        }
        Ok(())
    }

    fn write_rarity(&mut self, name_line: usize, rarity: &str) {
        let text = format!("Rarity: {rarity}");
        if let Some(index) = self.identity.rarity_line {
            self.replace_line(index, text);
        } else {
            self.insert_identity(name_line, text);
        }
        if self.properties.rarity == "RELIC" {
            self.set_properties(|line| line.starts_with("Foil Unique"), []);
        }
    }
}

pub(in crate::build_state::items) fn resolve_base<'a>(
    base_name: &str,
    data: &'a GameDataBundle,
) -> Option<&'a BaseItemDef> {
    let trimmed = base_name.trim();
    let stripped = trimmed.strip_prefix("Synthesised ").unwrap_or(trimmed);
    let stripped = stripped.strip_prefix("Superior ").unwrap_or(stripped);
    let name = data
        .bases
        .iter()
        .map(|base| base.name.as_str())
        .find(|name| name.eq_ignore_ascii_case(stripped))
        .or_else(|| data.longest_base_name_in(stripped))?;
    data.base_by_name(name)
}

/// Returns the lines of item text that give the base of a variant (`baseLines` in `Item.lua`).
pub(in crate::build_state) fn variant_base_lines(text: &str, data: &GameDataBundle) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|text| {
            let line = parse_mod_line(text);
            (line.variants.is_some() || line.versions.is_some())
                && data.base_by_name(&line.line).is_some()
        })
        .map(str::to_owned)
        .collect()
}

/// Returns the base of an item. Several `PoE 2` bases can share a name, so the whole item text
/// selects the base.
pub(in crate::build_state::items) fn resolve_item_base<'a>(
    game: Game,
    raw_text: &str,
    base_name: &str,
    game_data: &'a crate::GameData,
) -> Option<&'a BaseItemDef> {
    let data = &game_data.data;
    match game {
        Game::Poe1 => resolve_base(base_name, data),
        Game::Poe2 => {
            let parser = game_data.poe2_parser().ok()?;
            pob_poe2::calc::find_base(data, &parse_item_with_data(raw_text, data, parser))
                .or_else(|| resolve_base(base_name, data))
        }
    }
}

pub(in crate::build_state::items) fn item_class_from_text(text: &str) -> Option<&str> {
    text.lines()
        .take_while(|line| line.trim() != "--------")
        .find_map(|line| line.trim().strip_prefix("Item Class:"))
        .map(str::trim)
        .filter(|class| !class.is_empty())
}

pub(in crate::build_state::items) fn raw_base_name(text: &str) -> String {
    let rarity = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .map_or("NORMAL", str::trim)
        .to_ascii_uppercase();
    let identity = Identity::read(text, &rarity, None);
    if identity.base.is_empty() {
        identity.name
    } else {
        identity.base
    }
}

/// The item type of an item: the type of its base in `data`, `Jewel` for jewel text, or the type
/// whose bases have the item class of its `Item Class:` line.
pub(in crate::build_state::items) fn resolve_item_type(
    base_name: &str,
    item_class: Option<&str>,
    raw_text: &str,
    data: Option<&GameDataBundle>,
) -> Option<String> {
    if let Some(base) = data.and_then(|data| resolve_base(base_name, data)) {
        return Some(base.item_type.clone());
    }
    if is_jewel_text(raw_text) {
        return Some("Jewel".to_owned());
    }
    item_class
        .and_then(|class| data?.item_type_of_class(class))
        .map(str::to_owned)
}
