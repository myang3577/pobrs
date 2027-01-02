//! Listings of the fetch API as item text that the item parser reads
//! (`TradeQueryRequests:FetchResultBlock`).

mod item;
mod sort;

use pob_core::Game;
use pob_core::item::escape_ggg_string;
use serde_json::Value;

pub use self::item::{
    ListedDamage, ListedItem, ListedLine, ListedMod, ListedModKind, ListedRarity,
};
pub use self::sort::{TradeSortMode, sort_listings};

/// The asking price of a listing.
#[derive(Debug, Clone, PartialEq)]
pub struct TradePrice {
    /// Number of currency items.
    pub amount: f64,
    /// Short trade ID of the currency, for example `divine`.
    pub currency: String,
    /// Kind of price, for example `~price` or `~b/o`.
    pub kind: String,
}

/// The numbers of an item that are not in its mods. `None` for a number that the item does not
/// have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListingNumbers {
    /// The item level.
    pub item_level: Option<u64>,
    /// The level of a gem.
    pub gem_level: Option<u64>,
    /// The quality in percent.
    pub quality: Option<u64>,
    /// The number of items in the stack.
    pub stack_size: Option<u64>,
}

/// One item that a player sells.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeListing {
    /// ID of the listing.
    pub id: String,
    /// The item as item text.
    pub item_text: String,
    /// The item as the trade site shows it.
    pub item: ListedItem,
    /// The levels, the quality, and the size of the stack of the item.
    pub numbers: ListingNumbers,
    /// The asking price, if the seller set one.
    pub price: Option<TradePrice>,
    /// The time when the item was listed, such as `2026-12-08T22:31:05Z`.
    pub listed_at: Option<String>,
    /// Message that buys the item in game.
    pub whisper: Option<String>,
    /// Account name of the seller.
    pub seller: String,
    /// Sum of the weighted stat group of the search. It is 0 for a search without one.
    pub weight: f64,
}

impl TradeListing {
    /// The whisper that buys the item in game, for a listing that has one and is not an instant
    /// buyout. The buyer of another listing finds it on the trade site.
    #[must_use]
    pub fn whisper_to_copy(&self) -> Option<&str> {
        let buyout = self
            .price
            .as_ref()
            .is_some_and(|price| price.kind == "~b/o");
        self.whisper.as_deref().filter(|_| !buyout)
    }
}

/// The `frameType` of a gem. The trade site gives no rarity for it.
const GEM_FRAME: u64 = 4;

