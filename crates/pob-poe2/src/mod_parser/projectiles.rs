//! Additional projectile, arrow, pierce, and chain wordings (`ModParser.lua:4727`, `4927`, `5016`).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, MultiplierThresholdTag};

use super::ParseResult;
use crate::calc::skill_type_id;

/// Fixed lines that add one projectile. Each entry has the flags and keyword flags of the mod.
static ADDITIONAL_ONE: &[(&str, ModFlags, KeywordFlags)] = &[
    (
        "adds an additional arrow",
        ModFlags::ATTACK,
        KeywordFlags::NONE,
    ),
    (
        "bow attacks fire an additional arrow",
        ModFlags::NONE,
        KeywordFlags::ARROW,
    ),
    (
        "wand attacks fire an additional projectile",
        ModFlags::WAND,
        KeywordFlags::NONE,
    ),
    (
        "skills fire an additional projectile",
        ModFlags::NONE,
        KeywordFlags::NONE,
    ),
    (
        "spells fire an additional projectile",
        ModFlags::SPELL,
        KeywordFlags::NONE,
    ),
    (
        "spells have an additional projectile",
        ModFlags::SPELL,
        KeywordFlags::NONE,
    ),
    (
        "attacks fire an additional projectile",
        ModFlags::ATTACK,
        KeywordFlags::NONE,
    ),
];

fn parsed(mods: Vec<Mod>) -> ParseResult {
    ParseResult {
        mods,
        unparsed_remainder: None,
    }
}

fn count(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Parses the fixed wordings that add a number of projectiles.
fn parse_additional_count(lower: &str) -> Option<ParseResult> {
    if let Some((_, flags, keywords)) = ADDITIONAL_ONE.iter().find(|(text, ..)| *text == lower) {
        return Some(parsed(vec![
            Mod::number("ProjectileCount", ModType::Base, 1.0)
                .with_flags(*flags)
                .with_keyword_flags(*keywords),
        ]));
    }
    if lower == "grenade skills fire an additional projectile" {
        return Some(parsed(vec![
            Mod::number("ProjectileCount", ModType::Base, 1.0)
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(ModTag::SkillType {
                    skill_type: skill_type_id("Grenade"),
                    neg: false,
                }),
        ]));
    }
    let (num, keywords) = if let Some(rest) = lower.strip_prefix("bow attacks fire ") {
        (
            rest.strip_suffix(" additional arrows")?,
            KeywordFlags::ARROW,
        )
    } else if let Some(rest) = lower.strip_prefix("totems fire ") {
        (
            rest.strip_suffix(" additional projectiles")?,
            KeywordFlags::TOTEM,
        )
    } else {
        (
            lower.strip_suffix(" additional arrows")?,
            KeywordFlags::ARROW,
        )
    };
    Some(parsed(vec![
        Mod::number("ProjectileCount", ModType::Base, count(num)?).with_keyword_flags(keywords),
    ]))
}

/// Parses the Grenade skill wordings (`ModParser.lua:667`, `1100-1101`, `1308`): damage, area of
/// effect, cooldown recovery, detonation time, and extra cooldown uses.
fn parse_grenade(lower: &str) -> Option<ParseResult> {
    let tag = ModTag::SkillType {
        skill_type: skill_type_id("Grenade"),
        neg: false,
    };
    if let Some(num) = lower
        .strip_prefix("grenade skills have +")
        .and_then(|rest| {
            rest.strip_suffix(" cooldown use")
                .or_else(|| rest.strip_suffix(" cooldown uses"))
        })
    {
        return Some(parsed(vec![
            Mod::number("AdditionalCooldownUses", ModType::Base, count(num)?).with_tag(tag),
        ]));
    }
    if let Some(num) = lower
        .strip_prefix("grenades have ")
        .and_then(|rest| rest.strip_suffix("% chance to activate a second time"))
    {
        return Some(parsed(vec![
            Mod::number("GrenadeActivateTwice", ModType::Base, count(num)?).with_tag(tag),
        ]));
    }
    let (num, rest) = lower.split_once("% ")?;
    let (sign, rest) = if let Some(rest) = rest.strip_prefix("increased ") {
        (1.0, rest)
    } else {
        (-1.0, rest.strip_prefix("reduced ")?)
    };
    let name = match rest {
        "grenade damage" => "Damage",
        "grenade area of effect" => "AreaOfEffect",
        "grenade detonation time" => "DetonationTime",
        "cooldown recovery rate for grenade skills" => "CooldownRecovery",
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number(name, ModType::Inc, sign * num.parse::<f64>().ok()?).with_tag(tag),
    ]))
}

