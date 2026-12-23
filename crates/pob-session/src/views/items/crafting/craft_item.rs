//! The new item of the Craft Item dialog of upstream `ItemsTab` (`ItemsTabClass:CraftItem`):
//! Rarity (with Name for rare and unique items), Type, and Base.

use std::cmp::Ordering;

use pob_build::BaseItemOption;
use pob_core::Game;

/// A rarity of upstream `rarityDropList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftRarity {
    /// Normal.
    Normal,
    /// Magic.
    Magic,
    /// Rare.
    #[default]
    Rare,
    /// Unique.
    Unique,
    /// Relic.
    Relic,
}

impl CraftRarity {
    /// The rarities in the order of the drop-down.
    pub const ALL: [Self; 5] = [
        Self::Normal,
        Self::Magic,
        Self::Rare,
        Self::Unique,
        Self::Relic,
    ];

    /// The label of the drop-down entry.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Magic => "Magic",
            Self::Rare => "Rare",
            Self::Unique => "Unique",
            Self::Relic => "Relic",
        }
    }

    /// The value of the `Rarity:` line of item text.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Magic => "MAGIC",
            Self::Rare => "RARE",
            Self::Unique => "UNIQUE",
            Self::Relic => "RELIC",
        }
    }

    /// Whether a new item of the rarity has a name line, which the Name field gives.
    #[must_use]
    pub const fn has_title(self) -> bool {
        matches!(self, Self::Rare | Self::Unique | Self::Relic)
    }
}

/// The choices of the Craft Item dialog, which it keeps for the next item, as upstream does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CraftChoice {
    /// The rarity.
    pub rarity: CraftRarity,
    /// The name of a rare, unique, or relic item.
    pub name: String,
    /// The entry of the Type list.
    pub item_type: String,
    /// The label of the base.
    pub base: String,
}

/// The entry of the Type list of `base`: its item type and its sub type, if any.
#[must_use]
pub fn base_type(base: &BaseItemOption) -> String {
    match &base.sub_type {
        Some(sub_type) => format!("{}: {sub_type}", base.item_type),
        None => base.item_type.clone(),
    }
}

/// The sorted entries of the Type list.
#[must_use]
pub fn base_types(bases: &[BaseItemOption]) -> Vec<String> {
    let mut types: Vec<String> = bases.iter().map(base_type).collect();
    types.sort();
    types.dedup();
    types
}

/// The bases of `item_type` in the Craft Item menu order.
#[must_use]
pub fn bases_of_type<'a>(
    bases: &'a [BaseItemOption],
    item_type: &str,
    game: Game,
) -> Vec<&'a BaseItemOption> {
    let mut found: Vec<&BaseItemOption> = bases
        .iter()
        .filter(|base| base_type(base) == item_type)
        .collect();
    found.sort_by(|left, right| {
        let by_name = match game {
            Game::Poe1 => Ordering::Equal,
            Game::Poe2 => left.name.cmp(&right.name),
        };
        by_name
            .then_with(|| right.req_level.cmp(&left.req_level))
            .then_with(|| label_order(&left.label, &right.label))
    });
    found
}

/// The order of two labels without case, then with it.
fn label_order(left: &str, right: &str) -> Ordering {
    left.to_lowercase()
        .cmp(&right.to_lowercase())
        .then_with(|| left.cmp(right))
}

/// The entry of `options` that is `value`, or the first one when `value` is not in them.
#[must_use]
pub fn chosen_entry<'a>(options: &'a [String], value: &str) -> Option<&'a String> {
    options
        .iter()
        .find(|option| *option == value)
        .or_else(|| options.first())
}

/// The types of each game whose rare items become magic.
const fn magic_types(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &["Flask", "Tincture"],
        Game::Poe2 => &["Charm", "Flask", "Prospero's Coin"],
    }
}

/// The type of each game whose new items are always normal.
const fn normal_type(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Viscera",
        Game::Poe2 => "Transcendent Limb",
    }
}

/// The rarity of a new item of `base` in `game`: a rare flask, tincture (`PoE` 1), charm, or
/// Prospero's Coin (`PoE` 2) is magic, and a viscera (`PoE` 1) or transcendent limb (`PoE` 2) is
/// normal.
#[must_use]
pub fn crafted_rarity(game: Game, base: &BaseItemOption, rarity: CraftRarity) -> CraftRarity {
    if base.item_type == normal_type(game) {
        return CraftRarity::Normal;
    }
    let charm_jewel = base.item_type == "Jewel" && base.sub_type.as_deref() == Some("Charm");
    let magic_only = magic_types(game).contains(&base.item_type.as_str()) || charm_jewel;
    if magic_only && rarity == CraftRarity::Rare {
        return CraftRarity::Magic;
    }
    rarity
}

/// The item text of a new item of `base` in `game` with `rarity` and `name`: its rarity, name
/// ("New Item" when empty), base, the crafted flag of a magic or rare item, and the lines of the
/// base (quality, sockets, and implicit modifiers).
#[must_use]
pub fn crafted_item_text(
    game: Game,
    base: &BaseItemOption,
    rarity: CraftRarity,
    name: &str,
) -> String {
    let shown = crafted_rarity(game, base, rarity);
    let mut lines = vec![format!("Rarity: {}", shown.text())];
    if shown.has_title() {
        let trimmed = name.trim();
        lines.push(if trimmed.is_empty() {
            "New Item".to_owned()
        } else {
            trimmed.to_owned()
        });
    }
    lines.push(base.name.clone());
    if base.shares_name
        && let Some(id) = &base.base_id
    {
        lines.push(format!("Base Type Id: {id}"));
    }
    // Upstream crafts a new magic or rare item from its affix drop-downs.
    if matches!(shown, CraftRarity::Magic | CraftRarity::Rare) {
        lines.push("Crafted: true".to_owned());
    }
    lines.extend(base.lines.iter().cloned());
    lines.join("\n")
}

/// Whether upstream opens the text of the new item for an edit: for a unique or a relic.
#[must_use]
pub fn needs_text_edit(game: Game, base: &BaseItemOption, rarity: CraftRarity) -> bool {
    matches!(
        crafted_rarity(game, base, rarity),
        CraftRarity::Unique | CraftRarity::Relic
    )
}
