//! Variant and mod roll metadata in the parser's saved item order.

use pob_core::build_xml::ModRange;
use pob_core::item_variant::VariantSelection;

use super::Item;
use super::range::has_range;

/// A named item variant, with its saved selection ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantOption {
    /// ID in the relevant variant list, starting at 1.
    pub id: u32,
    /// Name from the item text.
    pub label: String,
}

/// Effective roll of an item modifier with a numeric range.
#[derive(Debug, Clone, PartialEq)]
pub struct RollableModLine {
    /// One-based ID in `<ModRange>` order, including fixed and inactive lines in the count.
    pub line_id: usize,
    /// Parsed modifier text with numeric bounds intact.
    pub text: String,
    /// Effective roll position.
    pub range: f64,
    /// Whether a legacy `<ModRange>` supplied the effective roll.
    pub uses_legacy_mod_range: bool,
}

/// Variant selections and rollable modifiers of a parsed `PoE` 2 item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemControlMeta {
    /// Available primary variant options.
    pub variant_options: Vec<VariantOption>,
    /// Effective primary selection after parsing XML attributes and item text.
    pub selected_variant: Option<u32>,
    /// Available base variant options.
    pub base_variant_options: Vec<VariantOption>,
    /// Effective base variant selection, independent of the primary selection.
    pub selected_base: Option<u32>,
    /// Version and group selections, including whether the item uses them.
    pub variant_selection: VariantSelection,
    /// Enabled alternate selections, from `Has Alt Variant` to `Has Alt Variant Five`.
    pub has_alt_variant: [bool; 5],
    /// Effective alternate selections, in the same order as `has_alt_variant`.
    pub selected_variant_alt: [Option<u32>; 5],
    /// Rollable modifiers in saved ID order.
    pub rollable_mods: Vec<RollableModLine>,
}

macro_rules! mod_range_lists {
    ($item:ident, $($borrow:tt)*) => {
        [
            $($borrow)* $item.enchant_lines,
            $($borrow)* $item.implicit_lines,
            $($borrow)* $item.explicit_lines,
        ]
    };
}

impl Item {
    /// Applies legacy `<ModRange>` values. IDs count enchant, implicit, and explicit lines
    /// in that order. Rune and bonded lines have no saved roll IDs.
    pub fn apply_mod_ranges(&mut self, ranges: &[ModRange]) {
        let mut lists = mod_range_lists!(self, &mut);
        for range in ranges {
            let Ok(id) = usize::try_from(range.id) else {
                continue;
            };
            if let Some(index) = id.checked_sub(1)
                && let Some(line) = lists.iter_mut().flat_map(|list| list.iter_mut()).nth(index)
            {
                line.range = Some(range.range);
                line.uses_legacy_mod_range = true;
            }
        }
    }

    /// Returns item control metadata with the effective variant selections and modifier rolls.
    #[must_use]
    pub fn control_meta(&self) -> ItemControlMeta {
        let rollable_mods = (1..)
            .zip(mod_range_lists!(self, &).into_iter().flatten())
            .filter(|(_, line)| has_range(&line.line))
            .map(|(line_id, line)| RollableModLine {
                line_id,
                text: line.line.clone(),
                range: line.effective_range(),
                uses_legacy_mod_range: line.uses_legacy_mod_range,
            })
            .collect();
        ItemControlMeta {
            variant_options: variant_options(&self.variants),
            selected_variant: self.selected_variant,
            base_variant_options: variant_options(&self.base_variants),
            selected_base: self.selected_base,
            variant_selection: self.variant_selection.clone(),
            has_alt_variant: self.has_alt_variant,
            selected_variant_alt: self.selected_variant_alt,
            rollable_mods,
        }
    }
}

fn variant_options(labels: &[String]) -> Vec<VariantOption> {
    (1..)
        .zip(labels)
        .map(|(id, label)| VariantOption {
            id,
            label: label.clone(),
        })
        .collect()
}
