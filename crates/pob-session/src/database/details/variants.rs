//! The variant of an item that the card shows.

use pob_build::{BuildError, ItemReader, VariantSlot};
use pob_core::build_xml::RawItem;

use crate::views::items::card::matching_variant;
use crate::views::items::crafting::controls::variant_selectors;

/// Which variant of an item with variants the details show. The enchantments of a cluster jewel are
/// its variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariantChoice {
    /// The first one: the newest one of a unique item, or any enchantment. When only another one
    /// has the text of this search, that one.
    Found(String),
    /// The item text `raw` of a card with another variant of one selector.
    Selected {
        /// The item text.
        raw: String,
        /// The selector.
        slot: VariantSlot,
        /// The ID of the variant.
        variant: u32,
    },
}

/// `item` with its variant in the text, which the card reads.
fn with_selection_line(mut item: RawItem) -> RawItem {
    if let Some(variant) = item.variant
        && !item.text.contains("Selected Variant:")
    {
        let mut lines: Vec<&str> = item.text.lines().collect();
        let selection = format!("Selected Variant: {variant}");
        // The rarity, the name, and the base come first.
        lines.insert(lines.len().min(3), &selection);
        item.text = lines.join("\n");
    }
    item
}

/// The item with the text `raw` in the game data, at the variant of `choice`. `names` are the texts
/// that a search finds in each variant.
pub(super) fn chosen_item(
    reader: &ItemReader<'_>,
    raw: &str,
    names: &[&str],
    choice: &VariantChoice,
) -> Result<RawItem, BuildError> {
    let item = |text: &str| RawItem {
        text: text.to_owned(),
        ..RawItem::default()
    };
    let search = match choice {
        VariantChoice::Selected { raw, slot, variant } => {
            let item = reader.select_variant(&item(raw), *slot, *variant)?;
            return Ok(with_selection_line(item));
        }
        VariantChoice::Found(search) => search,
    };
    let mut item = item(raw);
    // A line can need a version and a variant.
    for _ in 0..2 {
        let selectors = variant_selectors(&reader.controls(&item));
        let Some((slot, variant)) = matching_variant(&item.text, names, &selectors, search) else {
            break;
        };
        item = with_selection_line(reader.select_variant(&item, slot, variant)?);
    }
    Ok(item)
}
