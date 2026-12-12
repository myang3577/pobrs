//! Variant and mod roll metadata in the parser's saved item order.

use pob_core::build_xml::{ModRange, RawItem};
use pob_core::item::variant::{VariantOption, VariantSelection};
use serde::{Deserialize, Serialize};

use super::bases::ItemBases;
use super::parse::Parser;
use super::scan::has_range_pair;
use super::spec::CATALYST_LIST;
use super::store::Target;
use super::text::{non_blank_lines, sanitise_text};
use super::{DEFAULT_ITEM_AFFIX_QUALITY, ParsedItem};

/// Effective roll of an item modifier with a numeric range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollableModLine {
    /// One-based ID in `<ModRange>` order, including fixed and inactive lines in the count.
    pub line_id: usize,
    /// Parsed modifier text with numeric bounds intact.
    pub text: String,
    /// Effective roll position.
    pub range: f64,
    /// Whether a legacy `<ModRange>` supplied the effective roll.
    pub uses_legacy_mod_range: bool,
    /// Whether the roll came from a value written as `value(min-max)` in the item text.
    pub range_from_value: bool,
}

/// Variant selections and rollable modifiers of a parsed `PoE` 1 item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemControlMeta {
    /// Available primary variant options.
    pub variant_options: Vec<VariantOption>,
    /// Available versions. The selection is in `variant_selection`.
    pub version_options: Vec<VariantOption>,
    /// Effective primary selection after parsing XML attributes and item text.
    pub selected_variant: Option<u32>,
    /// Enabled alternate selections, from `Has Alt Variant` to `Has Alt Variant Five`.
    pub has_alt_variant: [bool; 5],
    /// Whether the same variant can be selected more than once.
    pub allow_duplicate_variants: bool,
    /// Effective alternate selections, in the same order as `has_alt_variant`.
    pub selected_variant_alt: [Option<u32>; 5],
    /// Version and group selections, including whether the item uses them.
    pub variant_selection: VariantSelection,
    /// Rollable modifiers that are active for the selection and not disabled, in saved ID order
    /// (`rangeLineList`).
    pub rollable_mods: Vec<RollableModLine>,
}

macro_rules! mod_range_lists {
    ($item:ident, $($borrow:tt)*) => {
        [
            $($borrow)* $item.buff_mods,
            $($borrow)* $item.enchants,
            $($borrow)* $item.scourge_mods,
            $($borrow)* $item.implicit_mods,
            $($borrow)* $item.explicit_mods,
            $($borrow)* $item.crucible_mods,
        ]
    };
}

impl ParsedItem {
    /// Applies legacy `<ModRange>` values in buff, enchant, scourge, implicit, explicit, crucible
    /// order (`ItemsTab:Load`). The parser does not generate enchant lines from the base.
    pub fn apply_mod_ranges(&mut self, ranges: &[ModRange]) {
        let mut lists = mod_range_lists!(self, &mut);
        // More entries than lines means the saved ids no longer match. Keep the text ranges.
        if ranges.len() > lists.iter().map(|lines| lines.len()).sum::<usize>() {
            return;
        }
        for range in ranges {
            self.mod_ranges.insert(range.id, range.range);
            let mut id = usize::try_from(range.id).unwrap_or(0);
            for list in &mut lists {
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

    /// Returns item control metadata with the effective variant selections and modifier rolls.
    #[must_use]
    pub fn control_meta(&self) -> ItemControlMeta {
        let rollable_mods = mod_range_lists!(self, &)
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, line)| {
                !line.tags.disabled
                    && self.mod_line_active(&line.tags)
                    && has_range_pair(&line.text)
            })
            .map(|(index, line)| {
                let line_id = index + 1;
                let tags = &line.tags;
                let has_legacy_range =
                    u32::try_from(line_id).is_ok_and(|id| self.mod_ranges.contains_key(&id));
                RollableModLine {
                    line_id,
                    text: line.text.clone(),
                    range: tags.range.unwrap_or(DEFAULT_ITEM_AFFIX_QUALITY),
                    uses_legacy_mod_range: has_legacy_range && !tags.range_from_value,
                    range_from_value: tags.range_from_value,
                }
            })
            .collect();
        ItemControlMeta {
            variant_options: VariantOption::list(&self.variant_list),
            version_options: VariantOption::list(&self.version_list),
            selected_variant: self.selected_variant,
            has_alt_variant: self.has_alt_variant,
            allow_duplicate_variants: self.allow_duplicate_variants,
            selected_variant_alt: self.selected_variant_alt,
            variant_selection: self.variant_selection.clone(),
            rollable_mods,
        }
    }
}

/// Position and section of a saved modifier line.
pub struct CraftModSource {
    /// Zero-based index in the raw item text.
    pub line: usize,
    /// Whether the implicit header counts the modifier.
    pub implicit: bool,
    /// One-based legacy roll ID.
    pub roll_id: u32,
    /// Whether the modifier is explicit and enabled for the selected variant.
    pub active_explicit: bool,
    /// Whether the line belongs to the Crucible tree.
    pub crucible: bool,
}

impl ParsedItem {
    /// The names of the supported catalysts in saved ID order.
    pub const CATALYST_NAMES: &'static [&'static str] = &CATALYST_LIST;

    /// Parses the item and locates saved modifier lines for text editing.
    #[must_use]
    pub fn craft_sources(raw: &RawItem, options: &ItemBases) -> (Self, Vec<CraftModSource>) {
        let mut parser = Parser::from_raw_item(raw, options);
        parser.mod_sources = Some(Vec::new());
        parser.run();
        let mut sources = parser.mod_sources.take().unwrap_or_default();
        let indexed: Vec<_> = raw
            .text
            .lines()
            .enumerate()
            .filter_map(|(index, line)| {
                (!non_blank_lines(&sanitise_text(line)).is_empty()).then_some(index)
            })
            .collect();
        sources.retain(|source| source.target != Target::Class);
        let advanced_copy = parser.has_headers;
        sources.sort_by_key(|source| {
            (
                source.target,
                if advanced_copy && source.target == Target::Explicit {
                    source.craft_group
                } else {
                    0
                },
            )
        });
        let first_id = u32::try_from(parser.item.buff_mods.len()).unwrap_or(0) + 1;
        let item = parser.finish();
        let mut explicit = item.explicit_mods.iter();
        let sources = sources
            .into_iter()
            .zip(first_id..)
            .filter_map(|(source, id)| {
                let implicit = matches!(
                    source.target,
                    Target::Enchant | Target::Implicit | Target::Scourge
                );
                let active_explicit = source.target == Target::Explicit
                    && explicit.next().is_some_and(|line| {
                        !line.tags.disabled && item.mod_line_active(&line.tags)
                    });
                Some(CraftModSource {
                    line: *indexed.get(source.line)?,
                    implicit,
                    roll_id: id,
                    active_explicit,
                    crucible: source.target == Target::Crucible,
                })
            })
            .collect();
        (item, sources)
    }
}
