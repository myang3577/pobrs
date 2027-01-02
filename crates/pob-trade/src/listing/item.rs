//! The item of a listing as the trade site shows it: with the tier and the possible values of each
//! mod, which the item text of Path of Building does not have.

use pob_core::Game;
use pob_core::item::escape_ggg_string;
use serde_json::Value;

use super::{GEM_FRAME, POE1_INFLUENCES, is_true, list, scalar, text};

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

/// `displayMode` of a property whose `name` has `{0}`, `{1}`, ... value slots.
const PLACEHOLDER_DISPLAY_MODE: u64 = 3;

/// Trade API mod arrays in game display order, with the default kind for each array.
const MOD_LISTS: [(&str, ListedModKind); 14] = [
    ("enchantMods", ListedModKind::Enchant),
    ("runeMods", ListedModKind::Rune),
    ("scourgeMods", ListedModKind::Scourge),
    ("utilityMods", ListedModKind::Implicit),
    ("implicitMods", ListedModKind::Implicit),
    ("fracturedMods", ListedModKind::Fractured),
    ("explicitMods", ListedModKind::Explicit),
    ("mutatedMods", ListedModKind::Mutated),
    ("desecratedMods", ListedModKind::Desecrated),
    ("craftedMods", ListedModKind::Crafted),
    ("veiledMods", ListedModKind::Explicit),
    ("crucibleMods", ListedModKind::Explicit),
    ("ultimatumMods", ListedModKind::Explicit),
    ("bondedMods", ListedModKind::Explicit),
];

/// Mod flags that override the array's default kind when explicit mods carry mixed kinds.
const MOD_FLAGS: [(&str, ListedModKind); 7] = [
    ("fractured", ListedModKind::Fractured),
    ("crafted", ListedModKind::Crafted),
    ("desecrated", ListedModKind::Desecrated),
    ("scourge", ListedModKind::Scourge),
    ("mutated", ListedModKind::Mutated),
    ("enchant", ListedModKind::Enchant),
    ("rune", ListedModKind::Rune),
];

/// Reads the `item` object of a trade fetch answer. Missing or unknown fields degrade cleanly so
/// the listing is never dropped.
pub(super) fn parse_listed_item(game: Game, item: &Value) -> ListedItem {
    let properties = list(item, "properties")
        .iter()
        .chain(list(item, "additionalProperties"))
        .filter_map(parse_line)
        .collect();
    let requirements = list(item, "requirements")
        .iter()
        .filter_map(parse_line)
        .collect();
    let mods = MOD_LISTS
        .iter()
        .flat_map(|&(key, default_kind)| {
            list(item, key)
                .iter()
                .filter_map(move |line| parse_mod(line, default_kind))
        })
        .collect();
    ListedItem {
        rarity: rarity(item),
        name: text(item, "name")
            .filter(|name| !name.is_empty())
            .map(escape_ggg_string),
        base: text(item, "typeLine")
            .filter(|line| !line.is_empty())
            .or_else(|| text(item, "baseType"))
            .map_or_default(escape_ggg_string),
        properties,
        damage: damage(item),
        requirements,
        sockets: sockets(game, item),
        // The trade site sends 0 for an item without an item level.
        item_level: item
            .get("ilvl")
            .and_then(Value::as_u64)
            .filter(|level| *level > 0),
        mods,
        states: states(item),
    }
}

fn rarity(item: &Value) -> ListedRarity {
    if let Some(frame) = item.get("frameType").and_then(Value::as_u64) {
        return match frame {
            0 => ListedRarity::Normal,
            1 => ListedRarity::Magic,
            2 => ListedRarity::Rare,
            3 | 9 => ListedRarity::Unique,
            GEM_FRAME => ListedRarity::Gem,
            5 => ListedRarity::Currency,
            _ => text(item, "rarity")
                .and_then(rarity_by_name)
                .unwrap_or(ListedRarity::Other),
        };
    }
    text(item, "rarity")
        .filter(|name| !name.is_empty())
        .or_else(|| text(item, "frameTypeId").filter(|name| !name.is_empty()))
        .map_or(ListedRarity::Normal, |name| {
            rarity_by_name(name).unwrap_or(ListedRarity::Other)
        })
}

