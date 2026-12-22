//! Variant and mod roll metadata in the parser's saved item order.

use pob_core::build_xml::ModRange;
use pob_core::item::variant::{VariantOption, VariantSelection};

use super::range::has_range;
use super::{Item, ItemState, LineFlag, ModLine};
use crate::mod_parser::ModParser;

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
    /// Available versions. The selection is in `variant_selection`.
    pub version_options: Vec<VariantOption>,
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
    /// Rollable modifiers that are active for the selection and not disabled, in saved ID order
    /// (`rangeLineList`).
    pub rollable_mods: Vec<RollableModLine>,
}

macro_rules! mod_range_lists {
    ($item:ident, $($borrow:tt)*) => {
        [
            $($borrow)* $item.enchant_lines,
            $($borrow)* $item.rune_lines,
            $($borrow)* $item.implicit_lines,
            $($borrow)* $item.explicit_lines,
        ]
    };
}

impl Item {
    pub(super) fn saved_mod_lines(&self) -> impl Iterator<Item = &ModLine> {
        mod_range_lists!(self, &).into_iter().flatten()
    }

    /// Applies legacy `<ModRange>` values in enchant, rune, implicit, and explicit order.
    pub fn apply_mod_ranges(&mut self, ranges: &[ModRange], parser: &ModParser) {
        let mut lists = mod_range_lists!(self, &mut);
        for range in ranges {
            self.mod_ranges.insert(range.id, range.range);
            let Ok(id) = usize::try_from(range.id) else {
                continue;
            };
            if let Some(index) = id.checked_sub(1)
                && let Some(line) = lists.iter_mut().flat_map(|list| list.iter_mut()).nth(index)
            {
                line.range = Some(range.range);
            }
        }
        self.infer_socket_count(parser);
    }

    /// Returns item control metadata with the effective variant selections and modifier rolls.
    #[must_use]
    pub fn control_meta(&self) -> ItemControlMeta {
        let crafted = self.is(ItemState::Crafted);
        let explicit_start =
            self.enchant_lines.len() + self.rune_lines.len() + self.implicit_lines.len();
        let rollable_mods = (1..)
            .zip(self.saved_mod_lines())
            .filter(|(line_id, line)| {
                let is_affix_line =
                    crafted && *line_id > explicit_start && !line.has(LineFlag::Custom);
                !is_affix_line
                    && !line.has(LineFlag::Disabled)
                    && self.is_line_active(line)
                    && has_range(&line.line)
            })
            .map(|(line_id, line)| RollableModLine {
                line_id,
                text: line.line.clone(),
                range: line.effective_range(),
                uses_legacy_mod_range: u32::try_from(line_id)
                    .is_ok_and(|id| self.mod_ranges.contains_key(&id)),
            })
            .collect();
        ItemControlMeta {
            variant_options: VariantOption::list(&self.variants),
            version_options: VariantOption::list(&self.versions),
            selected_variant: self.selected_variant,
            base_variant_options: VariantOption::list(&self.base_variants),
            selected_base: self.selected_base,
            variant_selection: self.variant_selection.clone(),
            has_alt_variant: self.has_alt_variant,
            selected_variant_alt: self.selected_variant_alt,
            rollable_mods,
        }
    }
}
