//! Modifier line wording that the shared parser does not read yet, read here for the calculation.

use pob_core::mod_db::{Mod, ModType, ModValue};

use crate::mod_parser::{ParseResult, parse_mod_with_source};

/// Wording of the global defence line, and the spelling the parser reads.
const GLOBAL_DEFENCES: &str = "global armour, evasion and energy shield";

/// A modifier that scales one equipped item slot only.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SlotInc {
    /// Slot name, for example `Body Armour`.
    pub slot: &'static str,
    /// Defence stat names that the increase applies to.
    pub stats: &'static [&'static str],
    /// Increase in percent. Negative for `reduced`.
    pub value: f64,
}

/// Parses a line, with the wording fixes of this module.
pub(super) fn parse_line(line: &str, source: &str) -> ParseResult {
    let lower = line.trim().to_lowercase();
    if lower == "maximum life is 1" {
        let mut flag = Mod::flag("ChaosInoculation");
        flag.source = Some(source.to_owned());
        return ParseResult {
            mods: vec![flag],
            unparsed_remainder: None,
        };
    }
    if lower.contains(GLOBAL_DEFENCES) {
        return parse_mod_with_source(&lower.replace(GLOBAL_DEFENCES, "defences"), source);
    }
    parse_mod_with_source(line, source)
}

/// Parses a line that ends in ` per Socket filled` and scales its values by `sockets`.
///
/// Returns `None` when the line has another wording.
pub(super) fn parse_per_socket(line: &str, source: &str, sockets: u32) -> Option<ParseResult> {
    let stem = line.trim().strip_suffix(" per Socket filled")?;
    let mut result = parse_line(stem, source);
    let count = f64::from(sockets);
    for m in &mut result.mods {
        if let ModValue::Number(n) = &mut m.value {
            *n *= count;
        }
        if m.mod_type == ModType::More {
            m.value = ModValue::Number(m.value.as_number().unwrap_or(0.0));
        }
    }
    Some(result)
}

/// Reads `N% increased Armour from Equipped Body Armour` and similar lines.
pub(super) fn parse_slot_inc(line: &str) -> Option<SlotInc> {
    let lower = line.trim().to_lowercase();
    let (head, slot_text) = lower.split_once(" from equipped ")?;
    let (amount, rest) = head.split_once("% ")?;
    let sign = match rest.split_once(' ')?.0 {
        "increased" => 1.0,
        "reduced" => -1.0,
        _ => return None,
    };
    let stat_text = rest.split_once(' ')?.1;
    let stats: &'static [&'static str] = match stat_text {
        "armour" => &["Armour"],
        "evasion rating" | "evasion" => &["Evasion"],
        "energy shield" => &["EnergyShield"],
        "armour and evasion" | "armour and evasion rating" => &["ArmourAndEvasion"],
        "armour, evasion and energy shield" => &["Armour", "Evasion", "EnergyShield"],
        _ => return None,
    };
    let slot = match slot_text {
        "body armour" => "Body Armour",
        "helmet" => "Helmet",
        "gloves" => "Gloves",
        "boots" => "Boots",
        "shield" | "focus" | "buckler" => "Weapon 2",
        _ => return None,
    };
    Some(SlotInc {
        slot,
        stats,
        value: sign * amount.parse::<f64>().ok()?,
    })
}
