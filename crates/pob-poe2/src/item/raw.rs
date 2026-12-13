//! Items from build XML (`ItemsTab:Load`): variant attributes and `<ModRange>` elements.

use std::ops::Range;

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;

use super::Item;
use super::parse::{ModSection, parse_item_seeded, parse_with_sources};

/// Source text of one parsed modifier.
pub struct CraftModSource {
    /// Span of zero-based text lines.
    pub lines: Range<usize>,
    /// Whether the line counts towards the implicit header.
    pub implicit: bool,
    /// One-based legacy roll ID. Rune modifiers have no saved roll.
    pub roll_id: Option<u32>,
}

impl Item {
    /// Parses a build XML item. The `variant` and `variantAlt*` attributes seed the selection,
    /// and `Selected Variant` lines in the text override them. `<ModRange>` values are applied
    /// like upstream. With game data, the base implicits of in-game text are implicits (see
    /// [`super::parse_item_with_data`]).
    #[must_use]
    pub fn from_raw_item(raw: &RawItem, data: Option<&GameDataBundle>) -> Self {
        let mut item = Self::parse_raw_item(raw, data);
        item.apply_mod_ranges(&raw.mod_ranges);
        item
    }

    pub(crate) fn parse_raw_item(raw: &RawItem, data: Option<&GameDataBundle>) -> Self {
        parse_item_seeded(&raw.text, Self::variant_seed(raw), data)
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
    ) -> (Self, Vec<CraftModSource>) {
        let mut sources = Vec::new();
        let parsed =
            parse_with_sources(&raw.text, Self::variant_seed(raw), Some(&mut sources), data);
        let indexed: Vec<_> = raw
            .text
            .lines()
            .enumerate()
            .filter_map(|(index, line)| (!line.trim().is_empty()).then_some(index))
            .collect();
        sources.sort_by_key(|source| source.section);
        let positions = sources
            .into_iter()
            .zip(1..)
            .filter_map(|(source, id)| {
                let start = *indexed.get(source.lines.start)?;
                let end = *indexed.get(source.lines.end - 1)? + 1;
                let roll = (source.section != ModSection::Rune).then_some(id);
                Some(CraftModSource {
                    lines: start..end,
                    implicit: source.section != ModSection::Explicit,
                    roll_id: roll,
                })
            })
            .collect();
        (parsed, positions)
    }
}
