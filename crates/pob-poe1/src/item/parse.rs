//! Item text parser. Port of `ItemClass:ParseRaw` from `Item.lua`.
//!
//! Not ported because they need generated data: affix tables for advanced copy headers,
//! multi-line mod combining, modifier magnitude scaling, foulborn mutation tables, tincture buff
//! lines, talisman base enchants, and cluster jewel data.

use pob_core::build_xml::RawItem;

use crate::mod_parser::ModParser;

use super::bases::{ItemBase, ItemBases};
use super::modline::{
    Header, extract_brace_tags, extract_rolled_ranges, header_line_prefix, parse_header,
    strip_fixed_base_values, strip_flag_suffixes,
};
use super::scan::has_range_pair;
use super::store::ModSource;
use super::text::{line_numbers, non_blank_lines, sanitize_text, spec_to_u32};
use super::tools::DEFAULT_ITEM_AFFIX_QUALITY;
use super::types::{ItemInfluence, ItemModTags, ItemRarity, ParsedItem};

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
    pub(super) options: &'a ItemBases,
    pub(super) rules: &'a ModParser,
    pub(super) item: ParsedItem,
    pub(super) lines: Vec<String>,
    /// Index in the item text of each entry of `lines`.
    pub(super) line_numbers: Vec<usize>,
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
    /// Flask buff lines of the base. The item text repeats each one once, and it is skipped.
    pub(super) pending_buff_lines: Vec<String>,
    pub(super) mod_sources: Option<Vec<ModSource>>,
}

impl ParsedItem {
    /// Parses item text with default options (no base table).
    #[must_use]
    pub fn parse(raw: &str, mod_parser: &ModParser) -> Self {
        Self::parse_with(raw, &ItemBases::default(), mod_parser)
    }

    /// Parses item text (`Item:ParseRaw`).
    #[must_use]
    pub fn parse_with(raw: &str, options: &ItemBases, mod_parser: &ModParser) -> Self {
        let mut parser = Parser::new(raw, options, mod_parser, ParsedItem::default());
        parser.run();
        parser.finish()
    }

    /// Parses a build XML item, seeding variants from its attributes and applying `ModRange`
    /// values like `ItemsTab:Load`.
    #[must_use]
    pub fn from_raw_item(raw: &RawItem, options: &ItemBases, mod_parser: &ModParser) -> Self {
        let mut parser = Parser::from_raw_item(raw, options, mod_parser);
        parser.run();
        let mut item = parser.finish();
        item.apply_mod_ranges(&raw.mod_ranges);
        item
    }
}

impl<'a> Parser<'a> {
    pub(super) fn from_raw_item(
        raw: &RawItem,
        options: &'a ItemBases,
        mod_parser: &'a ModParser,
    ) -> Self {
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
        Self::new(&raw.text, options, mod_parser, seed)
    }

    fn new(
        raw: &str,
        options: &'a ItemBases,
        mod_parser: &'a ModParser,
        mut item: ParsedItem,
    ) -> Self {
        item.rarity = ItemRarity::Unique;
        item.mod_scalability = options.mod_scalability.clone();
        let lines = non_blank_lines(&sanitize_text(raw));
        // Upstream writes the selection before the base lines. The unique texts have it after them.
        if let Some(variant) = lines
            .iter()
            .find_map(|line| spec_to_u32(line.strip_prefix("Selected Variant:")?.trim()))
        {
            item.selected_variant = Some(variant);
        }
        Self {
            options,
            rules: mod_parser,
            item,
            lines,
            line_numbers: line_numbers(raw),
            pos: 0,
            game_mode: false,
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
            pending_buff_lines: Vec::new(),
            mod_sources: None,
        }
    }

    pub(super) fn run(&mut self) {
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
        if let Some(i) = self.pending_buff_lines.iter().position(|b| *b == line) {
            self.pending_buff_lines.remove(i);
            return;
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
            // `Unidentified` is an item state line, not modifier text.
            "Requirements:" | "Unidentified" => {}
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
        let mut is_implicit_count = false;
        if let Some((name, value)) = &spec {
            self.handle_spec(name, value);
            is_implicit_count = name == "Implicit\u{73}";
        }
        if line == "Prefixes:" {
            self.found_explicit = true;
            self.stage = Stage::Explicit;
        }
        if !is_implicit_count && (spec.is_none() || self.found_explicit || self.found_implicit) {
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
            Stage::Explicit => {
                if self.found_explicit {
                    self.stage = Stage::Done;
                } else {
                    self.found_explicit = true;
                }
            }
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
    if let Some((name, value)) = line.split_once(':')
        && !value.trim().is_empty()
        && ["Has Alt Variant", "Alt Variant", "Selected Alt Variant"]
            .into_iter()
            .any(|prefix| super::spec::alt_variant_slot(name, prefix).is_some())
    {
        return Some((name.to_owned(), value.trim().to_owned()));
    }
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
