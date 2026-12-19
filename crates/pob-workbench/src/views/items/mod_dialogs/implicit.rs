//! The `PoE` 1 Add Implicit to Item dialog (upstream `Modules/AddImplicitPopup.lua`): Source,
//! Sort by, and Type and Modifier, or the text of a custom implicit.

use pob_build::{
    AddImplicitRequest, ImplicitGroupOption, ImplicitModOption, ImplicitSourceId,
    ImplicitSourceOptions,
};

use super::sort_by_score;

/// The key of `group`: its first tier, as Vestigial groups of different uniques can share a label.
#[must_use]
pub fn group_key(group: &ImplicitGroupOption) -> &str {
    group
        .mods
        .first()
        .map_or(group.label.as_str(), |entry| entry.id.as_str())
}

/// The group of `groups` whose key is `chosen`, else the first group.
#[must_use]
pub fn pick_group<'a>(
    groups: &'a [ImplicitGroupOption],
    chosen: &str,
) -> Option<&'a ImplicitGroupOption> {
    groups
        .iter()
        .find(|group| group_key(group) == chosen)
        .or_else(|| groups.first())
}

/// The modifier of `group` whose ID is `chosen`, else its first modifier.
#[must_use]
pub fn pick_mod<'a>(group: &'a ImplicitGroupOption, chosen: &str) -> Option<&'a ImplicitModOption> {
    group
        .mods
        .iter()
        .find(|entry| entry.id == chosen)
        .or_else(|| group.mods.first())
}

/// `groups` with their modifiers sorted by `score`, sorted by their best modifier.
#[must_use]
pub fn sort_groups(
    groups: &[ImplicitGroupOption],
    score: impl Fn(&str) -> f64,
) -> Vec<ImplicitGroupOption> {
    let mut sorted: Vec<ImplicitGroupOption> = groups
        .iter()
        .map(|group| {
            let mut group = group.clone();
            sort_by_score(&mut group.mods, |entry| score(&entry.id));
            group
        })
        .collect();
    sort_by_score(&mut sorted, |group| {
        group
            .mods
            .iter()
            .map(|entry| score(&entry.id))
            .fold(f64::NEG_INFINITY, f64::max)
    });
    sorted
}

/// The modifier IDs whose item text the dialog asks for: all modifiers of `source` to sort them,
/// else the picked modifier for its card. None for a custom implicit.
#[must_use]
pub fn preview_ids(
    source: &ImplicitSourceOptions,
    group: &str,
    modifier: &str,
    sorting: bool,
) -> Vec<String> {
    if source.id == ImplicitSourceId::Custom {
        return Vec::new();
    }
    if sorting {
        return source
            .groups
            .iter()
            .flat_map(|entry| entry.mods.iter().map(|entry| entry.id.clone()))
            .collect();
    }
    pick_group(&source.groups, group)
        .and_then(|entry| pick_mod(entry, modifier))
        .map(|entry| entry.id.clone())
        .into_iter()
        .collect()
}

/// The request of the dialog, or `None` when it has nothing to add.
#[must_use]
pub fn implicit_request(
    source: ImplicitSourceId,
    modifier: Option<&ImplicitModOption>,
    custom_text: &str,
) -> Option<AddImplicitRequest> {
    let mod_id = || modifier.map(|entry| entry.id.clone());
    match source {
        ImplicitSourceId::Custom => {
            let text = custom_text.trim();
            (!text.is_empty()).then(|| AddImplicitRequest::Custom {
                text: text.to_owned(),
            })
        }
        ImplicitSourceId::Exarch => mod_id().map(|mod_id| AddImplicitRequest::Exarch { mod_id }),
        ImplicitSourceId::Eater => mod_id().map(|mod_id| AddImplicitRequest::Eater { mod_id }),
        ImplicitSourceId::Vestigial => {
            mod_id().map(|mod_id| AddImplicitRequest::Vestigial { mod_id })
        }
    }
}
