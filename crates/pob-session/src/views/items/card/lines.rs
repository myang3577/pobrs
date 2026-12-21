//! The body lines of item text, as the item card reads them.

use pob_core::item::card::CardLineKind;

use super::database::{CardText, DatabaseInfo};
use super::header::{BodyLine, Header};
use super::keys::{
    CATALYST_BY_DESCRIPTOR, FLAG_LINES, HIDDEN_KEYS, INFLUENCES, KIND_TAGS, MOD_BADGE_TAGS,
    PROPERTY_KEYS,
};
use super::variants::{VariantSelection, VariantTags};
use super::{DisplayMod, DisplayProperty};

/// A modifier line and the variants that show it.
#[derive(Debug, Clone)]
pub(super) struct DraftMod {
    pub(super) display: DisplayMod,
    tags: VariantTags,
}

/// The sections of an item text before the variant selection picks its lines.
#[derive(Debug, Clone, Default)]
pub(super) struct Draft {
    pub(super) influences: Vec<String>,
    pub(super) special_badges: Vec<String>,
    pub(super) is_foil: bool,
    catalyst_name: Option<String>,
    catalyst_quality: Option<String>,
    pub(super) runes: Vec<String>,
    pub(super) properties: Vec<DisplayProperty>,
    pub(super) requirements: Vec<String>,
    /// The class of a `Requires Class` line.
    pub(super) class_restriction: Option<String>,
    pub(super) mods: Vec<DraftMod>,
    pub(super) flags: Vec<String>,
    implicit_count: u32,
    selection: VariantSelection,
    database: DatabaseInfo,
}

/// `+N%` for a number, else the text.
fn signed_percent(value: &str) -> String {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit()) {
        format!("+{trimmed}%")
    } else {
        trimmed.to_owned()
    }
}

/// The `Key: value` parts of a line whose key has only letters and spaces.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let mut chars = key.chars();
    let first = chars.next()?;
    (first.is_ascii_alphabetic() && chars.all(|ch| ch.is_ascii_alphabetic() || ch == ' '))
        .then(|| (key, value.trim_start()))
}

/// The ` (kind)` marker at the end of a modifier line, and the text before it.
fn mod_suffix(line: &str) -> Option<(&str, &'static str)> {
    let trimmed = line.trim_end();
    let open = trimmed.strip_suffix(')')?.rfind('(')?;
    let kind = &trimmed[open + 1..trimmed.len() - 1];
    let (name, _) = KIND_TAGS
        .iter()
        .find(|(name, _)| kind.eq_ignore_ascii_case(name))?;
    let before = &trimmed[..open];
    let text = before.trim_end();
    (text.len() < before.len()).then_some((text, *name))
}

/// The `{tag}` prefix of a modifier line.
fn tag_prefix(line: &str) -> &str {
    let mut end = 0;
    while line[end..].starts_with('{') {
        match line[end..].find('}') {
            Some(close) => end += close + 1,
            None => break,
        }
    }
    &line[..end]
}