fn rarity_by_name(name: &str) -> Option<ListedRarity> {
    if name.eq_ignore_ascii_case("normal") {
        Some(ListedRarity::Normal)
    } else if name.eq_ignore_ascii_case("magic") {
        Some(ListedRarity::Magic)
    } else if name.eq_ignore_ascii_case("rare") {
        Some(ListedRarity::Rare)
    } else if name.eq_ignore_ascii_case("unique") {
        Some(ListedRarity::Unique)
    } else if name.eq_ignore_ascii_case("gem") {
        Some(ListedRarity::Gem)
    } else if name.eq_ignore_ascii_case("currency") {
        Some(ListedRarity::Currency)
    } else {
        None
    }
}

fn parse_line(entry: &Value) -> Option<ListedLine> {
    let name = escape_ggg_string(text(entry, "name").unwrap_or_default());
    let values: Vec<(String, Option<u64>)> = list(entry, "values")
        .iter()
        .filter_map(|pair| {
            let pair = pair.as_array()?;
            let value = escape_ggg_string(&scalar(pair.first()?)?);
            let color = pair.get(1).and_then(Value::as_u64);
            Some((value, color))
        })
        .collect();
    // Color 1 is augmented; 4..=7 are fire, cold, lightning, and chaos damage.
    let is_augmented = values
        .iter()
        .any(|(_, color)| matches!(color, Some(1 | 4..=7)));
    let display_mode = entry.get("displayMode").and_then(Value::as_u64);
    let uses_placeholders = !values.is_empty()
        && (display_mode == Some(PLACEHOLDER_DISPLAY_MODE) || name.contains("{0}"));
    let (label, value) = if let Some(label) = name.strip_suffix(": {0}")
        && let Some((value, _)) = values.first()
    {
        (label.to_owned(), value.clone())
    } else if uses_placeholders {
        (fill_placeholders(&name, &values), String::new())
    } else {
        let joined = values
            .into_iter()
            .map(|(value, _)| value)
            .collect::<Vec<_>>()
            .join(", ");
        (name, joined)
    };
    if label.is_empty() && value.is_empty() {
        return None;
    }
    Some(ListedLine {
        label,
        value,
        is_augmented,
    })
}

