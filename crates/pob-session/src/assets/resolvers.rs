//! Resolvers for equipment slot silhouette icons, `PoE` 2 gem sprites, and `PoE` 1 Atlas tree art
//! from [`GameAssetManifest`].

use pob_data_gen::assets::{GameAssetManifest, SpriteRect, TreeVersionArt};

/// Optional equipped item text hint used to pick weapon silhouette icons (bow, quiver, shield).
#[derive(Debug, Clone, Copy, Default)]
pub struct SlotItemHint<'a> {
    /// Item display title.
    pub title: Option<&'a str>,
    /// Raw item text.
    pub raw: Option<&'a str>,
}

fn contains_word_ci(haystack: &str, needle: &str) -> bool {
    let lower = haystack.to_ascii_lowercase();
    lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| word == needle)
}

fn hint_text(item: Option<SlotItemHint<'_>>) -> String {
    let Some(item) = item else {
        return String::new();
    };
    let first_lines: Vec<&str> = item.raw.unwrap_or("").lines().take(4).collect();
    format!("{} {}", item.title.unwrap_or(""), first_lines.join(" "))
}

fn weapon_1_keys(is_swap: bool, hint: &str) -> &'static [&'static str] {
    let is_bow = contains_word_ci(hint, "bow") || contains_word_ci(hint, "crossbow");
    match (is_bow, is_swap) {
        (true, true) => &["icon_bow", "icon_weapon_swap"],
        (true, false) => &["icon_bow", "icon_weapon"],
        (false, true) => &["icon_weapon_swap", "icon_weapon"],
        (false, false) => &["icon_weapon"],
    }
}

fn weapon_2_keys(is_swap: bool, hint: &str) -> &'static [&'static str] {
    if contains_word_ci(hint, "quiver") {
        return if is_swap {
            &["icon_quiver", "icon_weapon_2_swap"]
        } else {
            &["icon_quiver", "icon_weapon_2"]
        };
    }
    if contains_word_ci(hint, "shield")
        || contains_word_ci(hint, "buckler")
        || contains_word_ci(hint, "targe")
        || contains_word_ci(hint, "focus")
    {
        return if is_swap {
            &["icon_shield_swap", "icon_shield"]
        } else {
            &["icon_shield"]
        };
    }
    if is_swap {
        &["icon_weapon_2_swap", "icon_weapon_2"]
    } else {
        &["icon_weapon_2"]
    }
}

/// Candidate `manifest.ui_icons` keys for `slot`, selecting bow, quiver, or shield silhouettes
/// when the equipped item matches.
#[must_use]
pub fn resolve_slot_icon_candidates(
    slot: &str,
    item: Option<SlotItemHint<'_>>,
) -> &'static [&'static str] {
    if slot.starts_with("Weapon 1") || slot.starts_with("Weapon 2") {
        let hint = hint_text(item);
        let is_swap = slot.ends_with(" Swap") || slot.ends_with(" Set 3");
        return if slot.starts_with("Weapon 1") {
            weapon_1_keys(is_swap, &hint)
        } else {
            weapon_2_keys(is_swap, &hint)
        };
    }

    match slot {
        "Amulet" => &["icon_amulet"],
        "Belt" => &["icon_belt"],
        "Body Armour" => &["icon_body_armour"],
        "Boots" => &["icon_boots"],
        "Gloves" => &["icon_gloves"],
        "Helmet" => &["icon_helmet"],
        "Ring 1" => &["icon_ring_left", "icon_ring"],
        "Ring 2" | "Ring 3" => &["icon_ring_right", "icon_ring"],
        _ if slot.starts_with("Flask ") || slot.starts_with("Charm ") => &["icon_flask"],
        _ if slot == "Jewel" || slot.starts_with("Jewel ") => &["icon_jewel"],
        _ => &[],
    }
}

/// Resolves the relative asset path for `slot` in `manifest.ui_icons`.
#[must_use]
pub fn resolve_slot_icon_path<'a>(
    manifest: &'a GameAssetManifest,
    slot: &str,
    item: Option<SlotItemHint<'_>>,
) -> Option<&'a str> {
    resolve_slot_icon_candidates(slot, item)
        .iter()
        .find_map(|&key| manifest.ui_icons.get(key).map(String::as_str))
}

