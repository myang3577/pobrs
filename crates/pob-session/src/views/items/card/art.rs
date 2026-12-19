//! Keys of the in-game art of item cards and item list rows: the 3-slice header, the rarity
//! separator, the influence badges (upstream `Tooltip.lua` and `ItemsTab.lua`), and the `PoE` 1
//! item type icons (`itemTypeIcons`). The keys name entries of the `ui_icons` of the asset
//! manifest.

use pob_core::Game;

use super::ItemArtRarity;
use crate::views::items::BuildItemView;

/// Keys of the header slices and the separator of an item card.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderArtKeys {
    /// Key of the left cap.
    pub left: String,
    /// Key of the repeated middle.
    pub middle: String,
    /// Key of the right cap.
    pub right: String,
    /// Height of the header in logical pixels, which the slice art needs.
    pub height: f32,
    /// Key of the separator between the blocks.
    pub separator: String,
}

const POE1_DOUBLE_LINE_HEIGHT: f32 = 54.0;
const POE2_DOUBLE_LINE_HEIGHT: f32 = 58.0;
const SINGLE_LINE_HEIGHT: f32 = 38.0;
const MAX_FLANKING_BADGES: usize = 2;

const fn rarity_token(rarity: ItemArtRarity) -> &'static str {
    match rarity {
        ItemArtRarity::Foil => "foil",
        ItemArtRarity::Gem => "gem",
        ItemArtRarity::Magic => "magic",
        ItemArtRarity::Normal => "white",
        ItemArtRarity::Rare => "rare",
        ItemArtRarity::Unique => "unique",
    }
}

/// The header and separator keys of an item card. A runic `PoE` 2 base uses the
/// `runicitemsheader*` art when all 3 of its slices exist.
#[must_use]
pub fn item_header_art_keys(
    game: Game,
    art_rarity: ItemArtRarity,
    is_runic: bool,
    has_icon: impl Fn(&str) -> bool,
) -> HeaderArtKeys {
    let token = rarity_token(art_rarity);
    let runic = format!("runicitemsheader{token}");
    let use_runic = is_runic
        && art_rarity != ItemArtRarity::Gem
        && ["left", "middle", "right"]
            .iter()
            .all(|part| has_icon(&format!("{runic}{part}")));
    let prefix = if use_runic {
        runic
    } else {
        format!("itemsheader{token}")
    };
    let double = matches!(
        art_rarity,
        ItemArtRarity::Foil | ItemArtRarity::Rare | ItemArtRarity::Unique
    );
    let height = match (double, game) {
        (false, _) => SINGLE_LINE_HEIGHT,
        (true, Game::Poe1) => POE1_DOUBLE_LINE_HEIGHT,
        (true, Game::Poe2) => POE2_DOUBLE_LINE_HEIGHT,
    };
    HeaderArtKeys {
        left: format!("{prefix}left"),
        middle: format!("{prefix}middle"),
        right: format!("{prefix}right"),
        height,
        separator: format!("itemsseparator{token}"),
    }
}

/// A badge icon and the markers that show it.
struct BadgeRule {
    aliases: &'static [&'static str],
    icon: &'static str,
}

/// Upstream `PoE` 1 `SetTooltipHeaderInfluence` priority order, after the Exarch and Eater pair.
const POE1_PRIMARY_RULES: &[BadgeRule] = &[
    BadgeRule {
        aliases: &["fractured"],
        icon: "fracturedicon",
    },
    BadgeRule {
        aliases: &["experimented"],
        icon: "experimentedicon",
    },
    BadgeRule {
        aliases: &["foulborn", "mutated", "breach"],
        icon: "breachicon",
    },
    BadgeRule {
        aliases: &["veiled"],
        icon: "veiledicon",
    },
    BadgeRule {
        aliases: &["exarch", "searing exarch"],
        icon: "exarchicon",
    },
    BadgeRule {
        aliases: &["eater", "eater of worlds"],
        icon: "eatericon",
    },
    BadgeRule {
        aliases: &["shaper"],
        icon: "shapericon",
    },
    BadgeRule {
        aliases: &["elder"],
        icon: "eldericon",
    },
    BadgeRule {
        aliases: &["crusader"],
        icon: "crusadericon",
    },
    BadgeRule {
        aliases: &["redeemer"],
        icon: "redeemericon",
    },
    BadgeRule {
        aliases: &["hunter"],
        icon: "huntericon",
    },
    BadgeRule {
        aliases: &["warlord"],
        icon: "warlordicon",
    },
    BadgeRule {
        aliases: &["vestigial"],
        icon: "vestigialicon",
    },
];

/// `PoE` 1 badges that show only when no primary badge does.
const POE1_FALLBACK_RULES: &[BadgeRule] = &[
    BadgeRule {
        aliases: &["synthesis", "synthesised"],
        icon: "synthesisicon",
    },
    BadgeRule {
        aliases: &["memory"],
        icon: "memoryicon",
    },
];

/// Upstream `PoE` 2 rules: only Desecrated and Mutated items show badges.
const POE2_RULES: &[BadgeRule] = &[
    BadgeRule {
        aliases: &["desecrated"],
        icon: "veileditemsymbol",
    },
    BadgeRule {
        aliases: &["mutated"],
        icon: "vaalitemicon",
    },
];

fn has_any(markers: &[String], aliases: &[&str]) -> bool {
    aliases
        .iter()
        .any(|alias| markers.iter().any(|marker| marker == alias))
}

