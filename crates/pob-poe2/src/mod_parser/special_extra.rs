//! Lines with common wordings from real builds (`specialModList` upstream).

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, PerStatTag, PercentStatTag};

use super::ParseResult;
use super::special::damage_type_name;
use crate::calc::skill_type_id;

fn parsed(mods: Vec<Mod>) -> ParseResult {
    ParseResult {
        mods,
        unparsed_remainder: None,
    }
}

/// Reads a finite number such as `+30`, `30` or `30%`.
fn number(text: &str) -> Option<f64> {
    text.trim_start_matches('+')
        .trim_end_matches('%')
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Parses `gain #% of [<type>] damage as extra <type> damage` (`ModParser.lua:2900`, `3257`).
fn parse_gain_as_extra(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("gain ")?;
    let (num, rest) = rest.split_once("% of ")?;
    let (source, dest) = rest.split_once(" as extra ")?;
    let dest = damage_type_name(dest.strip_suffix(" damage")?)?;
    let source = match source {
        "damage" => String::new(),
        "elemental damage" => "Elemental".to_owned(),
        "non-chaos damage" => "NonChaos".to_owned(),
        other => damage_type_name(other.strip_suffix(" damage")?)?.to_owned(),
    };
    Some(parsed(vec![Mod::number(
        &format!("{source}DamageGainAs{dest}"),
        ModType::Base,
        number(num)?,
    )]))
}

/// Parses `gain additional <ailment|stun> threshold equal to #% of maximum energy shield`.
fn parse_threshold_from_es(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("gain additional ")?;
    let (kind, rest) = rest.split_once(" threshold equal to ")?;
    let num = rest.strip_suffix("% of maximum energy shield")?;
    let name = match kind {
        "ailment" => "AilmentThreshold",
        "stun" => "StunThreshold",
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number(name, ModType::Base, 1.0).with_tag(ModTag::PercentStat(PercentStatTag {
            stat: "EnergyShield".to_owned(),
            percent: Some(number(num)?),
            ..PercentStatTag::default()
        })),
    ]))
}

/// Parses `+#% of armour also applies to <type> damage [taken from hits]` (`ModParser.lua:2593`).
fn parse_armour_applies(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% of armour also applies to ")?;
    let rest = rest.strip_suffix(" taken from hits").unwrap_or(rest);
    let kind = rest.strip_suffix(" damage")?;
    let value = number(num)?;
    let names: Vec<String> = if kind == "elemental" {
        ["Fire", "Cold", "Lightning"]
            .iter()
            .map(|t| format!("ArmourAppliesTo{t}DamageTaken"))
            .collect()
    } else {
        vec![format!(
            "ArmourAppliesTo{}DamageTaken",
            damage_type_name(kind)?
        )]
    };
    Some(parsed(
        names
            .iter()
            .map(|name| Mod::number(name, ModType::Base, value))
            .collect(),
    ))
}

/// Parses `+# to spirit for every # item energy shield on equipped body armour`.
fn parse_spirit_per_body_es(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once(" to spirit for every ")?;
    let (div, tail) = rest.split_once(' ')?;
    matches!(
        tail,
        "item energy shield on equipped body armour" | "energy shield on equipped body armour"
    )
    .then_some(())?;
    Some(parsed(vec![
        Mod::number("Spirit", ModType::Base, number(num)?).with_tag(ModTag::PerStat(PerStatTag {
            stat: "EnergyShieldOnBody Armour".to_owned(),
            div: Some(
                div.parse::<f64>()
                    .ok()
                    .filter(|d| d.is_finite() && *d > 0.0)?,
            ),
            ..PerStatTag::default()
        })),
    ]))
}

/// Parses `aura skills have #% increased magnitudes` (`ModParser.lua:930`, `1333`).
fn parse_aura_magnitudes(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("aura skills have ")?
        .strip_suffix("% increased magnitudes")?;
    Some(parsed(vec![
        Mod::number("Magnitude", ModType::Inc, number(num)?).with_tag(ModTag::SkillType {
            skill_type: skill_type_id("Aura"),
            neg: false,
        }),
    ]))
}

/// Parses `#% increased life recovery from flasks`.
fn parse_flask_life_recovery(lower: &str) -> Option<ParseResult> {
    let num = lower.strip_suffix("% increased life recovery from flasks")?;
    Some(parsed(vec![Mod::number(
        "FlaskLifeRecovery",
        ModType::Inc,
        number(num)?,
    )]))
}