/// Trade API keys of the `PoE` 1 influences, in the order of `itemLib.influenceInfo.all`, with the
/// line of the item text.
const POE1_INFLUENCES: [(&str, &str); 8] = [
    ("shaper", "Shaper Item"),
    ("elder", "Elder Item"),
    ("warlord", "Warlord Item"),
    ("hunter", "Hunter Item"),
    ("crusader", "Crusader Item"),
    ("redeemer", "Redeemer Item"),
    ("searing", "Searing Exarch Item"),
    ("tangled", "Eater of Worlds Item"),
];

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn is_true(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A JSON number or numeric text as text.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The first value of a property or requirement (`values[1][1]`).
fn first_value(property: &Value) -> Option<String> {
    let values = property.get("values")?.as_array()?;
    scalar(values.first()?.as_array()?.first()?)
}

/// A mod line with its flags as `{flag}` markers. Old answers have plain text lines.
fn mod_line(line: &Value) -> String {
    let Some(description) = text(line, "description") else {
        return line.as_str().map_or_else(String::new, escape_ggg_string);
    };
    let mut out = String::new();
    if let Some(flags) = line.get("flags").and_then(Value::as_object) {
        for (name, flag) in flags {
            if flag.as_bool().unwrap_or(false) {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
    }
    out.push_str(&escape_ggg_string(description));
    out
}

/// The sum of the weighted stat group in the first pseudo mod (`Sum: 178`).
fn weight(item: &Value) -> f64 {
    let Some(first) = list(item, "pseudoMods").first() else {
        return 0.0;
    };
    let line = text(first, "description").or_else(|| first.as_str());
    line.and_then(|line| line.split_once("Sum: "))
        .and_then(|(_, sum)| sum.trim().parse().ok())
        .unwrap_or(0.0)
}

/// `Rarity`, the name if the item has one, and the base type.
fn header_lines(item: &Value) -> Vec<String> {
    let mut lines = vec![format!(
        "Rarity: {}",
        text(item, "rarity").unwrap_or_default()
    )];
    // Magic items have no name: the type line holds the whole name.
    if let Some(name) = text(item, "name").filter(|name| !name.is_empty()) {
        lines.push(name.to_owned());
    }
    lines.push(text(item, "typeLine").unwrap_or_default().to_owned());
    lines
}

/// The mod lines, after the `Implicits:` count of the mods before the explicit mods.
fn push_mods(lines: &mut Vec<String>, item: &Value, implicit_groups: &[(&str, &str)]) {
    let implicits: usize = implicit_groups
        .iter()
        .map(|(key, _)| list(item, key).len())
        .sum::<usize>()
        + list(item, "implicitMods").len();
    lines.push(format!("Implicits: {implicits}"));
    for (key, prefix) in implicit_groups {
        for line in list(item, key) {
            lines.push(format!("{prefix}{}", mod_line(line)));
        }
    }
    for key in ["implicitMods", "explicitMods"] {
        lines.extend(list(item, key).iter().map(mod_line));
    }
}

/// `PoE` 1 item text. The parser must know each property line, or it reads the lines after it as
/// mods.
fn poe1_item_text(item: &Value) -> String {
    let mut lines = header_lines(item);
    for property in list(item, "properties") {
        let name = escape_ggg_string(text(property, "name").unwrap_or_default());
        lines.push(match first_value(property) {
            Some(value) => format!("{name}: {value}"),
            None => name,
        });
    }
    if let Some(level) = item.get("ilvl").and_then(scalar) {
        lines.push(format!("Item Level: {level}"));
    }
    let sockets = list(item, "sockets");
    if !sockets.is_empty() {
        let colours: Vec<&str> = sockets
            .iter()
            .map(|socket| text(socket, "sColour").unwrap_or_default())
            .collect();
        lines.push(format!("Sockets: {}", colours.join("-")));
    }
    push_mods(
        &mut lines,
        item,
        &[("enchantMods", "{enchant}"), ("scourgeMods", "{scourge}")],
    );
    let influences = item.get("influences");
    for (key, line) in POE1_INFLUENCES {
        if influences.is_some_and(|influences| is_true(influences, key)) || is_true(item, key) {
            lines.push(line.to_owned());
        }
    }
    if is_true(item, "duplicated") {
        lines.push("Mirrored".to_owned());
    }
    if is_true(item, "corrupted") {
        lines.push("Corrupted".to_owned());
    }
    lines.join("\n")
}

/// `PoE` 2 item text, with the properties that the `PoE` 2 parser reads.
fn poe2_item_text(item: &Value) -> String {
    let property = |wanted: &str| {
        list(item, "properties").iter().find_map(|property| {
            let name = escape_ggg_string(text(property, "name").unwrap_or_default());
            (name == wanted).then(|| first_value(property)).flatten()
        })
    };
    let mut lines = header_lines(item);
    for (name, line) in [
        ("Charm Slots", "Charm Slots"),
        ("Spirit", "Spirit"),
        ("Armour", "Armour"),
        ("Evasion Rating", "Evasion"),
        ("Energy Shield", "Energy Shield"),
    ] {
        if let Some(value) = property(name) {
            lines.push(format!("{line}: {value}"));
        }
    }
    if let Some(level) = item.get("ilvl").and_then(scalar) {
        lines.push(format!("Item Level: {level}"));
    }
    if let Some(quality) = property("Quality") {
        // `+20%` is 20.
        lines.push(format!(
            "Quality: {}",
            quality.trim_start_matches('+').trim_end_matches('%')
        ));
    }
    let sockets = list(item, "sockets");
    if !sockets.is_empty() {
        lines.push(format!("Sockets: {}", vec!["S"; sockets.len()].join(" ")));
    }
    let level = list(item, "requirements")
        .iter()
        .find(|requirement| text(requirement, "name") == Some("Level"))
        .and_then(first_value);
    if let Some(level) = level {
        lines.push(format!("LevelReq: {level}"));
    }
    for name in ["Radius", "Limited to"] {
        if let Some(value) = property(name) {
            lines.push(format!("{name}: {value}"));
        }
    }
    push_mods(
        &mut lines,
        item,
        &[
            ("enchantMods", "{enchant}"),
            ("runeMods", "{enchant}{rune}"),
        ],
    );
    if is_true(item, "mirrored") {
        lines.push("Mirrored".to_owned());
    }
    if is_true(item, "doubleCorrupted") {
        lines.push("Twice Corrupted".to_owned());
    } else if is_true(item, "corrupted") {
        lines.push("Corrupted".to_owned());
    }
    if is_true(item, "sanctified") {
        lines.push("Sanctified".to_owned());
    }
    lines.join("\n")
}

/// The numbers of an item that a search can show next to its price.
fn numbers(item: &Value) -> ListingNumbers {
    let property = |wanted: &str| {
        let mut properties = list(item, "properties").iter();
        let property = properties.find(|property| {
            escape_ggg_string(text(property, "name").unwrap_or_default()) == wanted
        })?;
        // A value such as `+20%` or `21 (Max)`.
        let value = first_value(property)?;
        let number = value.trim_start_matches('+');
        let end = number.find(|c: char| !c.is_ascii_digit());
        number[..end.unwrap_or(number.len())].parse().ok()
    };
    let is_gem = item.get("frameType").and_then(Value::as_u64) == Some(GEM_FRAME);
    ListingNumbers {
        // The trade site has 0 for an item without a level.
        item_level: item
            .get("ilvl")
            .and_then(Value::as_u64)
            .filter(|level| *level > 0),
        gem_level: property("Level").filter(|_| is_gem),
        quality: property("Quality"),
        stack_size: item.get("stackSize").and_then(Value::as_u64),
    }
}

/// The listing of one entry of the `result` list of a fetch answer. Entries of listings that the
/// site no longer has are `null`.
pub(super) fn parse_listing(game: Game, entry: &Value) -> Option<TradeListing> {
    let item = entry.get("item")?;
    let listing = entry.get("listing");
    let price = listing
        .and_then(|listing| listing.get("price"))
        .and_then(|price| {
            Some(TradePrice {
                amount: price.get("amount")?.as_f64()?,
                currency: text(price, "currency")?.to_owned(),
                kind: text(price, "type").unwrap_or_default().to_owned(),
            })
        });
    let item_text = match game {
        Game::Poe1 => poe1_item_text(item),
        Game::Poe2 => poe2_item_text(item),
    };
    Some(TradeListing {
        id: text(entry, "id")?.to_owned(),
        item_text,
        item: item::parse_listed_item(game, item),
        numbers: numbers(item),
        price,
        listed_at: listing
            .and_then(|listing| text(listing, "indexed"))
            .map(str::to_owned),
        whisper: listing
            .and_then(|listing| text(listing, "whisper"))
            .map(str::to_owned),
        seller: listing
            .and_then(|listing| listing.get("account"))
            .and_then(|account| text(account, "name"))
            .unwrap_or_default()
            .to_owned(),
        weight: weight(item),
    })
}

#[cfg(test)]
mod item_formats_tests;
#[cfg(test)]
mod item_tests;
#[cfg(test)]
mod tests;