/// Parses `+#% surpassing chance to fire an additional arrow|projectile`.
fn parse_surpassing(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix('+')?;
    let (num, rest) = rest.split_once("% surpassing chance to fire an additional ")?;
    let keywords = match rest {
        "arrow" => KeywordFlags::ARROW,
        "projectile" => KeywordFlags::NONE,
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number("SurpassingProjectileChance", ModType::Base, count(num)?)
            .with_keyword_flags(keywords),
    ]))
}

/// Parses chance wordings: two additional projectiles, pierce, and chain.
fn parse_chance(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% chance ")?;
    let value = count(num)?;
    if rest == "for spell skills to fire 2 additional projectiles" {
        return Some(parsed(vec![
            Mod::number("TwoAdditionalProjectilesChance", ModType::Base, value)
                .with_flags(ModFlags::SPELL),
        ]));
    }
    if rest == "to pierce an enemy" {
        return Some(parsed(vec![Mod::number(
            "PierceChance",
            ModType::Base,
            value,
        )]));
    }
    let element = rest
        .strip_prefix("for ")?
        .strip_suffix(" skills to chain an additional time")?;
    let keywords = match element {
        "lightning" => KeywordFlags::LIGHTNING,
        "cold" => KeywordFlags::COLD,
        "fire" => KeywordFlags::FIRE,
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number("ChainChance", ModType::Base, value).with_keyword_flags(keywords),
    ]))
}

/// Parses `projectiles deal #% more hit damage to targets in the first # metres of their movement,
/// scaling down|up with distance travelled to reach #% after # metres` (`ModParser.lua:2944`).
/// The modifier is 100% more, scaled by the distance ramp, as upstream does.
fn parse_distance_ramp(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("projectiles deal ")?;
    let (first_percent, rest) = rest.split_once("% more hit damage to targets in the first ")?;
    let (first_metres, rest) = rest.split_once(" metres of their movement, scaling ")?;
    let rest = rest
        .strip_prefix("down with distance travelled to reach ")
        .or_else(|| rest.strip_prefix("up with distance travelled to reach "))?;
    let (last_percent, rest) = rest.split_once("% after ")?;
    let last_metres = rest.strip_suffix(" metres")?;
    let point = |metres: &str, percent: &str| -> Option<(f64, f64)> {
        Some((
            metres.parse::<f64>().ok()? * 10.0,
            percent.parse::<f64>().ok()? / 100.0,
        ))
    };
    let ramp = vec![
        point(first_metres, first_percent)?,
        point(last_metres, last_percent)?,
    ];
    Some(parsed(vec![
        Mod::number("Damage", ModType::More, 100.0)
            .with_flags(ModFlags::HIT | ModFlags::PROJECTILE)
            .with_tag(ModTag::DistanceRamp { ramp }),
    ]))
}

