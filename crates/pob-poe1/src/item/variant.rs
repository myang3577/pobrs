//! Variant, version, and variant group selection (`CheckModLineVariant` and friends).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::types::{ItemModTags, ParsedItem};

/// Variant group state. Used by items with `Version:` lines or `{group:}` tags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantSelection {
    /// True when the item uses versions or variant groups.
    pub uses_variant_groups: bool,
    /// Selected version, 1-based.
    pub selected_version: Option<u32>,
    /// Selected variant per group id.
    pub group_selections: BTreeMap<u32, u32>,
    /// Group id to variant id to eligible versions. Version 0 means every version.
    pub groups: BTreeMap<u32, BTreeMap<u32, BTreeSet<u32>>>,
}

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
        let selection = &self.variant_selection;
        if let Some(versions) = &tags.version
            && !selection
                .selected_version
                .is_some_and(|v| versions.contains(&v))
        {
            return false;
        }
        if let Some(groups) = &tags.group {
            let Some(variants) = &tags.variant else {
                return false;
            };
            return groups.iter().any(|group| {
                selection
                    .group_selections
                    .get(group)
                    .is_some_and(|selected| variants.contains(selected))
            });
        }
        tags.variant.is_none()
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
        for group_id in groups.iter().filter(|g| **g > 0) {
            for variant_id in variants {
                let known = usize::try_from(*variant_id)
                    .is_ok_and(|v| v >= 1 && v <= self.variant_list.len());
                if !known {
                    continue;
                }
                let versions = self
                    .variant_selection
                    .groups
                    .entry(*group_id)
                    .or_default()
                    .entry(*variant_id)
                    .or_default();
                match &tags.version {
                    Some(list) => versions.extend(list.iter().filter(|v| {
                        usize::try_from(**v).is_ok_and(|v| v >= 1 && v <= self.version_list.len())
                    })),
                    None => {
                        versions.insert(0);
                    }
                }
            }
        }
    }

    fn group_option_eligible(&self, group: u32, variant: u32) -> bool {
        self.variant_selection
            .groups
            .get(&group)
            .and_then(|variants| variants.get(&variant))
            .is_some_and(|versions| {
                versions.contains(&0)
                    || self
                        .variant_selection
                        .selected_version
                        .is_some_and(|v| versions.contains(&v))
            })
    }

    /// Variant ids selectable for a group (`GetVariantGroupOptions`).
    #[must_use]
    pub fn variant_group_options(&self, group: u32, exclude_selected: bool) -> Vec<u32> {
        if !self.variant_selection.groups.contains_key(&group) {
            return Vec::new();
        }
        let used: BTreeSet<u32> = if exclude_selected {
            self.variant_selection
                .groups
                .keys()
                .filter(|other| **other != group)
                .filter_map(|other| {
                    let variant = *self.variant_selection.group_selections.get(other)?;
                    self.group_option_eligible(*other, variant)
                        .then_some(variant)
                })
                .collect()
        } else {
            BTreeSet::new()
        };
        (1..=u32::try_from(self.variant_list.len()).unwrap_or(0))
            .filter(|variant| {
                self.group_option_eligible(group, *variant) && !used.contains(variant)
            })
            .collect()
    }

    /// Clamps version and group selections to valid values (`NormaliseVariantSelections`).
    pub(super) fn normalise_variant_selections(&mut self) {
        let versions = u32::try_from(self.version_list.len()).unwrap_or(0);
        self.variant_selection.selected_version = (versions > 0).then(|| {
            self.variant_selection
                .selected_version
                .unwrap_or(versions)
                .clamp(1, versions)
        });
        let known: Vec<u32> = self.variant_selection.groups.keys().copied().collect();
        self.variant_selection
            .group_selections
            .retain(|group, _| known.contains(group));
        let mut used = BTreeSet::new();
        let mut needs_selection = Vec::new();
        for group in known {
            if self.variant_group_options(group, false).is_empty() {
                continue;
            }
            let selected = self.variant_selection.group_selections.get(&group).copied();
            match selected {
                Some(variant)
                    if self.group_option_eligible(group, variant) && used.insert(variant) => {}
                _ => needs_selection.push(group),
            }
        }
        for group in needs_selection {
            let choice = self
                .variant_group_options(group, false)
                .into_iter()
                .find(|variant| !used.contains(variant));
            match choice {
                Some(variant) => {
                    used.insert(variant);
                    self.variant_selection
                        .group_selections
                        .insert(group, variant);
                }
                None => {
                    self.variant_selection.group_selections.remove(&group);
                }
            }
        }
    }
}
