//! Item text parser. Port of `ItemClass:ParseRaw` from `Item.lua`.
//!
//! Not ported because they need generated data or the mod parser: affix tables for advanced copy
//! headers, `modLib.parseMod` (multi-line combining), modifier magnitude scaling, foulborn
//! mutation tables, flask and tincture buff lines, talisman base enchants, and cluster jewel data.

use pob_core::build_xml::RawItem;

use super::bases::{ItemBase, ItemBases};
use super::modline::{
    Header, extract_brace_tags, extract_rolled_ranges, header_line_prefix, parse_header,
    strip_fixed_base_values, strip_flag_suffixes,
};
use super::scan::has_range_pair;
use super::text::{non_blank_lines, sanitise_text};
use super::tools::DEFAULT_ITEM_AFFIX_QUALITY;
use super::types::{ItemInfluence, ItemModLine, ItemModTags, ItemRarity, ParsedItem};

/// Options for [`ParsedItem::parse_with`].
#[derive(Debug, Clone, Default)]
pub struct ParseOptions {
    /// Rarity given by the caller. When set, the text is read as in-game text.
    pub rarity: Option<ItemRarity>,
    /// Item base table. When empty, the first non-property line after the name is the base.
    pub bases: ItemBases,
    /// Normalise quality twice, as `Main.lua` does for pasted items.
    pub high_quality: bool,
}

/// Where the parser expects the next group of mod lines (`gameModeStage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    FindImplicit,
    Implicit,
    FindExplicit,
    Explicit,
    Done,
}

/// Parser state for one item text.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream parser state"
)]
pub(super) struct Parser<'a> {
    pub(super) options: &'a ParseOptions,
    pub(super) item: ParsedItem,
    pub(super) lines: Vec<String>,
    pub(super) pos: usize,
    pub(super) game_mode: bool,
    pub(super) stage: Stage,
    pub(super) check_section: bool,
    pub(super) found_explicit: bool,
    pub(super) found_implicit: bool,
    pub(super) line_prefix: String,
    pub(super) line_postfix: String,
    pub(super) implicit_lines: usize,
    pub(super) has_headers: bool,
    pub(super) imported_level_req: Option<u32>,
    pub(super) base: Option<ItemBase>,
    pub(super) heuristic_base_done: bool,
}

impl ParsedItem {
    /// Parses item text with default options (no base table).
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        Self::parse_with(raw, &ParseOptions::default())
    }

    /// Parses item text (`Item:ParseRaw`).
    #[must_use]
    pub fn parse_with(raw: &str, options: &ParseOptions) -> Self {
        let mut parser = Parser::new(raw, options, ParsedItem::default());
        parser.run();
        parser.finish()
    }

    /// Parses a build XML item, seeding variants from its attributes and applying `ModRange`
    /// values like `ItemsTab:Load`.
    #[must_use]
    pub fn from_raw_item(raw: &RawItem, options: &ParseOptions) -> Self {
        let mut seed = ParsedItem {
            selected_variant: raw.variant,
            ..ParsedItem::default()
        };
        let alts = [
            raw.variant_alt,
            raw.variant_alt2,
            raw.variant_alt3,
            raw.variant_alt4,
            raw.variant_alt5,
        ];
        for (i, alt) in alts.iter().enumerate() {
            seed.has_alt_variant[i] = alt.is_some();
            seed.selected_variant_alt[i] = *alt;
        }
        let mut parser = Parser::new(&raw.text, options, seed);
        parser.run();
        let mut item = parser.finish();
        item.apply_mod_ranges(&raw.mod_ranges);
        item
    }

    /// Applies legacy `<ModRange>` values. IDs count mod lines in enchant, scourge, implicit,
    /// explicit, crucible order.
    pub fn apply_mod_ranges(&mut self, ranges: &[pob_core::build_xml::ModRange]) {
        let total: usize = [
            &self.enchants,
            &self.scourge_mods,
            &self.implicit_mods,
            &self.explicit_mods,
            &self.crucible_mods,
        ]
        .iter()
        .map(|list| list.len())
        .sum();
        // More entries than lines means the saved ids no longer match. Keep the text ranges.
        if ranges.len() > total {
            return;
        }
        for range in ranges {
            self.mod_ranges.insert(range.id, range.range);
            let mut id = usize::try_from(range.id).unwrap_or(0);
            let lists = [
                &mut self.enchants,
                &mut self.scourge_mods,
                &mut self.implicit_mods,
                &mut self.explicit_mods,
                &mut self.crucible_mods,
            ];
            for list in lists {
                if id >= 1 && id <= list.len() {
                    let tags = &mut list[id - 1].tags;
                    if !tags.range_from_value {
                        tags.range = Some(range.range);
                    }
                    break;
                }
                id = id.saturating_sub(list.len());
            }
        }
    }
}

