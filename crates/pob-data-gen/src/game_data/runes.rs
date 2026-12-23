//! Rune and soul core modifier tables of a game data bundle (`Data/ModRunes.lua` upstream).

use serde::{Deserialize, Serialize};

/// The modifier lines that one rune grants in one kind of item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuneSlotMods {
    /// Item type the lines apply to, for example `weapon`, `armour`, `caster`, or `boots`.
    pub slot: String,
    /// Augment type: `Rune` or `SoulCore`.
    pub kind: String,
    /// Modifier lines, for example `+14% to Fire Resistance`.
    pub lines: Vec<String>,
    /// Stat order of each line (`statOrder`). It sets the order of the lines on an item.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stat_order: Vec<f64>,
    /// Modifier lines that apply when bonded modifiers are active.
    pub bonded: Vec<String>,
    /// Stat order of each bonded line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonded_stat_order: Vec<f64>,
    /// Whether the rune can go in a unique or relic item (`canSocketInUniqueItems`).
    pub can_socket_in_unique_items: bool,
    /// Whether the rune can go in a ring, amulet, or belt (`canSocketInJewellery`).
    #[serde(rename = "can_socket_in_jewellery")]
    pub can_socket_in_jewelry: bool,
    /// Whether the rune can go in a rune slot of the character (`canSocketInChakraSlots`). No
    /// rune that is bound to its socket (`isSocketBound`) can.
    pub can_socket_in_chakra_slots: bool,
    /// Level that an item with the rune requires.
    pub req_level: u32,
    /// How many of the augment the character can use (`limit`). `None` for no limit.
    #[serde(deserialize_with = "Option::deserialize")]
    pub limit: Option<u32>,
    /// Name of the limit that the augment shares with other augments (`limitId`). `None` when
    /// the limit is of this augment only.
    #[serde(deserialize_with = "Option::deserialize")]
    pub limit_id: Option<String>,
}

/// A rune or soul core and its modifier lines per item type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuneDef {
    /// Rune name, for example `Desert Rune`.
    pub name: String,
    /// Base item metadata path, for example `Metadata/Items/SoulCores/RuneFire`.
    pub base_id: String,
    /// Modifier lines per item type.
    pub slots: Vec<RuneSlotMods>,
}

/// A rune or soul core of upstream `ModRunes.lua`, which has no base item ID.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpstreamRune {
    /// Rune name, for example `Desert Rune`.
    pub name: String,
    /// Modifier lines per item type.
    pub slots: Vec<RuneSlotMods>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Top,
    Rune,
    Slot,
    Bonded,
}

/// Returns the text of a line that holds only a quoted string, for example `"+20 to Life",`.
fn quoted_line(line: &str) -> Option<&str> {
    let inner = line.strip_prefix('"')?;
    let end = inner.rfind('"')?;
    // Lua escapes are not used in `ModRunes.lua`. Other keys such as `statOrder` start unquoted.
    (!inner[..end].contains('\\')).then(|| &inner[..end])
}

/// Reads a stat order list such as `statOrder = { 6445, 6445.1 },`.
fn stat_order(line: &str) -> Option<Result<Vec<f64>, String>> {
    let list = line.strip_prefix("statOrder = {")?;
    let list = list.trim_end_matches(',').trim().trim_end_matches('}');
    let parse = |n: &str| {
        n.trim()
            .parse()
            .map_err(|_| format!("bad statOrder {line}"))
    };
    Some(
        list.split(',')
            .filter(|n| !n.trim().is_empty())
            .map(parse)
            .collect(),
    )
}

/// Reads a Lua boolean value such as `true,`. Upstream leaves out keys that are false.
fn is_true(value: &str) -> bool {
    value.trim_end_matches(',').trim() == "true"
}

/// Returns the key of a table opener such as `["Desert Rune"] = {`.
fn table_key(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("[\"")?;
    let (key, tail) = rest.split_once("\"]")?;
    tail.trim().starts_with("= {").then_some(key)
}

/// The slot that the parser reads now.
fn current_slot(runes: &mut [UpstreamRune]) -> Result<&mut RuneSlotMods, String> {
    runes
        .last_mut()
        .and_then(|r| r.slots.last_mut())
        .ok_or_else(|| "line without a rune slot".to_owned())
}

