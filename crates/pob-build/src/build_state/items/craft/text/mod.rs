//! Item text layout and modifier source maintenance for crafting edits.

use std::ops::Range;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;

use super::super::reader::ItemReader;
use super::anoint::anointed_node;
use super::identity::Identity;
use super::properties::{Source, SourceKind, is_property, parsed_sources};
use super::{ItemCraftPatch, ItemCraftState, TaggedModLine, invalid};
use crate::BuildError;

mod implicits;
mod tags;

use self::tags::{checked_mod, tagged_mod_from_raw};

/// A modifier line and its advanced-copy header `(line, text)`, if it has one.
pub(super) type AffixMatchLine = (TaggedModLine, Option<(usize, String)>);

const IMPLICIT_HEADER: &str = concat!("Implicit", "s:");
/// An advanced copy header that sets no modifier flags or tags in the item parsers.
const NEUTRAL_HEADER: &str = "{ Modifier }";
const SEPARATOR: &str = "--------";

struct TextLine {
    text: String,
    original_index: Option<usize>,
}

pub(super) struct CraftText {
    lines: Vec<TextLine>,
    sources: Vec<Source>,
    next_source_index: usize,
    pub(super) identity: Identity,
    pub(super) enchant_limit: usize,
    /// Whether upstream crafts the item from its affixes.
    pub(super) crafted: bool,
    pub(super) properties: ItemCraftState,
}

impl CraftText {
    pub(super) fn new(game: Game, raw: &RawItem, data: Option<&GameDataBundle>) -> Self {
        Self::read(raw, &ItemReader::new(game, data))
    }

    pub(super) fn read(raw: &RawItem, reader: &ItemReader<'_>) -> Self {
        let (game, data) = (reader.game(), reader.data());
        let lines: Vec<_> = raw
            .text
            .lines()
            .enumerate()
            .map(|(index, line)| TextLine {
                text: line.to_owned(),
                original_index: Some(index),
            })
            .collect();
        // The public editor metadata and patch indexes use the same source lines without data.
        let (parsed, mut sources) = parsed_sources(raw, &ItemReader::new(game, None));
        let parsed = if data.is_some() {
            parsed_sources(raw, reader).0
        } else {
            parsed
        };
        let identity = Identity::read(&raw.text, &parsed.rarity, parsed.base_name.as_deref());
        sources.retain(|source| {
            source.lines.start >= identity.body
                && !is_property(lines[source.lines.start].text.trim())
        });
        sources.sort_by_key(|source| source.lines.start);
        let mods = sources
            .iter()
            .filter_map(|source| mod_at(&lines, source))
            .collect::<Vec<_>>();
        let anoints = sources
            .iter()
            .filter(|source| !source.crucible)
            .filter_map(|source| mod_at(&lines, source))
            .filter_map(|line| anointed_node(&line.text).map(str::to_owned))
            .collect();
        let (enchant_limit, crafted) = (parsed.enchant_limit, parsed.crafted);
        let properties = parsed.state(game, &identity, &raw.text, mods, anoints, data);
        let next_source_index = lines.len();
        let mut editor = Self {
            lines,
            sources,
            next_source_index,
            identity,
            enchant_limit,
            crafted,
            properties,
        };
        editor.properties.foulborn = editor.foulborn_mods(data);
        editor.properties.cluster = editor.cluster_state(data);
        editor.properties.cluster_notable_positions = editor.cluster_notable_positions(game);
        editor.properties.affix_slots = editor.affix_slots(game, data);
        editor
    }

    pub(super) fn text_at(&self, index: usize) -> &str {
        self.lines.get(index).map_or("", |line| line.text.trim())
    }