fn normalize_full_key(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn strip_roman_tier(raw: &str) -> &str {
    let trimmed = raw.trim();
    for suffix in [" I", " II", " III", " IV", " V"] {
        if let Some(base) = trimmed.strip_suffix(suffix) {
            return base.trim();
        }
    }
    trimmed
}

fn lookup_exact<'a>(
    atlas: &'a std::collections::BTreeMap<String, SpriteRect>,
    key: Option<&str>,
) -> Option<&'a SpriteRect> {
    let key = key.filter(|k| !k.is_empty())?;
    if let Some(rect) = atlas.get(key) {
        return Some(rect);
    }
    let lower = key.to_ascii_lowercase();
    atlas
        .iter()
        .find(|(k, _)| k.to_ascii_lowercase() == lower)
        .map(|(_, rect)| rect)
}

fn normalized_candidates(name_spec: &str, skill_id: Option<&str>) -> Vec<String> {
    let mut ordered = Vec::new();
    let mut add = |token: String| {
        if !token.is_empty() && !ordered.contains(&token) {
            ordered.push(token);
        }
    };
    if let Some(id) = skill_id {
        add(normalize_full_key(id));
    }
    for raw in [name_spec, strip_roman_tier(name_spec)] {
        let norm = normalize_full_key(raw);
        if !norm.is_empty() {
            let player = format!("{norm}player");
            add(norm);
            add(player);
        }
    }
    ordered
}

fn lookup_normalized<'a>(
    atlas: &'a std::collections::BTreeMap<String, SpriteRect>,
    name_spec: &str,
    skill_id: Option<&str>,
) -> Option<&'a SpriteRect> {
    for candidate in normalized_candidates(name_spec, skill_id) {
        if let Some((_, rect)) = atlas
            .iter()
            .find(|(key, _)| normalize_full_key(key) == candidate)
        {
            return Some(rect);
        }
    }
    None
}

/// Resolves a `PoE` 2 gem icon [`SpriteRect`] from `manifest`.
#[must_use]
pub fn resolve_gem_icon<'a>(
    manifest: &'a GameAssetManifest,
    name_spec: &str,
    skill_id: Option<&str>,
) -> Option<&'a SpriteRect> {
    if let Some(id) = skill_id.filter(|s| !s.is_empty()) {
        let mapped = manifest.skill_icons.get(id).or_else(|| {
            let lower = id.to_ascii_lowercase();
            manifest
                .skill_icons
                .iter()
                .find(|(k, _)| k.to_ascii_lowercase() == lower)
                .map(|(_, v)| v)
        });
        if let Some(rect) = lookup_exact(&manifest.gem_icons, mapped.map(String::as_str)) {
            return Some(rect);
        }
    }
    lookup_exact(&manifest.gem_icons, skill_id)
        .or_else(|| lookup_exact(&manifest.gem_icons, Some(name_spec)))
        .or_else(|| lookup_normalized(&manifest.gem_icons, name_spec, skill_id))
}

/// Resolves a `PoE` 2 gem hover background [`SpriteRect`] from `manifest`.
#[must_use]
pub fn resolve_gem_background<'a>(
    manifest: &'a GameAssetManifest,
    name_spec: &str,
    skill_id: Option<&str>,
) -> Option<&'a SpriteRect> {
    lookup_exact(&manifest.gem_backgrounds, skill_id)
        .or_else(|| lookup_exact(&manifest.gem_backgrounds, Some(name_spec)))
        .or_else(|| lookup_normalized(&manifest.gem_backgrounds, name_spec, skill_id))
}

/// Resolves the [`TreeVersionArt`] of an Atlas passive tree version (`"3_30"`, `"3.30"`, or
/// `"3_30_ruthless"`) from `manifest.atlas_trees`.
#[must_use]
pub fn resolve_atlas_tree_art<'a>(
    manifest: &'a GameAssetManifest,
    version: &str,
) -> Option<&'a TreeVersionArt> {
    let normalized = version.trim().replace('.', "_");
    if normalized.is_empty() {
        return None;
    }
    manifest.atlas_trees.get(&normalized).or_else(|| {
        normalized
            .strip_suffix("_ruthless")
            .and_then(|base| manifest.atlas_trees.get(base))
    })
}