impl<'a> Parser<'a> {
    fn new(raw: &str, options: &'a ParseOptions, mut item: ParsedItem) -> Self {
        item.rarity = options.rarity.unwrap_or(ItemRarity::Unique);
        let lines = non_blank_lines(&sanitise_text(raw));
        Self {
            options,
            item,
            lines,
            pos: 0,
            game_mode: options.rarity.is_some(),
            stage: Stage::FindImplicit,
            check_section: false,
            found_explicit: false,
            found_implicit: false,
            line_prefix: String::new(),
            line_postfix: String::new(),
            implicit_lines: 0,
            has_headers: false,
            imported_level_req: None,
            base: None,
            heuristic_base_done: false,
        }
    }

    fn run(&mut self) {
        self.read_preamble();
        while self.pos < self.lines.len() {
            self.step();
            self.pos += 1;
        }
    }

    /// Reads `Item Class`, `Rarity`, and the name line.
    fn read_preamble(&mut self) {
        let mut l = 0;
        if let Some(class) = self
            .lines
            .get(l)
            .and_then(|s| s.strip_prefix("Item Class:"))
        {
            self.item.item_class = Some(class.trim().to_owned());
            l += 1;
        }
        let rarity_name = self.lines.get(l).and_then(|s| {
            let word = s.strip_prefix("Rarity: ")?;
            let len = word.bytes().take_while(u8::is_ascii_alphabetic).count();
            (len > 0).then(|| word[..len].to_owned())
        });
        if let Some(name) = rarity_name {
            self.game_mode = true;
            if let Some(rarity) = ItemRarity::from_name(&name) {
                self.item.rarity = rarity;
            }
            if self.item.rarity.is_unique() {
                self.detect_relic();
            }
            l += 1;
        }
        if self.lines.get(l).is_some() {
            if self.lines[l] == "--------" {
                l += 1;
            }
            let Some(name) = self.lines.get(l).cloned() else {
                self.pos = l;
                return;
            };
            self.item.name = name;
            let unidentified = self.lines.iter().any(|line| line == "Unidentified");
            if !(self.item.rarity.name_is_base() || unidentified) {
                l += 1;
            }
        }
        self.pos = l;
    }

    fn detect_relic(&mut self) {
        if let Some(line) = self.lines.iter().find(|l| l.contains("Foil Unique")) {
            self.item.rarity = ItemRarity::Relic;
            self.item.foil_type = Some(foil_type(line));
        }
    }

    fn step(&mut self) {
        let line = self.lines[self.pos].clone();
        if line == "Veiled Prefix" || line == "Veiled Suffix" {
            self.item.veiled = true;
        }
        if self.handle_keyword_line(&line) {
            return;
        }
        if line.starts_with("{ ") {
            self.handle_header(&line);
            return;
        }
        self.handle_content_line(&line);
    }

