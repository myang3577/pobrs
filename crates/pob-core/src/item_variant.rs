//! Item version and variant group selection shared by the `PoE` 1 and `PoE` 2 item parsers
//! (`GetVariantGroupOptions`, `NormaliseVariantSelections`, and the group part of
//! `CheckModLineVariant` upstream).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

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

/// A named item variant, with its saved selection ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantOption {
    /// ID in the relevant variant list, starting at 1.
    pub id: u32,
    /// Name from the item text.
    pub label: String,
}

impl VariantOption {
    /// Returns one option per label, with IDs from 1 in list order.
    #[must_use]
    pub fn list(labels: &[String]) -> Vec<Self> {
        (1..)
            .zip(labels)
            .map(|(id, label)| Self {
                id,
                label: label.clone(),
            })
            .collect()
    }
}

/// Returns true when `id` is a 1-based index into a list of `len` entries.
fn in_list(id: u32, len: usize) -> bool {
    usize::try_from(id).is_ok_and(|id| id >= 1 && id <= len)
}

/// Parses the `1 = 2` value of a `Selected Variant Group` spec into group and variant ids.
#[must_use]
pub fn parse_group_selection(value: &str) -> Option<(u32, u32)> {
    let (group, variant) = value.split_once('=')?;
    Some((group.trim().parse().ok()?, variant.trim().parse().ok()?))
}

impl VariantSelection {
    /// Tests the version and group tags of a mod line. Returns `None` when the line has neither
    /// tag, so the caller applies its own plain variant rule.
    #[must_use]
    pub fn line_active(
        &self,
        versions: Option<&[u32]>,
        groups: Option<&[u32]>,
        variants: Option<&[u32]>,
    ) -> Option<bool> {
        if versions.is_some_and(|list| {
            !self
                .selected_version
                .is_some_and(|version| list.contains(&version))
        }) {
            return Some(false);
        }
        let groups = groups?;
        Some(variants.is_some_and(|variants| {
            groups.iter().any(|group| {
                self.group_selections
                    .get(group)
                    .is_some_and(|selected| variants.contains(selected))
            })
        }))
    }

    /// Records a `{variant}`/`{version}`/`{group}` line in the group table. `variant_count` and
    /// `version_count` are the sizes of the item `Variant:` and `Version:` lists.
    pub fn record_line(
        &mut self,
        groups: &[u32],
        variants: &[u32],
        versions: Option<&[u32]>,
        (variant_count, version_count): (usize, usize),
    ) {
        for group_id in groups.iter().filter(|g| **g > 0) {
            for variant_id in variants.iter().filter(|v| in_list(**v, variant_count)) {
                let eligible = self
                    .groups
                    .entry(*group_id)
                    .or_default()
                    .entry(*variant_id)
                    .or_default();
                match versions {
                    Some(list) => {
                        eligible.extend(list.iter().filter(|v| in_list(**v, version_count)));
                    }
                    None => {
                        eligible.insert(0);
                    }
                }
            }
        }
    }

    fn option_eligible(&self, group: u32, variant: u32) -> bool {
        self.groups
            .get(&group)
            .and_then(|variants| variants.get(&variant))
            .is_some_and(|versions| {
                versions.contains(&0)
                    || self
                        .selected_version
                        .is_some_and(|version| versions.contains(&version))
            })
    }

    /// Variant ids selectable for a group (`GetVariantGroupOptions`).
    #[must_use]
    pub fn group_options(
        &self,
        group: u32,
        exclude_selected: bool,
        variant_count: usize,
    ) -> Vec<u32> {
        if !self.groups.contains_key(&group) {
            return Vec::new();
        }
        let used: BTreeSet<u32> = if exclude_selected {
            self.groups
                .keys()
                .filter(|other| **other != group)
                .filter_map(|other| {
                    let variant = *self.group_selections.get(other)?;
                    self.option_eligible(*other, variant).then_some(variant)
                })
                .collect()
        } else {
            BTreeSet::new()
        };
        (1..=u32::try_from(variant_count).unwrap_or(0))
            .filter(|variant| self.option_eligible(group, *variant) && !used.contains(variant))
            .collect()
    }

    /// Clamps version and group selections to valid values (`NormaliseVariantSelections`).
    pub fn normalise(&mut self, variant_count: usize, version_count: usize) {
        let versions = u32::try_from(version_count).unwrap_or(0);
        self.selected_version =
            (versions > 0).then(|| self.selected_version.unwrap_or(versions).clamp(1, versions));
        let known: Vec<u32> = self.groups.keys().copied().collect();
        self.group_selections
            .retain(|group, _| known.contains(group));
        let mut used = BTreeSet::new();
        let mut needs_selection = Vec::new();
        for group in known {
            if self.group_options(group, false, variant_count).is_empty() {
                continue;
            }
            match self.group_selections.get(&group).copied() {
                Some(variant) if self.option_eligible(group, variant) && used.insert(variant) => {}
                _ => needs_selection.push(group),
            }
        }
        for group in needs_selection {
            let choice = self
                .group_options(group, false, variant_count)
                .into_iter()
                .find(|variant| !used.contains(variant));
            if let Some(variant) = choice {
                used.insert(variant);
                self.group_selections.insert(group, variant);
            } else {
                self.group_selections.remove(&group);
            }
        }
    }
}