fn top_line(runes: &mut Vec<UpstreamRune>, line: &str) -> Scope {
    let Some(name) = table_key(line) else {
        return Scope::Top;
    };
    runes.push(UpstreamRune {
        name: name.to_owned(),
        slots: Vec::new(),
    });
    Scope::Rune
}

fn rune_line(runes: &mut [UpstreamRune], line: &str) -> Result<Scope, String> {
    if let Some(slot) = table_key(line) {
        let rune = runes.last_mut().ok_or("slot without rune")?;
        rune.slots.push(RuneSlotMods {
            slot: slot.to_owned(),
            kind: String::new(),
            lines: Vec::new(),
            stat_order: Vec::new(),
            bonded: Vec::new(),
            bonded_stat_order: Vec::new(),
            can_socket_in_unique_items: false,
            can_socket_in_jewelry: false,
            can_socket_in_chakra_slots: false,
            req_level: 0,
            limit: None,
            limit_id: None,
        });
        return Ok(Scope::Slot);
    }
    Ok(if line.starts_with('}') {
        Scope::Top
    } else {
        Scope::Rune
    })
}

fn slot_line(runes: &mut [UpstreamRune], line: &str) -> Result<Scope, String> {
    let slot = current_slot(runes)?;
    if let Some(kind) = line.strip_prefix("type = \"") {
        kind.trim_end_matches([',', '"']).clone_into(&mut slot.kind);
    } else if let Some(mod_line) = quoted_line(line) {
        slot.lines.push(mod_line.to_owned());
    } else if let Some(order) = stat_order(line) {
        slot.stat_order = order?;
    } else if let Some(value) = line.strip_prefix("canSocketInUniqueItems = ") {
        slot.can_socket_in_unique_items = is_true(value);
    } else if let Some(value) = line.strip_prefix("canSocketInJewellery = ") {
        slot.can_socket_in_jewelry = is_true(value);
    } else if let Some(value) = line.strip_prefix("canSocketInChakraSlots = ") {
        slot.can_socket_in_chakra_slots = is_true(value);
    } else if let Some(value) = line.strip_prefix("levelReq = ") {
        let level = value.trim_end_matches(',');
        slot.req_level = level.parse().map_err(|_| format!("bad levelReq {value}"))?;
    } else if let Some(value) = line.strip_prefix("limit = ") {
        let limit = value.trim_end_matches(',');
        slot.limit = Some(limit.parse().map_err(|_| format!("bad limit {value}"))?);
    } else if let Some(value) = line.strip_prefix("limitId = \"") {
        slot.limit_id = Some(value.trim_end_matches([',', '"']).to_owned());
    } else if line.starts_with("bonded = {") {
        return Ok(Scope::Bonded);
    } else if line.starts_with('}') {
        return Ok(Scope::Rune);
    }
    Ok(Scope::Slot)
}

fn bonded_line(runes: &mut [UpstreamRune], line: &str) -> Result<Scope, String> {
    let slot = current_slot(runes)?;
    if let Some(mod_line) = quoted_line(line) {
        slot.bonded.push(mod_line.to_owned());
    } else if let Some(order) = stat_order(line) {
        slot.bonded_stat_order = order?;
    } else if line.starts_with('}') {
        return Ok(Scope::Slot);
    }
    Ok(Scope::Bonded)
}

/// Parses the text of `Data/ModRunes.lua`.
///
/// # Errors
///
/// Returns a message with the line number when the text does not have the generated layout.
pub fn parse_mod_runes(text: &str) -> Result<Vec<UpstreamRune>, String> {
    let mut runes: Vec<UpstreamRune> = Vec::new();
    let mut scope = Scope::Top;
    for (number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        scope = match scope {
            Scope::Top => Ok(top_line(&mut runes, line)),
            Scope::Rune => rune_line(&mut runes, line),
            Scope::Slot => slot_line(&mut runes, line),
            Scope::Bonded => bonded_line(&mut runes, line),
        }
        .map_err(|err| format!("ModRunes.lua line {}: {err}", number + 1))?;
    }
    if scope != Scope::Top {
        return Err("ModRunes.lua ends inside a table".to_owned());
    }
    Ok(runes)
}
