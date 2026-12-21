//! Items from build XML (`ItemsTab:Load`): variant attributes and `<ModRange>` elements.

use std::collections::BTreeMap;
use std::ops::Range;

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;

use super::Item;
use super::parse::{ModSection, parse_item_seeded, parse_with_sources};
use crate::mod_parser::ModParser;

/// Source text of one parsed modifier.
pub struct CraftModSource {
    /// Span of zero-based text lines.
    pub lines: Range<usize>,
    /// Whether the line counts towards the implicit header.
    pub implicit: bool,
    /// Whether the modifier belongs to a socketed augment.
    pub rune: bool,
    /// One-based legacy roll ID.
    pub roll_id: Option<u32>,
}

impl Item {
    /// Parses a build XML item. The `variant` and `variantAlt*` attributes seed the selection,
    /// and `Selected Variant` lines in the text override them. `<ModRange>` values are applied
    /// like upstream. With game data, the base implicits of in-game text are implicits (see
    /// [`super::parse_item_with_data`]).
    #[must_use]
    pub fn from_raw_item(
        raw: &RawItem,
        data: Option<&GameDataBundle>,
        mod_parser: &ModParser,
    ) -> Self {
        let mut item = parse_item_seeded(&raw.text, Self::variant_seed(raw), data, mod_parser);
        item.load_saved_rolls(raw, data, mod_parser);
        item
    }

    fn load_saved_rolls(
        &mut self,
        raw: &RawItem,
        data: Option<&GameDataBundle>,
        mod_parser: &ModParser,
    ) {
        if raw.mod_ranges.is_empty() {
            return;
        }
        crate::calc::prepare_saved_rune_lines(self, data);
        if let Some(data) = data {
            self.sort_explicit_mods(&raw.text, data);
        }
        self.apply_mod_ranges(&raw.mod_ranges, mod_parser);
    }

    fn variant_seed(raw: &RawItem) -> Self {
        let mut seed = Self {
            selected_variant: raw.variant,
            ..Self::default()
        };
        let alts = [
            raw.variant_alt,
            raw.variant_alt2,
            raw.variant_alt3,
            raw.variant_alt4,
            raw.variant_alt5,
        ];
        for (i, alt) in alts.into_iter().enumerate() {
            seed.has_alt_variant[i] = alt.is_some();
            seed.selected_variant_alt[i] = alt;
        }
        seed
    }

    /// Parses the item and locates its modifier lines for text editing.
    #[must_use]
    pub fn craft_sources(
        raw: &RawItem,
        data: Option<&GameDataBundle>,
        mod_parser: &ModParser,
    ) -> (Self, Vec<CraftModSource>) {
        let mut sources = Vec::new();
        let mut parsed = parse_with_sources(
            &raw.text,
            Self::variant_seed(raw),
            Some(&mut sources),
            data,
            mod_parser,
        );
        parsed.load_saved_rolls(raw, data, mod_parser);
        let roll_ids: BTreeMap<_, _> = (1..)
            .zip(parsed.saved_mod_lines())
            .filter_map(|(id, line)| Some((line.source?, id)))
            .collect();
        let indexed: Vec<_> = raw
            .text
            .lines()
            .enumerate()
            .filter_map(|(index, line)| (!line.trim().is_empty()).then_some(index))
            .collect();
        sources.sort_by_key(|source| source.section);
        let positions = sources
            .into_iter()
            .filter_map(|source| {
                let start = *indexed.get(source.lines.start)?;
                let end = *indexed.get(source.lines.end - 1)? + 1;
                Some(CraftModSource {
                    lines: start..end,
                    implicit: source.section != ModSection::Explicit,
                    rune: source.section == ModSection::Rune,
                    roll_id: roll_ids.get(&start).copied(),
                })
            })
            .collect();
        (parsed, positions)
    }
}