/// Resolves one Atlas sprite [`SpriteRect`] from `manifest.atlas_trees` by version, category, and
/// sprite key.
#[must_use]
pub fn resolve_atlas_sprite<'a>(
    manifest: &'a GameAssetManifest,
    version: &str,
    category: &str,
    name: &str,
) -> Option<&'a SpriteRect> {
    resolve_atlas_tree_art(manifest, version)?
        .sprites
        .get(category)?
        .get(name)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::Game;
    use pob_data_gen::assets::{GameAssetManifest, SpriteRect, TreeVersionArt};

    use super::{
        SlotItemHint, resolve_atlas_sprite, resolve_atlas_tree_art, resolve_gem_background,
        resolve_gem_icon, resolve_slot_icon_candidates, resolve_slot_icon_path,
    };

    fn dummy_rect(sheet: &str) -> SpriteRect {
        SpriteRect {
            sheet: sheet.to_owned(),
            x: 0,
            y: 0,
            w: 32,
            h: 32,
            orig_w: None,
            orig_h: None,
        }
    }

    #[test]
    fn resolves_slot_icons_and_gem_art() {
        assert_eq!(
            resolve_slot_icon_candidates(
                "Weapon 1",
                Some(SlotItemHint {
                    title: Some("Death Bow"),
                    raw: None
                })
            ),
            &["icon_bow", "icon_weapon"]
        );
        assert_eq!(
            resolve_slot_icon_candidates(
                "Weapon 2",
                Some(SlotItemHint {
                    title: Some("Hardwood Targe"),
                    raw: None
                })
            ),
            &["icon_shield"]
        );
        assert_eq!(
            resolve_slot_icon_candidates(
                "Weapon 2 Swap",
                Some(SlotItemHint {
                    title: Some("Hardwood Targe"),
                    raw: None
                })
            ),
            &["icon_shield_swap", "icon_shield"]
        );
        assert_eq!(
            resolve_slot_icon_candidates("Charm 1", None),
            &["icon_flask"]
        );

        let manifest = GameAssetManifest {
            game: Game::Poe2,
            upstream_commit: "test".to_owned(),
            trees: BTreeMap::new(),
            atlas_trees: BTreeMap::new(),
            ascendancy_portraits: BTreeMap::new(),
            ui_icons: BTreeMap::from([("icon_helmet".to_owned(), "ui/helmet.png".to_owned())]),
            gem_icons: BTreeMap::from([("ArcIcon".to_owned(), dummy_rect("gems.png"))]),
            gem_backgrounds: BTreeMap::from([("ArcPlayer".to_owned(), dummy_rect("bgs.png"))]),
            skill_icons: BTreeMap::from([("ArcPlayer".to_owned(), "ArcIcon".to_owned())]),
            export_hash: Some("hash".to_owned()),
        };
        assert_eq!(
            resolve_slot_icon_path(&manifest, "Helmet", None),
            Some("ui/helmet.png")
        );
        assert_eq!(
            resolve_gem_icon(&manifest, "Arc II", Some("ArcPlayer")).map(|r| r.sheet.as_str()),
            Some("gems.png")
        );
        assert_eq!(
            resolve_gem_background(&manifest, "Arc", None).map(|r| r.sheet.as_str()),
            Some("bgs.png")
        );
    }

    #[test]
    fn resolves_atlas_tree_art_and_sprites_by_version() {
        let atlas_art = TreeVersionArt {
            sprites: BTreeMap::from([(
                "wormholeActive".to_owned(),
                BTreeMap::from([(
                    "Wormhole".to_owned(),
                    dummy_rect("atlas/3_30/atlas-skills-3.webp"),
                )]),
            )]),
            extra_images: Vec::new(),
            images: BTreeMap::new(),
            connection_art: BTreeMap::new(),
        };
        let manifest = GameAssetManifest {
            game: Game::Poe1,
            upstream_commit: "test".to_owned(),
            trees: BTreeMap::new(),
            atlas_trees: BTreeMap::from([("3_30".to_owned(), atlas_art)]),
            ascendancy_portraits: BTreeMap::new(),
            ui_icons: BTreeMap::new(),
            gem_icons: BTreeMap::new(),
            gem_backgrounds: BTreeMap::new(),
            skill_icons: BTreeMap::new(),
            export_hash: None,
        };
        assert!(resolve_atlas_tree_art(&manifest, "3_30").is_some());
        assert!(resolve_atlas_tree_art(&manifest, "3.30").is_some());
        assert!(resolve_atlas_tree_art(&manifest, "3_30_ruthless").is_some());
        assert!(resolve_atlas_tree_art(&manifest, "3_29").is_none());
        assert_eq!(
            resolve_atlas_sprite(&manifest, "3.30", "wormholeActive", "Wormhole")
                .map(|r| r.sheet.as_str()),
            Some("atlas/3_30/atlas-skills-3.webp")
        );
        assert!(resolve_atlas_sprite(&manifest, "3_30", "wormholeActive", "Other").is_none());
    }
}