    pub(super) fn current_text(&self) -> String {
        self.lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn item_class(&self) -> Option<&str> {
        self.lines
            .iter()
            .take(self.identity.body.max(1))
            .find_map(|line| line.text.trim().strip_prefix("Item Class:"))
            .map(str::trim)
    }

    pub(super) fn replace_line(&mut self, index: usize, text: String) {
        self.lines[index].text = text;
    }

    pub(super) fn insert_identity(&mut self, index: usize, text: String) {
        self.insert_line(index, text);
        self.identity.body += 1;
    }

    pub(super) fn remove_identity(&mut self, index: usize) {
        self.lines.remove(index);
        self.identity.body -= 1;
    }

    /// The current index and the original lines of each modifier.
    pub(super) fn source_lines(&self) -> impl Iterator<Item = (usize, Range<usize>)> {
        self.sources.iter().filter_map(|source| {
            let index = self.index_of_original(source.lines.start)?;
            Some((index, source.lines.clone()))
        })
    }

    /// The current positions of the explicit modifiers of the selected variant.
    pub(super) fn active_explicit_lines(&self) -> impl Iterator<Item = usize> {
        self.sources
            .iter()
            .filter(|source| source.active_explicit)
            .filter_map(|source| self.index_of_original(source.lines.start))
    }

    pub(super) fn remove_line(&mut self, index: usize) {
        self.lines.remove(index);
    }

    fn index_of_original(&self, index: usize) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| line.original_index == Some(index))
    }

    fn first_mod(&self) -> Option<usize> {
        self.sources
            .iter()
            .filter_map(|source| self.index_of_original(source.lines.start))
            .min()
    }

    pub(super) fn insert_line(&mut self, index: usize, text: String) {
        self.lines.insert(
            index,
            TextLine {
                text,
                original_index: None,
            },
        );
    }

    /// Replaces matching properties and inserts the replacements before modifier text.
    pub(super) fn set_properties(
        &mut self,
        is_target: impl Fn(&str) -> bool,
        replacements: impl IntoIterator<Item = String>,
    ) {
        let start = self.identity.body;
        let end = self.first_mod().unwrap_or(self.lines.len());
        let existing = (start..end).find(|&index| is_target(self.text_at(index)));
        for index in (start..self.lines.len()).rev() {
            if is_target(self.text_at(index)) {
                self.lines.remove(index);
            }
        }
        let position = existing.unwrap_or(start);
        for (offset, text) in replacements.into_iter().enumerate() {
            self.insert_line(position + offset, text);
        }
    }

    pub(super) fn edit_mods(
        &mut self,
        game: Game,
        patch: &ItemCraftPatch,
        anoint: Option<&str>,
    ) -> Result<(), BuildError> {
        if let Some(index) = patch.remove_mod_index {
            let source = self
                .sources
                .iter()
                .filter(|source| source.editable())
                .nth(index)
                .ok_or_else(|| invalid(format!("modifier index {index} is out of range")))?;
            self.remove_source(&source.lines.clone());
        }
        let anoint_changed = patch
            .anoint
            .as_ref()
            .is_some_and(|patch| self.replace_anoint(game, patch.slot, anoint));
        if let Some(line) = &patch.add_mod {
            let (text, implicit) = checked_mod(line)?;
            self.insert_mod(text, implicit);
        }
        if patch.remove_mod_index.is_some() || anoint_changed || patch.add_mod.is_some() {
            self.refresh_implicit_header();
        }
        Ok(())
    }

    /// Writes the number of implicit lines before the modifiers.
    pub(super) fn refresh_implicit_header(&mut self) {
        let count = self
            .sources
            .iter()
            .filter(|source| {
                source.implicit() && self.index_of_original(source.lines.start).is_some()
            })
            .count();
        self.update_implicit_header(count);
    }

    pub(super) fn remove_source(&mut self, range: &Range<usize>) {
        let first = self
            .lines
            .iter()
            .position(|line| line.original_index.is_some_and(|i| range.contains(&i)));
        self.lines.retain(|line| {
            line.original_index
                .is_none_or(|index| !range.contains(&index))
        });
        // Headers above the removed lines stay while other lines of their group remain.
        if let Some(mut index) = first.filter(|&index| !self.is_source_line(index)) {
            while index > self.identity.body && self.text_at(index - 1).starts_with("{ ") {
                index -= 1;
                self.lines.remove(index);
            }
        }
    }

    fn is_source_line(&self, index: usize) -> bool {
        self.lines
            .get(index)
            .and_then(|line| line.original_index)
            .is_some_and(|line| {
                self.sources
                    .iter()
                    .any(|source| source.lines.contains(&line))
            })
    }

    /// Returns active modifier lines paired with any governing advanced-copy header `(line, text)`.
    pub(super) fn affix_match_lines(&self) -> Vec<(TaggedModLine, Option<(usize, String)>)> {
        self.affix_match_entries()
            .into_iter()
            .map(|(line, _)| line)
            .collect()
    }

    /// The lines of [`Self::affix_match_lines`], each with its current text position.
    pub(super) fn affix_match_entries(&self) -> Vec<(AffixMatchLine, usize)> {
        self.sources
            .iter()
            .filter_map(|source| {
                let start = self.index_of_original(source.lines.start)?;
                let line = self.current_mod_at(source, start)?;
                let header = self
                    .header_above(start)
                    .map(|(index, text)| (index, text.to_owned()));
                Some(((line, header), start))
            })
            .collect()
    }

    /// The original lines of the modifiers that start at the current text `positions`.
    pub(super) fn sources_at(&self, positions: &[usize]) -> Vec<Range<usize>> {
        self.source_lines()
            .filter(|(index, _)| positions.contains(index))
            .map(|(_, lines)| lines)
            .collect()
    }

    fn header_above(&self, position: usize) -> Option<(usize, &str)> {
        (self.identity.body..position)
            .rev()
            .map(|index| (index, self.text_at(index)))
            .find(|&(_, text)| text.starts_with("{ ") || text == SEPARATOR)
            .filter(|&(_, text)| text != SEPARATOR)
    }

    fn current_mod_at(&self, source: &Source, start: usize) -> Option<TaggedModLine> {
        if !source.editable() {
            return None;
        }
        let raw = self.lines.get(start)?.text.trim();
        let mut line = tagged_mod_from_raw(raw, source);
        for orig in source.lines.start + 1..source.lines.end {
            if let Some(pos) = self.index_of_original(orig) {
                line.text.push(' ');
                line.text.push_str(self.lines[pos].text.trim());
            }
        }
        Some(line)
    }

    /// True when the `PoE` 1 parser applies an advanced copy header to a line at `position`.
    fn under_header(&self, position: usize) -> bool {
        self.header_above(position).is_some()
    }

    fn implicit_sources(&self) -> impl Iterator<Item = (&Source, &str)> {
        self.sources
            .iter()
            .filter(|source| source.implicit())
            .filter_map(|source| {
                let index = self.index_of_original(source.lines.start)?;
                Some((source, self.text_at(index)))
            })
    }

    /// Item text of the lines that the implicit header counts.
    pub(super) fn implicit_texts(&self) -> impl Iterator<Item = &str> {
        self.implicit_sources().map(|(_, text)| text)
    }

    /// Removes the lines that the implicit header counts and that `is_target` accepts.
    pub(super) fn remove_implicits(&mut self, is_target: impl Fn(&str) -> bool) {
        let targets: Vec<_> = self
            .implicit_sources()
            .filter(|(_, text)| is_target(text))
            .map(|(source, _)| source.lines.clone())
            .collect();
        for lines in targets {
            self.remove_source(&lines);
        }
    }

    pub(super) fn clear_crucible(&mut self) {
        let sources: Vec<_> = self
            .sources
            .iter()
            .filter(|source| source.crucible)
            .map(|source| source.lines.clone())
            .collect();
        for range in sources {
            self.remove_source(&range);
        }
    }

    pub(super) fn insert_mod(&mut self, text: String, implicit: bool) {
        let mut position = self.mod_position(implicit);
        if self.under_header(position) {
            // The header resets the flags and tags of the previous group.
            self.insert_line(position, NEUTRAL_HEADER.to_owned());
            position += 1;
        }
        self.insert_mod_at(position, text, implicit);
    }

    /// Inserts explicit modifier `lines` at the current text `position`, or else after the other
    /// modifiers.
    pub(super) fn insert_explicit_lines(
        &mut self,
        position: Option<usize>,
        lines: impl IntoIterator<Item = String>,
    ) {
        for (offset, text) in lines.into_iter().enumerate() {
            match position {
                Some(position) => self.insert_mod_at(position + offset, text, false),
                None => self.insert_mod(text, false),
            }
        }
    }

    fn insert_mod_at(&mut self, position: usize, text: String, implicit: bool) {
        let index = self.next_source_index;
        self.next_source_index += 1;
        self.lines.insert(
            position,
            TextLine {
                text,
                original_index: Some(index),
            },
        );
        self.sources.push(Source {
            lines: index..index + 1,
            kind: SourceKind::from_implicit(implicit),
            roll_id: None,
            active_explicit: !implicit,
            crucible: false,
        });
    }

    fn mod_position(&self, implicit: bool) -> usize {
        let target = self
            .sources
            .iter()
            .filter(|source| !implicit || source.implicit())
            .filter_map(|source| self.index_of_original(source.lines.end - 1))
            .max();
        if let Some(last) = target {
            return self.before_advanced_header(last + 1);
        }
        let position = self.first_mod().unwrap_or_else(|| {
            (self.identity.body..self.lines.len())
                .rfind(|&index| is_property(self.text_at(index)))
                .map_or(self.identity.body, |index| index + 1)
        });
        self.before_advanced_header(position)
    }

    fn before_advanced_header(&self, position: usize) -> usize {
        let mut start = position;
        for index in (self.identity.body..position).rev() {
            if !self.text_at(index).starts_with("{ ") {
                break;
            }
            start = index;
        }
        start
    }

    fn update_implicit_header(&mut self, count: usize) {
        let mut position = self
            .before_advanced_header(self.first_mod().unwrap_or_else(|| self.mod_position(true)));
        while position > self.identity.body && matches!(self.text_at(position - 1), "" | SEPARATOR)
        {
            position -= 1;
        }
        let existing = (self.identity.body..self.lines.len())
            .find(|&index| self.text_at(index).starts_with(IMPLICIT_HEADER));
        let text = format!("{IMPLICIT_HEADER} {count}");
        if let Some(existing) = existing.filter(|&index| index < position) {
            self.lines[existing].text = text;
        } else {
            if let Some(existing) = existing {
                self.lines.remove(existing);
                if existing < position {
                    position -= 1;
                }
            }
            self.insert_line(position, text);
        }
    }

    pub(super) fn finish(
        self,
        game: Game,
        raw: &RawItem,
        data: Option<&GameDataBundle>,
    ) -> RawItem {
        let mut updated = raw.clone();
        let separator = if raw.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        updated.text = self
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join(separator);
        if raw.text.ends_with('\n') {
            updated.text.push_str(separator);
        }
        if updated.text != raw.text && !raw.mod_ranges.is_empty() {
            self.remap_rolls(game, raw, &mut updated, data);
        }
        updated
    }

    fn remap_rolls(
        &self,
        game: Game,
        raw: &RawItem,
        updated: &mut RawItem,
        data: Option<&GameDataBundle>,
    ) {
        let reader = ItemReader::new(game, data);
        let (_, old_sources) = parsed_sources(raw, &reader);
        let (_, new_sources) = parsed_sources(updated, &reader);
        updated.mod_ranges.retain_mut(|range| {
            let Some(old) = old_sources
                .iter()
                .find(|source| source.roll_id == Some(range.id))
            else {
                return new_sources
                    .iter()
                    .all(|source| source.roll_id != Some(range.id));
            };
            let Some(position) = self.index_of_original(old.lines.start) else {
                return false;
            };
            let new = new_sources
                .iter()
                .find(|source| source.lines.start == position);
            let Some(id) = new.and_then(|source| source.roll_id) else {
                return false;
            };
            range.id = id;
            true
        });
    }
}

fn mod_at(lines: &[TextLine], source: &Source) -> Option<TaggedModLine> {
    if !source.editable() {
        return None;
    }
    let raw = lines.get(source.lines.start)?.text.trim();
    let mut line = tagged_mod_from_raw(raw, source);
    for extra in &lines[source.lines.start + 1..source.lines.end] {
        line.text.push(' ');
        line.text.push_str(extra.text.trim());
    }
    Some(line)
}