/// Parses `projectiles deal #% increased damage with hits against enemies within #m` and
/// `projectiles have #% increased critical damage bonus against enemies within #m`
/// (`ModParser.lua:2168`). Upstream measures the distance in tenths of a metre.
fn parse_nearby_enemy_projectiles(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("projectiles ")?;
    let (stat, keywords, rest) = if let Some(rest) = rest.strip_prefix("deal ") {
        let (num, tail) = rest.split_once("% increased damage with hits against ")?;
        (("Damage", num), KeywordFlags::HIT, tail)
    } else {
        let rest = rest.strip_prefix("have ")?;
        let (num, tail) = rest.split_once("% increased critical damage bonus against ")?;
        (("CritMultiplier", num), KeywordFlags::NONE, tail)
    };
    let tag = nearby_enemy_distance(rest)?;
    Some(parsed(vec![
        Mod::number(stat.0, ModType::Inc, stat.1.parse().ok()?)
            .with_flags(ModFlags::PROJECTILE)
            .with_keyword_flags(keywords)
            .with_tag(tag),
    ]))
}

fn nearby_enemy_distance(rest: &str) -> Option<ModTag> {
    let distance = rest.strip_prefix("enemies within ")?;
    let metres = [" metres", " metre", "m"]
        .into_iter()
        .find_map(|suffix| distance.strip_suffix(suffix))?;
    Some(ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: "enemyDistance".to_owned(),
        threshold: Some(metres.trim().parse::<f64>().ok()? * 10.0),
        upper: true,
        ..MultiplierThresholdTag::default()
    }))
}

pub(super) fn take_nearby_enemy_distance(line: &mut String) -> Option<ModTag> {
    let (stem, rest) = line.rsplit_once(" against ")?;
    let tag = nearby_enemy_distance(rest)?;
    line.truncate(stem.len());
    Some(tag)
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_projectile_line(lower: &str) -> Option<ParseResult> {
    if let Some(parsed) = parse_grenade(lower) {
        return Some(parsed);
    }
    parse_additional_count(lower)
        .or_else(|| parse_surpassing(lower))
        .or_else(|| parse_chance(lower))
        .or_else(|| parse_distance_ramp(lower))
        .or_else(|| parse_nearby_enemy_projectiles(lower))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob_core::mod_db::ModValue;

    fn first(line: &str) -> Option<Mod> {
        parse_projectile_line(line)?.mods.into_iter().next()
    }

    #[test]
    fn grenade_wordings_add_tagged_modifiers() {
        for (line, name, mod_type, value) in [
            ("12% increased grenade damage", "Damage", ModType::Inc, 12.0),
            (
                "15% increased cooldown recovery rate for grenade skills",
                "CooldownRecovery",
                ModType::Inc,
                15.0,
            ),
            (
                "25% reduced grenade detonation time",
                "DetonationTime",
                ModType::Inc,
                -25.0,
            ),
            (
                "grenade skills have +1 cooldown use",
                "AdditionalCooldownUses",
                ModType::Base,
                1.0,
            ),
            (
                "grenades have 15% chance to activate a second time",
                "GrenadeActivateTwice",
                ModType::Base,
                15.0,
            ),
        ] {
            let parsed = first(line);
            assert!(
                parsed.as_ref().is_some_and(|m| {
                    m.name == name
                        && m.mod_type == mod_type
                        && m.value == ModValue::Number(value)
                        && m.tags.len() == 1
                }),
                "{line}"
            );
        }
        assert!(first("12% increased damage").is_none());
    }

    #[test]
    fn nearby_enemy_projectile_wordings_use_the_enemy_distance_threshold() {
        for (line, name, value) in [
            (
                "projectiles deal 25% increased damage with hits against enemies within 2m",
                "Damage",
                25.0,
            ),
            (
                "projectiles have 40% increased critical damage bonus against enemies within 2m",
                "CritMultiplier",
                40.0,
            ),
        ] {
            let parsed = first(line);
            assert!(
                parsed.as_ref().is_some_and(|m| {
                    m.name == name
                        && m.mod_type == ModType::Inc
                        && m.value == ModValue::Number(value)
                        && m.flags == ModFlags::PROJECTILE
                        && matches!(
                            m.tags.as_slice(),
                            [ModTag::MultiplierThreshold(t)]
                                if t.var == "enemyDistance"
                                    && t.threshold == Some(20.0)
                                    && t.upper
                        )
                }),
                "{line}"
            );
        }
    }
}
