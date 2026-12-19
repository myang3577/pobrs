//! Variant, version, and variant group selection (`CheckModLineVariant` and friends).
//!
//! The group tables and their normalization live in [`pob_core::item::variant`].

use super::types::{ItemModTags, ParsedItem};

impl ParsedItem {
    /// Returns true when the mod line applies to the selected variant and version
    /// (`CheckModLineVariant`).
    #[must_use]
    pub fn mod_line_active(&self, tags: &ItemModTags) -> bool {
        let selection = &self.variant_selection;
        if selection.uses_variant_groups {
            return self.group_line_active(tags);
        }
        let Some(variants) = &tags.variant else {
            return true;
        };
        let selected = std::iter::once(self.selected_variant)
            .chain(
                self.selected_variant_alt
                    .iter()
                    .zip(self.has_alt_variant)
                    .map(|(variant, has)| has.then_some(*variant).flatten()),
            )
            .flatten();
        // The primary variant always counts. Alternates only count when enabled.
        let mut selected = selected;
        selected.any(|id| variants.contains(&id))
    }

    fn group_line_active(&self, tags: &ItemModTags) -> bool {
        self.variant_selection
            .line_active(
                tags.version.as_deref(),
                tags.group.as_deref(),
                tags.variant.as_deref(),
            )
            .unwrap_or_else(|| tags.variant.is_none())
    }

    /// Counts how many selected variants match the line (`GetModLineVariantCount`). Duplicate
    /// selections count more than once when `allow_duplicate_variants` is set.
    #[must_use]
    pub fn mod_line_variant_count(&self, tags: &ItemModTags) -> usize {
        let Some(variants) = tags
            .variant
            .as_ref()
            .filter(|_| self.allow_duplicate_variants)
        else {
            return usize::from(self.mod_line_active(tags));
        };
        let primary = self.selected_variant.is_some_and(|v| variants.contains(&v));
        let alts = self
            .selected_variant_alt
            .iter()
            .zip(self.has_alt_variant)
            .filter(|(variant, has)| *has && variant.is_some_and(|v| variants.contains(&v)))
            .count();
        usize::from(primary) + alts
    }

    /// Records a `{variant}`/`{version}`/`{group}` line in the group table.
    pub(super) fn record_variant_groups(&mut self, tags: &ItemModTags) {
        let (Some(groups), Some(variants)) = (&tags.group, &tags.variant) else {
            return;
        };
        let counts = (self.variant_list.len(), self.version_list.len());
        self.variant_selection
            .record_line(groups, variants, tags.version.as_deref(), counts);
    }

    /// Variant ids selectable for a group (`GetVariantGroupOptions`).
    #[must_use]
    pub fn variant_group_options(&self, group: u32, exclude_selected: bool) -> Vec<u32> {
        self.variant_selection
            .group_options(group, exclude_selected, self.variant_list.len())
    }

    /// Clamps version and group selections to valid values (`NormaliseVariantSelections`).
    pub(super) fn normalize_variant_selections(&mut self) {
        let counts = (self.variant_list.len(), self.version_list.len());
        self.variant_selection.normalize(counts.0, counts.1);
    }
}
