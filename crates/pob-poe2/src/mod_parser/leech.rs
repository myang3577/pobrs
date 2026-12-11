//! Leech lines (`ModParser.lua:2383-2431`, `:2502`, `:2623`, `:2731-2799`, and `:4712`).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType};

use super::ParseResult;
use super::special::damage_type_name;

/// Resource names of the lines and their stat names.
const RESOURCES: [(&str, &str); 3] = [
    ("life", "Life"),
    ("mana", "Mana"),
    ("energy shield", "EnergyShield"),
];

fn resource_name(text: &str) -> Option<&'static str> {
    RESOURCES
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, stat)| *stat)
}

fn source_name(text: &str) -> Option<&'static str> {
    match text {
        "" => Some(""),
        "elemental" => Some("Elemental"),
        other => damage_type_name(other),
    }
}

fn number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Parses `leech[es] #% of [<type>] [attack] damage as <resource>`. A `leeches` line with a damage
/// type is an attack modifier.
fn parse_leech(lower: &str) -> Option<Vec<Mod>> {
    let (local, rest) = match lower.strip_prefix("leeches ") {
        Some(rest) => (true, rest),
        None => (false, lower.strip_prefix("leech ")?),
    };
    let (num, rest) = rest.split_once("% of ")?;
    let (source, resource) = if let Some(tail) = rest.strip_prefix("damage as ") {
        ("", tail)
    } else {
        rest.split_once(" damage as ")?
    };
    let (kind, attack) = if source == "attack" {
        ("", true)
    } else if let Some(kind) = source.strip_suffix(" attack") {
        (kind, true)
    } else {
        (source, local && !source.is_empty())
    };
    let (name, prefix) = (resource_name(resource)?, source_name(kind)?);
    let mut leech = Mod::number(
        &format!("{prefix}Damage{name}Leech"),
        ModType::Base,
        number(num)?,
    );
    if attack {
        leech.flags = ModFlags::ATTACK;
    }
    Some(vec![leech])
}

/// Parses `[#% of] [<resource>] leech is instant`. Without the `#% of` prefix the proportion is
/// 100.
fn parse_instant(lower: &str) -> Option<Vec<Mod>> {
    let (value, phrase) = match lower.split_once("% of ") {
        Some((num, phrase)) => (number(num)?, phrase),
        None => (100.0, lower),
    };
    let names: &[&str] = match phrase {
        "leech is instant" => &["EnergyShield", "Mana", "Life"],
        "life leech is instant" => &["Life"],
        "mana leech is instant" => &["Mana"],
        "energy shield leech is instant" => &["EnergyShield"],
        "life and mana leech is instant" => &["Mana", "Life"],
        _ => return None,
    };
    Some(
        names
            .iter()
            .map(|name| Mod::number(&format!("Instant{name}Leech"), ModType::Base, value))
            .collect(),
    )
}

/// Parses `leech <resource> #% faster|slower|more quickly|less quickly` and `leech #% faster`.
fn parse_speed(lower: &str) -> Option<Vec<Mod>> {
    let rest = lower.strip_prefix("leech ")?;
    let (rest, kind, sign) = [
        ("% faster", ModType::Inc, 1.0),
        ("% slower", ModType::Inc, -1.0),
        ("% more quickly", ModType::More, 1.0),
        ("% less quickly", ModType::More, -1.0),
    ]
    .into_iter()
    .find_map(|(suffix, kind, sign)| Some((rest.strip_suffix(suffix)?, kind, sign)))?;
    let rate = |name: &str, value: f64| Mod::number(&format!("{name}LeechRate"), kind, value);
    if let Some((resource, num)) = rest.rsplit_once(' ') {
        return Some(vec![rate(resource_name(resource)?, sign * number(num)?)]);
    }
    let value = number(rest)?;
    (kind == ModType::Inc && sign > 0.0)
        .then(|| RESOURCES.map(|(_, name)| rate(name, value)).to_vec())
}

/// Parses `[<resource>] leech recovers based on [your] <type> damage (as well as|instead of)
/// physical damage`.
fn parse_damage_source(lower: &str) -> Option<Vec<Mod>> {
    let (resource, rest) = lower.split_once("leech recovers based on ")?;
    let rest = rest.strip_prefix("your ").unwrap_or(rest);
    let (kind, instead) =
        if let Some(kind) = rest.strip_suffix(" damage as well as physical damage") {
            (kind, false)
        } else {
            (
                rest.strip_suffix(" damage instead of physical damage")?,
                true,
            )
        };
    let kind = source_name(kind).filter(|kind| !kind.is_empty())?;
    let names = match resource.trim_end() {
        "" => RESOURCES.map(|(_, name)| name).to_vec(),
        resource => vec![resource_name(resource)?],
    };
    let mut mods = Vec::new();
    for name in names {
        mods.push(Mod::flag(&format!("{name}LeechBasedOn{kind}Damage")));
        if instead {
            mods.push(Mod::flag(&format!(
                "Condition:No{name}LeechFromPhysicalDamage"
            )));
        }
    }
    Some(mods)
}

/// Parses `#% of damage dealt by [your] totems is leeched to you as life`.
fn parse_totem(lower: &str) -> Option<Vec<Mod>> {
    let (num, rest) = lower.split_once("% of damage dealt by ")?;
    if rest.strip_prefix("your ").unwrap_or(rest) != "totems is leeched to you as life" {
        return None;
    }
    let mut leech = Mod::number("DamageLifeLeechToPlayer", ModType::Base, number(num)?);
    leech.keyword_flags = KeywordFlags::TOTEM;
    Some(vec![leech])
}

/// Parses the lines that change which resource leech recovers.
fn parse_recovery(lower: &str) -> Option<Vec<Mod>> {
    let applied = lower
        .strip_suffix(" recovery from non-instant leech is not applied")
        .and_then(resource_name);
    if let Some(name) = applied {
        return Some(vec![Mod::flag(&format!(
            "UnaffectedByNonInstant{name}Leech"
        ))]);
    }
    let modifier = match lower {
        "life leech is converted to energy shield leech" => Mod::flag("GhostReaver"),
        "mana leech effects also recover energy shield" => {
            Mod::flag("ManaLeechRecoversEnergyShield")
        }
        "life leech effects recover energy shield instead while on full life" => {
            Mod::flag("ImmortalAmbition")
                .with_tag(ModTag::condition("FullLife"))
                .with_tag(ModTag::condition("LeechingLife"))
        }
        _ => return None,
    };
    Some(vec![modifier])
}

/// Parses a leech line. Returns `None` for other lines.
pub(super) fn parse_leech_line(lower: &str) -> Option<ParseResult> {
    let mods = parse_leech(lower)
        .or_else(|| parse_instant(lower))
        .or_else(|| parse_speed(lower))
        .or_else(|| parse_damage_source(lower))
        .or_else(|| parse_totem(lower))
        .or_else(|| parse_recovery(lower))?;
    Some(ParseResult {
        mods,
        unparsed_remainder: None,
    })
}
