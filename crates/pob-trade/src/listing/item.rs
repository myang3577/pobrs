//! The item of a listing as the trade site shows it: with the tier and the possible values of each
//! mod, which the item text of Path of Building does not have.

/// How the game shows the name of an item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ListedRarity {
    /// White.
    #[default]
    Normal,
    /// Blue.
    Magic,
    /// Yellow.
    Rare,
    /// Orange, also for an item with a foil look.
    Unique,
    /// A skill gem or a support gem.
    Gem,
    /// Currency and other items that stack.
    Currency,
    /// Each other item, such as a divination card.
    Other,
}

/// The item of a listing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListedItem {
    /// The color of the name.
    pub rarity: ListedRarity,
    /// The name of a rare or a unique item.
    pub name: Option<String>,
    /// The base type. For a magic item, it has the words of the affixes too.
    pub base: String,
    /// The properties, such as `Armour: 1200`, in the order of the game.
    pub properties: Vec<ListedLine>,
    /// The damage per second of a weapon.
    pub damage: Option<ListedDamage>,
    /// The requirements, such as `Level: 60`.
    pub requirements: Vec<ListedLine>,
    /// The sockets, such as `G-G-W W` in `PoE` 1 and `S S` in `PoE` 2.
    pub sockets: Option<String>,
    /// The item level. `None` for an item without one.
    pub item_level: Option<u64>,
    /// The mods in the order of the game: enchantments and runes, implicits, and explicits.
    pub mods: Vec<ListedMod>,
    /// What else is special about the item, such as `Corrupted`, `Mirrored`, or `Shaper Item`.
    pub states: Vec<&'static str>,
}

/// A property or a requirement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListedLine {
    /// The name of the property.
    pub label: String,
    /// Empty for a line that is only a label, such as the class of a weapon.
    pub value: String,
    /// Whether the mods or the quality of the item change the value.
    pub is_augmented: bool,
}

/// The damage per second of a weapon.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ListedDamage {
    /// All damage.
    pub total: f64,
    /// The physical part.
    pub physical: f64,
    /// The elemental part.
    pub elemental: f64,
}

/// A mod of a listed item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListedMod {
    /// Where the mod comes from.
    pub kind: ListedModKind,
    /// The line of the mod. A mod with more than one line has line breaks.
    pub text: String,
    /// The tier, such as `P2` for a prefix and `S3` for a suffix. A line of two mods has both, such
    /// as `P5 + P2`. `None` for a mod without tiers.
    pub tier: Option<String>,
    /// The lowest and the highest values, such as `85–99`. `None` when the mod has only one value.
    pub range: Option<String>,
    /// The ID of the trade stat, such as `explicit.stat_3299347043`.
    pub stat: Option<String>,
}

/// Where a mod comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ListedModKind {
    /// An enchantment.
    Enchant,
    /// A rune or another augment in a socket (`PoE` 2).
    Rune,
    /// A mod of the base.
    Implicit,
    /// A prefix, a suffix, or a mod of a unique item.
    #[default]
    Explicit,
    /// An explicit mod that no craft can change.
    Fractured,
    /// A mod of the crafting bench.
    Crafted,
    /// A mod from the Well of Souls (`PoE` 2).
    Desecrated,
    /// A mod of the Scourge league (`PoE` 1).
    Scourge,
    /// A mod that a corruption changed, such as the one of a Foulborn unique item.
    Mutated,
}
