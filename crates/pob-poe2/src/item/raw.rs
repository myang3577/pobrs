//! Items from build XML (`ItemsTab:Load`): variant attributes and `<ModRange>` elements.

use pob_core::build_xml::{ModRange, RawItem};

use super::parse::parse_item_seeded;
use super::{Item, ModLine};

impl Item {
    /// Parses a build XML item. The `variant` and `variantAlt*` attributes seed the selection,
    /// and `Selected Variant` lines in the text override them. `<ModRange>` values are applied
    /// like upstream.
    #[must_use]
    pub fn from_raw_item(raw: &RawItem) -> Self {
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
        let mut item = parse_item_seeded(&raw.text, seed);
        item.apply_mod_ranges(&raw.mod_ranges);
        item
    }

    /// Applies legacy `<ModRange>` values. Ids count the enchant, implicit, and explicit lines in
    /// that order. Rune lines are not counted, as upstream does.
    pub fn apply_mod_ranges(&mut self, ranges: &[ModRange]) {
        for range in ranges {
            let mut id = usize::try_from(range.id).unwrap_or(0);
            let lists: [&mut Vec<ModLine>; 3] = [
                &mut self.enchant_lines,
                &mut self.implicit_lines,
                &mut self.explicit_lines,
            ];
            for list in lists {
                if id >= 1 && id <= list.len() {
                    list[id - 1].range = Some(range.range);
                    break;
                }
                id = id.saturating_sub(list.len());
            }
        }
    }
}
