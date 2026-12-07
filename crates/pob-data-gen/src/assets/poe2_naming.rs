//! `PoE 2` asset atlas naming, category normalization, downscale policy, and skill-icon matching.

use std::collections::BTreeMap;

use super::manifest::SpriteRect;

/// Maps an upstream `PoE 2` tree `.dds.zst` filename to its normalized manifest category.
pub(crate) fn normalize_poe2_tree_category(file_name: &str) -> Result<&'static str, String> {
    if file_name.starts_with("skills-disabled_") {
        Ok("skillsDisabled")
    } else if file_name.starts_with("skills_") {
        Ok("skills")
    } else if file_name.starts_with("group-background_") {
        Ok("groupBackground")
    } else if file_name.starts_with("jewel-sockets_") {
        Ok("jewelSockets")
    } else if file_name.starts_with("ascendancy-background_") {
        Ok("ascendancyBackground")
    } else if file_name.starts_with("mastery-active-effect_") {
        Ok("masteryActiveEffect")
    } else if file_name.starts_with("legion_") {
        Ok("legion")
    } else if file_name.starts_with("oils_") {
        Ok("oils")
    } else {
        Err(format!("unrecognized PoE 2 tree atlas '{file_name}'"))
    }
}

/// Chooses an integer box-filter downscale factor for a `PoE 2` `.dds.zst` atlas.
///
/// Large decorative textures (`ascendancy-background`, `mastery-active-effect`, `gem-backgrounds`)
/// are downscaled cleanly while preserving `orig_w`/`orig_h` in `SpriteRect`.
pub(crate) fn downscale_factor_for(file_name: &str, slice_w: u32, slice_h: u32) -> u32 {
    if file_name.starts_with("ascendancy-background_")
        || file_name.starts_with("gem-backgrounds_")
        || slice_w >= 1500
        || slice_h >= 1500
    {
        4
    } else if file_name.starts_with("mastery-active-effect_")
        || (file_name.starts_with("legion_") && (slice_w >= 1024 || slice_h >= 1024))
    {
        2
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
/// ASCII case-insensitively. Skills whose icon is not in any gem icon atlas are dropped.
pub(crate) fn resolve_skill_icons(
    skill_icons: &BTreeMap<String, String>,
    gem_icons: &BTreeMap<String, SpriteRect>,
) -> BTreeMap<String, String> {
    let by_lowercase: BTreeMap<String, &String> = gem_icons
        .keys()
        .map(|key| (key.to_ascii_lowercase(), key))
        .collect();
    skill_icons
        .iter()
        .filter_map(|(skill_id, icon)| {
            let key = if gem_icons.contains_key(icon) {
                icon
            } else {
                by_lowercase.get(&icon.to_ascii_lowercase()).copied()?
            };
            Some((skill_id.clone(), key.clone()))
        })
        .collect()
}