/// Parses `shocks from your hits always increase damage taken by at least #%`
/// (`ModParser.lua:3025`).
fn parse_shock_minimum(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("shocks from your hits always increase damage taken by at least ")?
        .strip_suffix('%')?;
    Some(parsed(vec![Mod::number(
        "ShockMinimum",
        ModType::Base,
        number(num)?,
    )]))
}

/// Parses `#% of [<type>|elemental] damage taken recouped as <resource>[, ...]`
/// (`ModParser.lua:441`).
fn parse_recoup(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% of ")?;
    let (kind, resources) = rest.split_once("damage taken recouped as ")?;
    let sources: Vec<&str> = match kind.trim() {
        "" => vec![""],
        "elemental" => vec!["Lightning", "Cold", "Fire"],
        other => vec![damage_type_name(other)?],
    };
    let resources = resources.replace(", ", " and ");
    let mut mods = Vec::new();
    for resource in resources.split(" and ") {
        let name = match resource.trim() {
            "life" => "Life",
            "mana" => "Mana",
            "energy shield" => "EnergyShield",
            _ => return None,
        };
        for source in &sources {
            mods.push(Mod::number(
                &format!("{source}{name}Recoup"),
                ModType::Base,
                number(num)?,
            ));
        }
    }
    Some(parsed(mods))
}

/// Parses `leech[es] #% of [<type>] [attack] damage as <resource>` (`ModParser.lua:2718`).
fn parse_leech(lower: &str) -> Option<ParseResult> {
    let rest = lower
        .strip_prefix("leeches ")
        .or_else(|| lower.strip_prefix("leech "))?;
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
        (source, false)
    };
    let name = match resource {
        "life" => "Life",
        "mana" => "Mana",
        "energy shield" => "EnergyShield",
        _ => return None,
    };
    let prefix = match kind {
        "" => "",
        "elemental" => "Elemental",
        other => damage_type_name(other)?,
    };
    let mut leech = Mod::number(
        &format!("{prefix}Damage{name}Leech"),
        ModType::Base,
        number(num)?,
    );
    if attack {
        leech.flags = ModFlags::ATTACK;
    }
    Some(parsed(vec![leech]))
}

/// Parses `[<resource>] leech is instant` (`ModParser.lua:589-595, 2715-2716`).
fn parse_instant_leech(lower: &str) -> Option<ParseResult> {
    let names: &[&str] = match lower {
        "leech is instant" => &["EnergyShield", "Mana", "Life"],
        "life leech is instant" => &["Life"],
        "mana leech is instant" => &["Mana"],
        "energy shield leech is instant" => &["EnergyShield"],
        "life and mana leech is instant" => &["Mana", "Life"],
        _ => return None,
    };
    Some(parsed(
        names
            .iter()
            .map(|name| Mod::number(&format!("Instant{name}Leech"), ModType::Base, 100.0))
            .collect(),
    ))
}

/// Parses `gain # <resource> per enemy killed` and `per enemy hit` (`ModParser.lua:2540`).
fn parse_gain_on_event(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("gain ")?;
    let (num, rest) = rest.split_once(' ')?;
    let (resource, event) = rest.split_once(" per enemy ")?;
    let name = match resource {
        "life" => "Life",
        "mana" => "Mana",
        "energy shield" => "EnergyShield",
        _ => return None,
    };
    let suffix = match event {
        "killed" => "OnKill",
        "hit" => "OnHit",
        _ => return None,
    };
    let mut gain = Mod::number(&format!("{name}{suffix}"), ModType::Base, number(num)?);
    if event == "hit" {
        gain.flags = ModFlags::HIT;
    }
    Some(parsed(vec![gain]))
}

/// Parses the lines of the real-build parser gaps. Returns `None` for other lines.
pub(super) fn parse_real_build_line(lower: &str) -> Option<ParseResult> {
    parse_gain_as_extra(lower)
        .or_else(|| parse_threshold_from_es(lower))
        .or_else(|| parse_armour_applies(lower))
        .or_else(|| parse_spirit_per_body_es(lower))
        .or_else(|| parse_aura_magnitudes(lower))
        .or_else(|| parse_flask_life_recovery(lower))
        .or_else(|| parse_shock_minimum(lower))
        .or_else(|| parse_recoup(lower))
        .or_else(|| parse_leech(lower))
        .or_else(|| parse_instant_leech(lower))
        .or_else(|| parse_gain_on_event(lower))
}