/// Replaces `{0}`, `{1}`, ... in `template` with the matching entries of `values`.
fn fill_placeholders(template: &str, values: &[(String, Option<u64>)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        if let Some((digits, tail)) = after.split_once('}')
            && let Ok(index) = digits.parse::<usize>()
            && let Some((value, _)) = values.get(index)
        {
            out.push_str(value);
            rest = tail;
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn damage(item: &Value) -> Option<ListedDamage> {
    let extended = item.get("extended")?;
    let total = extended.get("dps")?.as_f64()?;
    if !total.is_finite() || total <= 0.0 {
        return None;
    }
    Some(ListedDamage {
        total,
        physical: extended.get("pdps").and_then(Value::as_f64).unwrap_or(0.0),
        elemental: extended.get("edps").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

fn sockets(game: Game, item: &Value) -> Option<String> {
    let sockets = list(item, "sockets");
    if sockets.is_empty() {
        return None;
    }
    if game == Game::Poe2 {
        return Some(vec!["S"; sockets.len()].join(" "));
    }
    let mut out = String::new();
    let mut last_group = None;
    for socket in sockets {
        let group = socket.get("group").and_then(Value::as_u64).unwrap_or(0);
        if let Some(prev) = last_group {
            out.push(if group == prev { '-' } else { ' ' });
        }
        out.push_str(
            text(socket, "sColour")
                .filter(|colour| !colour.is_empty())
                .unwrap_or("S"),
        );
        last_group = Some(group);
    }
    Some(out)
}

fn parse_mod(line: &Value, default_kind: ListedModKind) -> Option<ListedMod> {
    if let Some(raw) = line.as_str() {
        return Some(ListedMod {
            kind: default_kind,
            text: escape_ggg_string(raw),
            tier: None,
            range: None,
            stat: None,
        });
    }
    let description = text(line, "description")?;
    let mods = list(line, "mods");
    let tiers: Vec<&str> = mods
        .iter()
        .filter_map(|entry| text(entry, "tier").filter(|tier| !tier.is_empty()))
        .collect();
    let tier = (!tiers.is_empty()).then(|| tiers.join(" + "));
    // Two mods on one line show their sum, so neither mod's range belongs to the shown value.
    let range = (mods.len() == 1)
        .then(|| format_magnitudes(list(&mods[0], "magnitudes")))
        .flatten();
    let stat = text(line, "hash")
        .map(|hash| hash.strip_prefix("stat.").unwrap_or(hash))
        .filter(|stat| !stat.is_empty())
        .map(str::to_owned);
    Some(ListedMod {
        kind: mod_kind(line, default_kind),
        text: escape_ggg_string(description),
        tier,
        range,
        stat,
    })
}

fn mod_kind(line: &Value, default: ListedModKind) -> ListedModKind {
    if let Some(flags) = line.get("flags").and_then(Value::as_object) {
        for (name, kind) in MOD_FLAGS {
            if flags.get(name).and_then(Value::as_bool).unwrap_or(false) {
                return kind;
            }
        }
    }
    match text(line, "domain") {
        Some("enchant") => ListedModKind::Enchant,
        Some("rune") => ListedModKind::Rune,
        Some("implicit") => ListedModKind::Implicit,
        Some("explicit") => ListedModKind::Explicit,
        Some("fractured") => ListedModKind::Fractured,
        Some("crafted") => ListedModKind::Crafted,
        Some("desecrated") => ListedModKind::Desecrated,
        Some("scourge") => ListedModKind::Scourge,
        Some("mutated") => ListedModKind::Mutated,
        _ => default,
    }
}

fn same_number(left: &str, right: &str) -> bool {
    left == right
        || left
            .parse::<f64>()
            .ok()
            .zip(right.parse::<f64>().ok())
            .is_some_and(|(a, b)| a.total_cmp(&b).is_eq())
}

fn format_magnitudes(magnitudes: &[Value]) -> Option<String> {
    let pairs: Vec<(String, String)> = magnitudes
        .iter()
        .filter_map(|entry| {
            let min = entry.get("min").and_then(scalar)?;
            let max = entry.get("max").and_then(scalar)?;
            Some((min, max))
        })
        .collect();
    if pairs.is_empty() || pairs.iter().all(|(min, max)| same_number(min, max)) {
        return None;
    }
    let formatted: Vec<String> = pairs
        .into_iter()
        .map(|(min, max)| {
            if same_number(&min, &max) {
                min
            } else {
                format!("{min}\u{2013}{max}")
            }
        })
        .collect();
    Some(formatted.join(", "))
}

fn states(item: &Value) -> Vec<&'static str> {
    let mut out = Vec::new();
    if item.get("identified").and_then(Value::as_bool) == Some(false) {
        out.push("Unidentified");
    }
    if is_true(item, "doubleCorrupted") {
        out.push("Twice Corrupted");
    } else if is_true(item, "corrupted") {
        out.push("Corrupted");
    }
    if is_true(item, "mirrored") || is_true(item, "duplicated") {
        out.push("Mirrored");
    }
    if is_true(item, "sanctified") {
        out.push("Sanctified");
    }
    if is_true(item, "split") {
        out.push("Split");
    }
    if is_true(item, "fractured") {
        out.push("Fractured Item");
    }
    if is_true(item, "synthesised") {
        out.push("Synthesised Item");
    }
    let influences = item.get("influences");
    for (key, label) in POE1_INFLUENCES {
        if influences.is_some_and(|group| is_true(group, key)) || is_true(item, key) {
            out.push(label);
        }
    }
    out
}
