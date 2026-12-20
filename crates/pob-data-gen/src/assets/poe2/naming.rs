//! `PoE 2` asset atlas naming, downscale policy, and skill-icon matching.

use std::collections::{BTreeMap, BTreeSet};

use crate::assets::manifest::SpriteRect;

/// Chooses an integer box-filter downscale factor for a `PoE 2` gem `.dds.zst` atlas.
///
/// The large gem backgrounds are downscaled cleanly while preserving `orig_w`/`orig_h` in
/// `SpriteRect`. The tree arrays keep the upstream resolution.
pub(crate) fn downscale_factor_for(file_name: &str, slice_w: u32, slice_h: u32) -> u32 {
    if file_name.starts_with("gem-backgrounds_") || slice_w >= 1500 || slice_h >= 1500 {
        4
    } else {
        1
    }
}

/// Strips `.dds.zst` and trailing format suffix (`_BC1`/`_BC7`/`_RGBA`) for clean `PNG` names.
pub(crate) fn atlas_output_stem(file_name: &str) -> String {
    let base = file_name
        .strip_suffix(".dds.zst")
        .or_else(|| file_name.strip_suffix(".dds"))
        .unwrap_or(file_name);
    for suffix in ["_BC1", "_BC7", "_RGBA", "_BGRA"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            return stripped.to_owned();
        }
    }
    base.to_owned()
}

/// Converts a display or class name into a lowercase ASCII underscore slug.
pub(crate) fn slugify_name(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    slug.trim_end_matches('_').to_owned()
}

/// Maps each granted effect id to its exact `gem_icons` key. Matches the icon path exactly, then
/// ASCII case-insensitively. Skills whose icon belongs only to unshown `ActiveSkills` rows are
/// skipped; any other missing icon fails the export.
pub(crate) fn resolve_skill_icons(
    skill_icons: &BTreeMap<String, String>,
    gem_icons: &BTreeMap<String, SpriteRect>,
    unshown_icons: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let by_lowercase: BTreeMap<String, &String> = gem_icons
        .keys()
        .map(|key| (key.to_ascii_lowercase(), key))
        .collect();
    let mut resolved = BTreeMap::new();
    let mut missing = Vec::new();
    for (skill_id, icon) in skill_icons {
        if let Some(key) = gem_icons
            .contains_key(icon)
            .then_some(icon)
            .or_else(|| by_lowercase.get(&icon.to_ascii_lowercase()).copied())
        {
            resolved.insert(skill_id.clone(), key.clone());
        } else if !unshown_icons.contains(&icon.to_ascii_lowercase()) {
            missing.push(format!("{skill_id} ({icon})"));
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "PoE 2 skill icons missing from gem_icons ({}): {}",
            missing.len(),
            missing.join(", ")
        ));
    }
    Ok(resolved)
}