fn ends_with_marker(line: &str, marker: &str) -> bool {
    let trimmed = line.trim_end();
    trimmed
        .len()
        .checked_sub(marker.len())
        .and_then(|start| trimmed.get(start..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(marker))
}

impl Draft {
    /// Reads the lines of the body of `header`.
    pub(super) fn parse(header: &Header) -> Self {
        let mut draft = Self::default();
        if header.name.contains("Replica") {
            draft.add_badge("Experimented");
        }
        if starts_with_ignore_case(&header.name, "Foulborn ") {
            draft.add_badge("Foulborn");
        }
        if starts_with_ignore_case(
            header.base_type.as_deref().unwrap_or(&header.name),
            "Vestigial ",
        ) {
            draft.add_badge("Vestigial");
        }
        for line in &header.body {
            draft.add_line(line);
        }
        draft
    }

    /// The modifiers that the variant selection shows.
    pub(super) fn shown_mods(&self) -> Vec<DisplayMod> {
        let tags: Vec<&VariantTags> = self.mods.iter().map(|m| &m.tags).collect();
        self.selection
            .shown(&tags)
            .into_iter()
            .zip(&self.mods)
            .filter(|(shown, _)| *shown)
            .map(|(_, m)| m.display.clone())
            .collect()
    }

    /// The lines that the card of a database item adds.
    pub(super) fn database_lines(&self) -> Vec<CardText> {
        let tags: Vec<&VariantTags> = self.mods.iter().map(|m| &m.tags).collect();
        self.database.lines(self.selection.database_lines(&tags))
    }

    /// The catalyst and its quality, for example `Fertile (+20%)`.
    pub(super) fn catalyst(&self) -> Option<String> {
        let name = self.catalyst_name.as_ref()?;
        Some(match self.catalyst_quality.as_deref() {
            None | Some("") => name.clone(),
            Some(quality) => format!("{name} ({})", signed_percent(quality)),
        })
    }

    fn add_badge(&mut self, badge: &str) {
        if !self.special_badges.iter().any(|known| known == badge) {
            self.special_badges.push(badge.to_owned());
        }
    }

    fn add_line(&mut self, line: &BodyLine) {
        let text = line.text.as_str();
        if text.is_empty() || (text.len() >= 4 && text.chars().all(|ch| ch == '-')) {
            return;
        }
        if self.add_standalone(text) {
            return;
        }
        if let Some(list) = text.strip_prefix("Requires")
            && list.starts_with(char::is_whitespace)
            && !list.trim().is_empty()
        {
            if let Some(class) = list.trim().strip_prefix("Class ") {
                self.class_restriction = Some(class.trim().to_owned());
                return;
            }
            self.requirements
                .extend(list.trim().split(',').map(|part| part.trim().to_owned()));
            return;
        }
        let (key, value) = key_value(text).unwrap_or_default();
        if !self.add_key_value(key, value) {
            self.add_mod(text, line.index);
        }
    }

    fn add_standalone(&mut self, line: &str) -> bool {
        if let Some(influence) = line
            .strip_suffix(" Item")
            .filter(|name| INFLUENCES.contains(name))
        {
            if !self.influences.iter().any(|known| known == influence) {
                self.influences.push(influence.to_owned());
            }
            return true;
        }
        if self.add_catalyst_line(line) {
            return true;
        }
        let lower = line.to_ascii_lowercase();
        let marker = match lower.as_str() {
            "fractured item" => Some("Fractured"),
            "veiled prefix" | "veiled suffix" => Some("Veiled"),
            "desecrated prefix" | "desecrated suffix" => Some("Desecrated"),
            _ => None,
        };
        if let Some(marker) = marker {
            self.add_badge(marker);
            return true;
        }
        if lower == "foil unique"
            || (lower.starts_with("foil unique (") && lower.ends_with(')') && lower.len() > 14)
        {
            self.is_foil = true;
            return true;
        }
        if FLAG_LINES.contains(&line) {
            self.flags.push(line.to_owned());
            return true;
        }
        false
    }

    /// Reads a `Quality (<descriptor> Modifiers): <value>` catalyst line.
    fn add_catalyst_line(&mut self, line: &str) -> bool {
        let Some(rest) = line.strip_prefix("Quality") else {
            return false;
        };
        let rest = rest.trim_start();
        let Some((descriptor, value)) = rest
            .strip_prefix('(')
            .and_then(|inner| inner.split_once(" Modifiers):"))
        else {
            return false;
        };
        let descriptor = descriptor.trim();
        if descriptor.is_empty() || value.trim().is_empty() {
            return false;
        }
        let lower = descriptor.to_ascii_lowercase();
        let name = CATALYST_BY_DESCRIPTOR
            .iter()
            .find(|(key, _)| *key == lower)
            .map_or(descriptor, |(_, name)| name);
        self.catalyst_name = Some(name.to_owned());
        let value = value.trim();
        let value = if ends_with_marker(value, "(augmented)") {
            value
                .get(..value.len() - "(augmented)".len())
                .unwrap_or(value)
                .trim()
        } else {
            value
        };
        self.catalyst_quality = Some(value.to_owned());
        true
    }

    fn add_metadata(&mut self, key: &str, value: &str) -> bool {
        let trimmed = value.trim();
        match key {
            "Catalyst" => {
                if !trimmed.is_empty() && trimmed != "None" {
                    self.catalyst_name = Some(trimmed.to_owned());
                }
                true
            }
            "CatalystQuality" => {
                self.catalyst_quality = Some(trimmed.to_owned());
                true
            }
            "Memory Strands" if !trimmed.is_empty() && trimmed != "0" => {
                self.add_badge("Memory");
                true
            }
            "Rune" => {
                if !trimmed.is_empty() && trimmed != "None" {
                    self.runes.push(trimmed.to_owned());
                }
                true
            }
            _ => false,
        }
    }

    /// Handles a `Key: value` line. Returns false when the line is not an item header line.
    fn add_key_value(&mut self, key: &str, value: &str) -> bool {
        if self.add_metadata(key, value)
            || self.selection.add_spec(key, value)
            || self.database.add_spec(key, value)
        {
            return true;
        }
        if key == "Implicits" {
            self.implicit_count = value.trim().parse().unwrap_or(0);
        } else if key == "LevelReq" {
            self.requirements.push(format!("Level {value}"));
        } else if PROPERTY_KEYS.contains(&key) {
            let value = if key == "Quality" {
                signed_percent(value)
            } else {
                value.to_owned()
            };
            self.properties.push(DisplayProperty {
                label: key.to_owned(),
                value,
                modified: true,
            });
        } else if !HIDDEN_KEYS.contains(&key) {
            return false;
        }
        true
    }

    fn add_mod(&mut self, line: &str, source: usize) {
        let tags = tag_prefix(line);
        let implicit = self.implicit_count > 0;
        self.implicit_count = self.implicit_count.saturating_sub(1);
        let lower_tags = tags.to_ascii_lowercase();
        for (tag, badge) in MOD_BADGE_TAGS {
            if lower_tags.contains(tag) {
                self.add_badge(badge);
            }
        }
        for (marker, badge) in [("(veiled)", "Veiled"), ("(desecrated)", "Desecrated")] {
            if ends_with_marker(line, marker) {
                self.add_badge(badge);
            }
        }
        let suffix = mod_suffix(line);
        let body = &line[tags.len()..];
        let text = mod_suffix(body).map_or(body, |(text, _)| text).trim();
        if text.is_empty() {
            return;
        }
        let kind = KIND_TAGS
            .iter()
            .find(|(name, _)| {
                suffix.is_some_and(|(_, kind)| kind == *name)
                    || tags.contains(&format!("{{{name}}}"))
            })
            .map_or(
                if implicit {
                    CardLineKind::Implicit
                } else {
                    CardLineKind::Explicit
                },
                |(_, kind)| *kind,
            );
        self.mods.push(DraftMod {
            display: DisplayMod {
                kind,
                text: text.to_owned(),
                supported: true,
                disabled: tags.contains("{disabled}"),
                source: Some(source),
                notes: Vec::new(),
            },
            tags: VariantTags::of(tags),
        });
    }
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}