fn rule_icons(
    markers: &[String],
    rules: &[BadgeRule],
    has_icon: &impl Fn(&str) -> bool,
) -> Vec<&'static str> {
    let mut icons = Vec::new();
    for rule in rules {
        if has_any(markers, rule.aliases) && has_icon(rule.icon) && !icons.contains(&rule.icon) {
            icons.push(rule.icon);
        }
        if icons.len() == MAX_FLANKING_BADGES {
            break;
        }
    }
    icons
}

fn poe1_icons(markers: &[String], has_icon: &impl Fn(&str) -> bool) -> Vec<&'static str> {
    // The Exarch and Eater pair beats Fractured and every other influence.
    if has_any(markers, &["exarch", "searing exarch"])
        && has_any(markers, &["eater", "eater of worlds"])
    {
        return ["exarchicon", "eatericon"]
            .into_iter()
            .filter(|icon| has_icon(icon))
            .collect();
    }
    let primary = rule_icons(markers, POE1_PRIMARY_RULES, has_icon);
    if !primary.is_empty() {
        return primary;
    }
    POE1_FALLBACK_RULES
        .iter()
        .find(|rule| has_any(markers, rule.aliases) && has_icon(rule.icon))
        .map_or_else(Vec::new, |rule| vec![rule.icon])
}

/// The icon keys of the left and right badges of an item header, from its influence and special
/// markers (upstream `SetTooltipHeaderInfluence`). One badge shows on both sides.
#[must_use]
pub fn flanking_badges(
    game: Game,
    markers: &[String],
    has_icon: impl Fn(&str) -> bool,
) -> (Option<String>, Option<String>) {
    let markers: Vec<String> = markers
        .iter()
        .map(|marker| marker.trim().to_lowercase())
        .collect();
    let icons = match game {
        Game::Poe1 => poe1_icons(&markers, &has_icon),
        Game::Poe2 => rule_icons(&markers, POE2_RULES, &has_icon),
    };
    let left = icons.first().map(|icon| (*icon).to_owned());
    let right = icons
        .get(1)
        .map(|icon| (*icon).to_owned())
        .or_else(|| left.clone());
    (left, right)
}

/// Item types that are weapons for the item type icon.
const WEAPON_TYPES: &[&str] = &[
    "Claw",
    "Crossbow",
    "Dagger",
    "Fishing Rod",
    "Flail",
    "One Handed Axe",
    "One Handed Mace",
    "One Handed Sword",
    "Rune Dagger",
    "Sceptre",
    "Spear",
    "Staff",
    "Talisman",
    "Trap",
    "Two Handed Axe",
    "Two Handed Mace",
    "Two Handed Sword",
    "Wand",
    "Warstaff",
];

fn slot_type_icon(name: &str) -> Option<&'static str> {
    Some(match name {
        "Amulet" => "icon_amulet",
        "Belt" => "icon_belt",
        "Body Armour" => "icon_body_armour",
        "Boots" => "icon_boots",
        "Bow" => "icon_bow",
        "Flask" | "Tincture" => "icon_flask",
        "Gloves" => "icon_gloves",
        "Helmet" => "icon_helmet",
        "Jewel" => "icon_jewel",
        "Quiver" => "icon_quiver",
        "Ring" => "icon_ring",
        "Shield" => "icon_shield",
        _ => return None,
    })
}

/// The `PoE` 1 item type icon key of a catalog item type, as upstream `itemTypeIcons`.
#[must_use]
pub fn item_type_icon(item_type: &str) -> Option<&'static str> {
    slot_type_icon(item_type).or_else(|| {
        (item_type.starts_with("One Hand")
            || item_type.starts_with("Two Hand")
            || WEAPON_TYPES.contains(&item_type))
        .then_some("icon_weapon")
    })
}

fn has_word(text: &str, words: &[&str]) -> bool {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .any(|part| words.iter().any(|word| part.eq_ignore_ascii_case(word)))
}

/// The `PoE` 2 item type icon key of a catalog item.
#[must_use]
pub fn poe2_item_type_icon(item_type: &str) -> Option<&'static str> {
    match item_type {
        "Ring" => Some("icon_ring_left"),
        "Focus" => Some("icon_shield"),
        "Charm" => Some("icon_flask"),
        _ => item_type_icon(item_type),
    }
}

/// The item type icon key of an item of the build.
#[must_use]
pub fn build_item_icon(game: Game, item: &BuildItemView) -> Option<&'static str> {
    if game == Game::Poe1 {
        return build_slot_icon(item);
    }
    match item.item_type.as_deref() {
        Some(kind) => poe2_item_type_icon(kind),
        None => build_slot_icon(item).map(|icon| {
            if icon == "icon_ring" {
                "icon_ring_left"
            } else {
                icon
            }
        }),
    }
}

fn build_slot_icon(item: &BuildItemView) -> Option<&'static str> {
    if item.is_jewel {
        return Some("icon_jewel");
    }
    let slot = item.compatible_slots.first().map_or("", String::as_str);
    if slot.starts_with("Weapon 1") || slot.starts_with("Weapon 2") {
        let hint = format!("{} {}", item.craft_state.base_name, item.title);
        return Some(if has_word(&hint, &["bow"]) {
            "icon_bow"
        } else if has_word(&hint, &["quiver"]) {
            "icon_quiver"
        } else if has_word(&hint, &["shield", "buckler"]) || slot.starts_with("Weapon 2") {
            "icon_shield"
        } else {
            "icon_weapon"
        });
    }
    if slot.starts_with("Ring ") {
        return Some("icon_ring");
    }
    if slot.starts_with("Flask ") || slot.starts_with("Charm ") {
        return Some("icon_flask");
    }
    slot_type_icon(slot)
}
