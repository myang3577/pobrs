//! Chill, penetration, and totem speed wordings (`ModParser.lua:1281`, `3410`, `4112`).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag};

use super::ParseResult;

fn parsed(mods: Vec<Mod>) -> ParseResult {
    ParseResult {
        mods,
        unparsed_remainder: None,
    }
}

/// Parses the lines that let chills stack or raise the damage an enemy takes.
fn parse_chill_effect(lower: &str) -> Option<ParseResult> {
    Some(parsed(match lower {
        "targets can be affected by two of your chills at the same time" => vec![
            Mod::flag("ChillCanStack"),
            Mod::new("ChillStacksMax", ModType::Override, ModValue::Number(2.0)),
        ],
        "enemies chilled by your hits have damage taken increased by chill effect"
        | "enemies chilled by your hits increase damage taken by chill magnitude" => {
            vec![Mod::flag("ChillEffectIncDamageTaken")]
        }
        _ => return None,
    }))
}

/// Parses `damage penetrates #% <element> resistance` and `... of enemy elemental resistances`.
fn parse_penetration(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("damage penetrates ")?;
    let (num, rest) = rest.split_once("% ")?;
    let name = match rest.strip_prefix("of enemy ").unwrap_or(rest) {
        "elemental resistances" => "ElementalPenetration",
        "fire resistance" => "FirePenetration",
        "cold resistance" => "ColdPenetration",
        "lightning resistance" => "LightningPenetration",
        "chaos resistance" => "ChaosPenetration",
        _ => return None,
    };
    Some(parsed(vec![Mod::number(
        name,
        ModType::Base,
        num.parse().ok()?,
    )]))
}

/// Parses `attacks used by totems have #% increased attack speed` and the spell form.
fn parse_totem_speed(lower: &str) -> Option<ParseResult> {
    let (flags, rest, suffix) =
        if let Some(rest) = lower.strip_prefix("attacks used by totems have ") {
            (ModFlags::ATTACK, rest, "% increased attack speed")
        } else {
            let rest = lower.strip_prefix("spells cast by totems have ")?;
            (
                ModFlags::SPELL | ModFlags::CAST,
                rest,
                "% increased cast speed",
            )
        };
    let num: f64 = rest.strip_suffix(suffix)?.parse().ok()?;
    Some(parsed(vec![
        Mod::number("Speed", ModType::Inc, num)
            .with_flags(flags)
            .with_keyword_flags(KeywordFlags::TOTEM),
    ]))
}

/// Parses `flasks gain # charges per second` (`ModParser.lua:964`).
fn parse_flask_charges(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("flasks gain ")?
        .strip_suffix(" charges per second")?;
    Some(parsed(vec![Mod::number(
        "FlaskChargesGenerated",
        ModType::Base,
        num.parse().ok()?,
    )]))
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_wording(lower: &str) -> Option<ParseResult> {
    parse_chill_effect(lower)
        .or_else(|| parse_penetration(lower))
        .or_else(|| parse_totem_speed(lower))
        .or_else(|| parse_flask_charges(lower))
}

/// Reads `if you've consumed a <charge> charge recently` and returns its tag and the rest of
/// the line (`ModParser.lua:1462`).
pub(super) fn take_consumed_charge(line: &str) -> Option<(ModTag, String)> {
    ["Power", "Frenzy", "Endurance"]
        .into_iter()
        .find_map(|kind| {
            let phrase = format!(
                "if you've consumed a {} charge recently",
                kind.to_lowercase()
            );
            let start = line.find(&phrase)?;
            let tag = ModTag::Multiplier(MultiplierTag {
                var: format!("Removable{kind}Charge"),
                limit: Some(1.0),
                ..MultiplierTag::default()
            });
            let rest = format!(
                "{} {}",
                line.get(..start)?,
                line.get(start + phrase.len()..)?
            );
            Some((tag, rest))
        })
}
