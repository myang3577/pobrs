//! Items from build XML (`ItemsTab:Load`): variant attributes and `<ModRange>` elements.

use pob_core::build_xml::RawItem;

use super::Item;
use super::parse::parse_item_seeded;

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
}
