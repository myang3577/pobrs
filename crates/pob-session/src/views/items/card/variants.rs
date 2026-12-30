//! Decides which lines of raw item text the selected variants, version, and groups show.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::VariantSlot;

/// The variants, versions, and groups that a line belongs to. `None` means no such tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct VariantTags {
    group: Option<Vec<u32>>,
    variant: Option<Vec<u32>>,
    version: Option<Vec<u32>>,
}

impl VariantTags {
    /// Reads the `{variant:1,2}`, `{version:1}`, and `{group:1}` tags of a tag prefix.
    pub(super) fn of(tags: &str) -> Self {
        let mut found = Self::default();
        for tag in tags.split('{').filter_map(|part| part.strip_suffix('}')) {
            let Some((key, list)) = tag.split_once(':') else {
                continue;
            };
            if list.is_empty() || !list.chars().all(|ch| ch.is_ascii_digit() || ch == ',') {
                continue;
            }
            let numbers = list
                .split(',')
                .filter_map(|number| number.parse().ok())
                .collect();
            match key {
                "variant" => found.variant = Some(numbers),
                "version" => found.version = Some(numbers),
                "group" => found.group = Some(numbers),
                _ => {}
            }
        }
        found
    }

    /// Whether each variant and version has the line.
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the line belongs to the variant `id` of the selector `slot`. A line of a variant
    /// must also be in `version`, the shown version.
    pub(super) fn belongs_to(&self, slot: VariantSlot, id: u32, version: Option<u32>) -> bool {
        let is_version = slot == VariantSlot::Version;
        if let Some(versions) = self.version.as_ref().filter(|_| !is_version)
            && !version.is_some_and(|version| versions.contains(&version))
        {
            return false;
        }
        let has = |list: &Option<Vec<u32>>, id| list.as_ref().is_some_and(|ids| ids.contains(&id));
        match slot {
            VariantSlot::Version => has(&self.version, id),
            VariantSlot::Alt(group) if self.group.is_some() => {
                has(&self.group, u32::from(group)) && has(&self.variant, id)
            }
            VariantSlot::Primary | VariantSlot::Alt(_) => has(&self.variant, id),
            VariantSlot::Base => false,
        }
    }
}

/// Variant specs of an item text.
#[derive(Debug, Clone, Default)]
pub(super) struct VariantSelection {
    /// Alternate slots that the item has (`""`, `" Two"`, ...).
    alt_slots: BTreeSet<String>,
    alt_variants: BTreeMap<String, u32>,
    groups: BTreeMap<u32, u32>,
    variant_count: u32,
    version_count: u32,
    /// Names of the variants and of the versions, in order (`variantList`, `versionList`).
    variant_names: Vec<String>,
    version_names: Vec<String>,
    selected_variant: Option<u32>,
    selected_version: Option<u32>,
}

/// A positive number, like JS `Number(value) || undefined`.
fn positive(value: &str) -> Option<u32> {
    value.trim().parse().ok().filter(|number| *number != 0)
}

impl VariantSelection {
    fn add_alt_spec(&mut self, key: &str, value: &str) -> bool {
        let (verb, rest) = if let Some(rest) = key.strip_prefix("Has Alt Variant") {
            (true, rest)
        } else if let Some(rest) = key.strip_prefix("Selected Alt Variant") {
            (false, rest)
        } else {
            return false;
        };
        if !matches!(rest, "" | " Two" | " Three" | " Four" | " Five") {
            return false;
        }
        if verb {
            self.alt_slots.insert(rest.to_owned());
        } else {
            self.alt_variants
                .insert(rest.to_owned(), value.trim().parse().unwrap_or(0));
        }
        true
    }

    fn add_group_selection(&mut self, value: &str) {
        let Some((group, variant)) = value.trim().split_once('=') else {
            return;
        };
        if let (Ok(group), Ok(variant)) = (group.trim().parse(), variant.trim().parse()) {
            self.groups.insert(group, variant);
        }
    }

    /// Reads a `Key: value` line. Returns false when the line is not about variants.
    pub(super) fn add_spec(&mut self, key: &str, value: &str) -> bool {
        match key {
            "Selected Variant" => self.selected_variant = positive(value),
            "Selected Variant Group" => self.add_group_selection(value),
            "Selected Version" => self.selected_version = positive(value),
            "Variant" => {
                self.variant_count += 1;
                // An old `{version}name` variant keeps only its name.
                let name = value
                    .strip_prefix('{')
                    .and_then(|rest| rest.split_once('}'))
                    .map_or(value, |(_, name)| name);
                self.variant_names.push(name.trim().to_owned());
            }
            "Version" => {
                self.version_count += 1;
                self.version_names.push(value.trim().to_owned());
            }
            _ => return self.add_alt_spec(key, value),
        }
        true
    }

