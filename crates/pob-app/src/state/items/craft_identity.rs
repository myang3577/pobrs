//! Item header identity and the text edits for rarity, title, and base.

use super::craft::{ItemCraftPatch, checked_text, invalid};
use super::craft_properties::is_property;
use super::craft_text::CraftText;
use crate::AppError;

pub(super) struct Identity {
    rarity_line: Option<usize>,
    name_line: Option<usize>,
    base_line: Option<usize>,
    pub(super) body: usize,
    pub(super) name: String,
    pub(super) base: String,
    pub(super) synthesised_prefix: bool,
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
            synthesised_prefix: base.is_some_and(|(_, text)| text.starts_with("Synthesised ")),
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

fn checked_base(base: &str) -> Result<&str, AppError> {
    let base = checked_text(base)?;
    if is_property(base) || base.starts_with('{') {
        return Err(invalid("expected an item base name"));
    }
    Ok(base)
}

fn checked_rarity(rarity: Option<&str>) -> Result<Option<String>, AppError> {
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
    pub(super) fn edit_identity(&mut self, patch: &ItemCraftPatch) -> Result<(), AppError> {
        if patch.synthesised == Some(false) {
            self.clear_synthesised_prefix();
        }
        if patch.rarity.is_none() && patch.name.is_none() && patch.base_name.is_none() {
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
        let base = patch
            .base_name
            .as_deref()
            .map(checked_base)
            .transpose()?
            .unwrap_or(&self.properties.base_name);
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
            base,
        );
        let new_base = (has_title && !base.is_empty()).then(|| base.to_owned());
        self.replace_identity(name_line, new_name);
        match (base_line, new_base) {
            (Some(index), Some(base)) if patch.base_name.is_some() => {
                self.replace_identity(index, base);
            }
            (Some(index), None) => self.remove_identity(index),
            (None, Some(base)) if !was_named || patch.base_name.is_some() => {
                self.insert_identity(name_line + 1, base);
            }
            _ => {}
        }
        if let Some(rarity) = rarity {
            self.write_rarity(name_line, &rarity);
        }
        Ok(())
    }

    fn clear_synthesised_prefix(&mut self) {
        let Some(index) = self.identity.base_line else {
            return;
        };
        if let Some(base) = self.text_at(index).strip_prefix("Synthesised ") {
            self.replace_identity(index, base.to_owned());
            if let Some(base) = self.properties.base_name.strip_prefix("Synthesised ") {
                self.properties.base_name = base.to_owned();
            }
            if self.identity.name_line == Some(index)
                && let Some(name) = self.properties.name.strip_prefix("Synthesised ")
            {
                self.properties.name = name.to_owned();
            }
        }
    }

    fn write_rarity(&mut self, name_line: usize, rarity: &str) {
        let text = format!("Rarity: {rarity}");
        if let Some(index) = self.identity.rarity_line {
            self.replace_identity(index, text);
        } else {
            self.insert_identity(name_line, text);
        }
        if self.properties.rarity == "RELIC" {
            self.set_properties(|line| line.starts_with("Foil Unique"), []);
        }
    }
}