    /// Handles section separators, flags, influences, and reminder text.
    fn handle_keyword_line(&mut self, line: &str) -> bool {
        match line {
            "--------" => {
                self.line_prefix.clear();
                self.line_postfix.clear();
                self.check_section = true;
            }
            "Split" => self.item.split = true,
            "Mirrored" => self.item.mirrored = true,
            "Corrupted" => self.item.corrupted = true,
            "Requirements:" => {}
            _ if line.contains("Foil Unique") => self.item.foil_type = Some(foil_type(line)),
            _ => {
                if let Some(influence) = ItemInfluence::from_item_line(line) {
                    self.add_influence(influence);
                } else if is_reminder_start(line) {
                    self.skip_reminder();
                } else {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn add_influence(&mut self, influence: ItemInfluence) {
        if !self.item.influences.contains(&influence) {
            self.item.influences.push(influence);
        }
    }

    /// Skips reminder text until a line ends with `)`.
    fn skip_reminder(&mut self) {
        while self.pos < self.lines.len() && !self.lines[self.pos].ends_with(')') {
            self.pos += 1;
        }
    }

    fn handle_header(&mut self, line: &str) {
        self.item.advanced_copy = true;
        self.has_headers = true;
        self.line_prefix.clear();
        self.line_postfix.clear();
        self.item.crafted = true;
        let Some(header) = parse_header(line) else {
            return;
        };
        if has_named_modifier(&header) {
            // Matching the affix table needs generated data. The line stays a plain mod line.
        } else if header.full_mod_name.contains("Enhancement") {
            " (enchant)".clone_into(&mut self.line_postfix);
        }
        self.line_prefix = header_line_prefix(&header);
    }

    /// Handles one non-keyword line: property spec or modifier text.
    fn handle_content_line(&mut self, raw_line: &str) {
        let line = format!("{}{raw_line}{}", self.line_prefix, self.line_postfix);
        if self.check_section {
            self.advance_section(&line);
        }
        let spec = split_spec(&line);
        if let Some((name, value)) = &spec {
            self.handle_spec(name, value);
        }
        if line == "Prefixes:" {
            self.found_explicit = true;
            self.stage = Stage::Explicit;
        }
        if spec.is_none() || self.found_explicit || self.found_implicit {
            self.handle_mod_line(&line);
        }
    }

    /// Updates the stage at the first line after a separator.
    fn advance_section(&mut self, line: &str) {
        match self.stage {
            Stage::Implicit => {
                if self.found_implicit {
                    self.stage = Stage::Explicit;
                    self.found_explicit = true;
                } else {
                    self.stage = Stage::FindExplicit;
                }
            }
            Stage::Explicit => self.stage = Stage::Done,
            Stage::FindImplicit
                if self.item.item_level.is_some()
                    && !line.contains(" (implicit)")
                    && !line.contains(" (enchant)")
                    && !line.contains("Talisman Tier") =>
            {
                self.stage = Stage::Explicit;
                self.found_explicit = true;
            }
            _ => {}
        }
        self.check_section = false;
    }

    fn handle_mod_line(&mut self, line: &str) {
        let mut tags = ItemModTags::default();
        let (text, effects) = extract_brace_tags(line, &mut tags);
        self.item.advanced_copy |= effects.advanced_copy;
        self.item.variant_selection.uses_variant_groups |= effects.uses_variant_groups;
        self.item.record_variant_groups(&tags);
        let mut text = strip_flag_suffixes(&text, &mut tags);
        if tags.enchant {
            tags.crafted = true;
            tags.implicit = true;
        }
        if has_range_pair(&text) {
            self.item.advanced_copy = true;
        }
        if self.try_base_line(&text, &tags) {
            return;
        }
        if tags.implicit {
            self.found_implicit = true;
            self.stage = Stage::Implicit;
        }
        let mut scalar = 1.0;
        if let Some(stripped) = text.strip_suffix(" - Unscalable Value") {
            text = stripped.to_owned();
            tags.unscalable = true;
        } else {
            scalar = self.catalyst_scalar(&tags);
        }
        let text = strip_fixed_base_values(&text);
        let text = extract_rolled_ranges(&text, &mut tags);
        self.apply_text_flags(&tags, &text);
        tags.value_scalar = Some(scalar);
        tags.range = tags.range.or(Some(DEFAULT_ITEM_AFFIX_QUALITY));
        self.store_mod_line(line, text, tags);
    }

    fn store_mod_line(&mut self, raw: &str, text: String, tags: ItemModTags) {
        let target = self.target_list(&tags, &text);
        let modline = ItemModLine {
            raw: raw.to_owned(),
            text,
            tags,
        };
        match target {
            Target::Enchant => self.item.enchants.push(modline),
            Target::Scourge => self.item.scourge_mods.push(modline),
            Target::Class => self.item.class_requirement_mods.push(modline),
            Target::Implicit => self.item.implicit_mods.push(modline),
            Target::Crucible => self.item.crucible_mods.push(modline),
            Target::Explicit => self.item.explicit_mods.push(modline),
        }
        if !self.game_mode {
            self.found_explicit = true;
            return;
        }
        match self.stage {
            Stage::FindImplicit => self.stage = Stage::Implicit,
            Stage::FindExplicit => {
                self.found_explicit = true;
                self.stage = Stage::Explicit;
            }
            Stage::Explicit => self.found_explicit = true,
            Stage::Implicit | Stage::Done => {}
        }
    }

    fn target_list(&self, tags: &ItemModTags, text: &str) -> Target {
        let item = &self.item;
        let placed = item.enchants.len() + item.implicit_mods.len();
        if tags.enchant || (tags.crafted && placed < self.implicit_lines) {
            Target::Enchant
        } else if tags.scourge {
            Target::Scourge
        } else if text.contains("Requires Class") {
            Target::Class
        } else if tags.implicit
            || (!tags.crafted && placed + item.scourge_mods.len() < self.implicit_lines)
        {
            Target::Implicit
        } else if tags.crucible {
            Target::Crucible
        } else {
            Target::Explicit
        }
    }
}

/// The list a mod line goes to.
enum Target {
    Enchant,
    Scourge,
    Class,
    Implicit,
    Crucible,
    Explicit,
}

/// Returns the foil type from `Foil Unique (Verdant)`. Defaults to `Rainbow`.
fn foil_type(line: &str) -> String {
    line.split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or_else(|| "Rainbow".to_owned(), |(inner, _)| inner.to_owned())
}

/// `^%(%a+` or `^%(%d+%%? of `.
fn is_reminder_start(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('(') else {
        return false;
    };
    if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return true;
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let after = rest[digits..].strip_prefix('%').unwrap_or(&rest[digits..]);
    digits > 0 && after.starts_with(" of ")
}

/// True when the header names a modifier: `Modifier "Name"` with a non-empty name.
fn has_named_modifier(header: &Header) -> bool {
    let name = &header.full_mod_name;
    let Some(start) = name.rfind("Modifier \"") else {
        return false;
    };
    let rest = &name[start + "Modifier \"".len()..];
    rest.rfind('"').is_some_and(|end| end > 0)
}

/// Splits `Name: value` property lines (`^([%a %(%)]+:?): (.+)$` or `^(Requires %a+) (.+)$`).
pub(super) fn split_spec(line: &str) -> Option<(String, String)> {
    let name_len = line
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic() || matches!(b, b' ' | b'(' | b')'))
        .count();
    if name_len > 0 {
        let rest = &line[name_len..];
        if let Some(value) = rest.strip_prefix(":: ").filter(|v| !v.is_empty()) {
            return Some((format!("{}:", &line[..name_len]), value.to_owned()));
        }
        if let Some(value) = rest.strip_prefix(": ").filter(|v| !v.is_empty()) {
            return Some((line[..name_len].to_owned(), value.to_owned()));
        }
    }
    let rest = line.strip_prefix("Requires ")?;
    let word = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let value = rest[word..]
        .strip_prefix(' ')
        .filter(|v| word > 0 && !v.is_empty())?;
    Some((format!("Requires {}", &rest[..word]), value.to_owned()))
}