    fn in_version(&self, tags: &VariantTags) -> bool {
        // PoB selects the last version when the text does not name one.
        let version = self.selected_version.unwrap_or(self.version_count);
        tags.version
            .as_ref()
            .is_none_or(|versions| versions.contains(&version))
    }

    /// The variant of each group. A group without a selection gets its first free variant.
    fn group_variants<'a>(
        &self,
        lines: impl Iterator<Item = &'a VariantTags> + Clone,
    ) -> BTreeMap<u32, u32> {
        let mut chosen = self.groups.clone();
        let tagged: Vec<&VariantTags> = lines.filter(|tags| self.in_version(tags)).collect();
        let ids: BTreeSet<u32> = tagged
            .iter()
            .filter_map(|tags| tags.group.as_ref())
            .flatten()
            .copied()
            .collect();
        for group in ids {
            if chosen.contains_key(&group) {
                continue;
            }
            let used: BTreeSet<u32> = chosen.values().copied().collect();
            let mut variants: Vec<u32> = tagged
                .iter()
                .filter(|tags| tags.group.as_ref().is_some_and(|ids| ids.contains(&group)))
                .filter_map(|tags| tags.variant.as_ref())
                .flatten()
                .copied()
                .collect();
            variants.sort_unstable();
            if let Some(free) = variants.into_iter().find(|variant| !used.contains(variant)) {
                chosen.insert(group, free);
            }
        }
        chosen
    }

    /// The variants that show a line without a group.
    fn selected_variants(&self, grouped: bool) -> Vec<u32> {
        let primary = self.selected_variant.unwrap_or(self.variant_count);
        if grouped {
            return Vec::new();
        }
        if self.version_count > 0 {
            return vec![primary];
        }
        let alts = self.alt_slots.iter().map(|slot| {
            self.alt_variants
                .get(slot)
                .copied()
                .unwrap_or(self.variant_count)
        });
        std::iter::once(primary).chain(alts).collect()
    }

    /// The `Version:` and `Variant:` lines of a database item (`ItemsTab.lua:4433-4453`). `lines`
    /// are the tags of the modifier lines of the item.
    pub(super) fn database_lines(&self, lines: &[&VariantTags]) -> Vec<String> {
        let groups = self.group_variants(lines.iter().copied());
        let name = |id: u32| {
            let index = usize::try_from(id).ok()?.checked_sub(1)?;
            self.variant_names.get(index).cloned()
        };
        if self.version_count > 0 || !groups.is_empty() {
            let version = self.selected_version.unwrap_or(self.version_count);
            let version = usize::try_from(version)
                .ok()
                .and_then(|at| at.checked_sub(1));
            let version = version.and_then(|at| self.version_names.get(at));
            let selected: Vec<String> = groups.values().filter_map(|id| name(*id)).collect();
            let variants =
                (!selected.is_empty()).then(|| format!("Variants: {}", selected.join(", ")));
            return version
                .map(|version| format!("Version: {version}"))
                .into_iter()
                .chain(variants)
                .collect();
        }
        match self.variant_names.len() {
            0 => Vec::new(),
            1 => vec![format!("Variant: {}", self.variant_names[0])],
            count => {
                let selected = self.selected_variant.unwrap_or(self.variant_count);
                name(selected).map_or_default(|selected| {
                    vec![format!("Variant: {selected} ({count} variants)")]
                })
            }
        }
    }

    /// Whether the selection shows each line of `lines`, in order.
    pub(super) fn shown(&self, lines: &[&VariantTags]) -> Vec<bool> {
        let groups = self.group_variants(lines.iter().copied());
        let variants = self.selected_variants(!groups.is_empty());
        lines
            .iter()
            .map(|tags| {
                if !self.in_version(tags) {
                    return false;
                }
                if let Some(group_ids) = &tags.group {
                    return group_ids.iter().any(|group| {
                        let variant = groups.get(group).copied().unwrap_or(0);
                        tags.variant
                            .as_ref()
                            .is_some_and(|list| list.contains(&variant))
                    });
                }
                match &tags.variant {
                    Some(list) if self.variant_count > 0 => {
                        list.iter().any(|variant| variants.contains(variant))
                    }
                    _ => true,
                }
            })
            .collect()
    }
}
