//! Variant, version, base variant, and variant group selection (`CheckModLineVariant`).
//!
//! The group tables live in [`pob_core::item::variant`].

use super::{Item, ModLine};

impl Item {
    /// Returns `true` when the item uses `Version:` lines or `{group:}` tags
    /// (`UsesVersionedOrGroupedVariants`).
    #[must_use]
    pub fn uses_versioned_or_grouped_variants(&self) -> bool {
        self.variant_selection.uses_variant_groups
    }

    /// Returns `true` when the item defines `{group:}` variant groups (`HasVariantGroups`).
    #[must_use]
    pub fn has_variant_groups(&self) -> bool {
        !self.variant_selection.groups.is_empty()
    }

    /// Returns `true` when the item has versions and variants without groups
    /// (`HasIndependentVariants`).
    #[must_use]
    pub fn has_independent_variants(&self) -> bool {
        !self.versions.is_empty() && !self.variants.is_empty() && !self.has_variant_groups()
    }

    /// Returns `true` when the selected variant, version, and base variant show `line`.
    #[must_use]
    pub fn is_line_active(&self, line: &ModLine) -> bool {
        // A tag-only line makes "None" selectable without displaying a blank modifier.
        if line.line.is_empty() {
            return false;
        }
        let selected_base = |bases: &std::collections::BTreeSet<u32>| {
            self.selected_base.is_some_and(|base| bases.contains(&base))
        };
        let variants: Option<Vec<u32>> =
            line.variants.as_ref().map(|v| v.iter().copied().collect());
        if self.uses_versioned_or_grouped_variants() {
            if line
                .bases
                .as_ref()
                .is_some_and(|bases| !selected_base(bases))
            {
                return false;
            }
            let versions: Option<Vec<u32>> =
                line.versions.as_ref().map(|v| v.iter().copied().collect());
            let groups: Option<Vec<u32>> =
                line.groups.as_ref().map(|v| v.iter().copied().collect());
            let grouped = self.variant_selection.line_active(
                versions.as_deref(),
                groups.as_deref(),
                variants.as_deref(),
            );
            if let Some(active) = grouped {
                return active;
            }
            if !self.has_independent_variants() {
                return line.variants.is_none();
            }
        } else if !self.base_variants.is_empty()
            && line
                .bases
                .as_ref()
                .is_some_and(|bases| !selected_base(bases))
        {
            return false;
        }
        let Some(variants) = &line.variants else {
            return true;
        };
        let alts = self
            .selected_variant_alt
            .iter()
            .zip(self.has_alt_variant)
            .filter_map(|(variant, has)| has.then_some(*variant).flatten());
        std::iter::once(self.selected_variant)
            .flatten()
            .chain(alts)
            .any(|id| variants.contains(&id))
    }

    /// Counts how many selected variants match `line` (`GetModLineVariantCount`). Duplicate
    /// selections count more than once when `allow_duplicate_variants` is set.
    #[must_use]
    pub fn line_variant_count(&self, line: &ModLine) -> usize {
        if !self.is_line_active(line) {
            return 0;
        }
        let Some(variants) = line
            .variants
            .as_ref()
            .filter(|_| self.allow_duplicate_variants && !self.has_variant_groups())
        else {
            return 1;
        };
        let primary = self
            .selected_variant
            .is_some_and(|id| variants.contains(&id));
        let alts = self
            .selected_variant_alt
            .iter()
            .zip(self.has_alt_variant)
            .filter(|(variant, has)| *has && variant.is_some_and(|id| variants.contains(&id)))
            .count();
        usize::from(primary) + alts
    }

    /// Variant ids selectable for a group (`GetVariantGroupOptions`).
    #[must_use]
    pub fn variant_group_options(&self, group: u32, exclude_selected: bool) -> Vec<u32> {
        self.variant_selection
            .group_options(group, exclude_selected, self.variants.len())
    }

    /// Builds the group table from all lines and clamps the selections, once the whole text is
    /// read (upstream reads the selection tags first).
    pub(super) fn resolve_variant_selection(&mut self) {
        let selection = &mut self.variant_selection;
        let counts = (self.variants.len(), self.versions.len());
        let lines = self
            .enchant_lines
            .iter()
            .chain(&self.rune_lines)
            .chain(&self.implicit_lines)
            .chain(&self.base_lines)
            .chain(&self.explicit_lines);
        for line in lines {
            let (Some(groups), Some(variants)) = (&line.groups, &line.variants) else {
                continue;
            };
            let versions: Option<Vec<u32>> =
                line.versions.as_ref().map(|v| v.iter().copied().collect());
            selection.record_line(
                &groups.iter().copied().collect::<Vec<_>>(),
                &variants.iter().copied().collect::<Vec<_>>(),
                versions.as_deref(),
                counts,
            );
        }
        selection.uses_variant_groups = !self.versions.is_empty() || !selection.groups.is_empty();
        if selection.uses_variant_groups {
            selection.normalize(counts.0, counts.1);
        }
    }
}
