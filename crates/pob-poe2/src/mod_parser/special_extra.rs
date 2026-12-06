//! Lines with common wordings from real builds (`specialModList` upstream).

use pob_core::mod_db::{
    Mod, ModFlags, ModTag, ModType, MultiplierThresholdTag, PerStatTag, PercentStatTag,
};

use super::ParseResult;
use super::condition_tables::ENEMY_CONDITIONS;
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

/// Parses `gain #% of [<type>] damage as extra <type|a random element> damage [while shapeshifted
/// | against <state> enemies]` (`ModParser.lua:2900`, `3257`).
fn parse_gain_as_extra(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("gain ")?;
    let (rest, shapeshifted) = rest
        .strip_suffix(" while shapeshifted")
        .map_or((rest, false), |stem| (stem, true));
    let enemy_state = ENEMY_CONDITIONS.iter().find_map(|(phrase, var, _)| {
        let stem = rest.strip_suffix(*phrase)?.strip_suffix(' ')?;
        Some((stem, *var))
    });
    let rest = enemy_state.map_or(rest, |(stem, _)| stem);
    let (num, rest) = rest.split_once("% of ")?;
    let (source, dest) = rest.split_once(" as extra ")?;
    let name = if dest == "damage of a random element" {
        // Upstream has the random destination only for the whole damage (`ModCache`).
        if source != "damage" {
            return None;
        }
        "DamageGainAsRandom".to_owned()
    } else {
        let dest = damage_type_name(dest.strip_suffix(" damage")?)?;
        let source = match source {
            "damage" => String::new(),
            "elemental damage" => "Elemental".to_owned(),
            "non-chaos damage" => "NonChaos".to_owned(),
            other => damage_type_name(other.strip_suffix(" damage")?)?.to_owned(),
        };
        format!("{source}DamageGainAs{dest}")
    };
    let mut gain = Mod::number(&name, ModType::Base, number(num)?);
    if shapeshifted {
        gain = gain.with_tag(ModTag::condition("Shapeshifted"));
    }
    if let Some((_, var)) = enemy_state {
        gain = gain.with_tag(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some(var.to_owned()),
            neg: false,
        });
    }
    Some(parsed(vec![gain]))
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

/// Parses `aura skills have #% increased magnitudes` and
/// `banner skills have #% increased [aura] magnitudes` (`ModParser.lua:930`, `1330`, `1333`).
fn parse_aura_magnitudes(lower: &str) -> Option<ParseResult> {
    let (skill_type, rest) = if let Some(rest) = lower.strip_prefix("aura skills have ") {
        ("Aura", rest)
    } else {
        ("Banner", lower.strip_prefix("banner skills have ")?)
    };
    // The suffix picks the stat, as in the `aura magnitudes` and `magnitudes` entries of upstream.
    let (num, name) = if let Some(num) = rest.strip_suffix("% increased aura magnitudes") {
        (num, "AuraEffect")
    } else {
        (rest.strip_suffix("% increased magnitudes")?, "Magnitude")
    };
    Some(parsed(vec![
        Mod::number(name, ModType::Inc, number(num)?).with_tag(ModTag::SkillType {
            skill_type: skill_type_id(skill_type),
            neg: false,
        }),
    ]))
}

/// Parses `#% increased [life|mana|life and mana] recovery from flasks` (`ModParser.lua:937`).
fn parse_flask_life_recovery(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% increased ")?;
    let kind = rest.strip_suffix(" recovery from flasks")?;
    let names: &[&str] = match kind {
        "life" => &["FlaskLifeRecovery"],
        "mana" => &["FlaskManaRecovery"],
        "life and mana" => &["FlaskLifeRecovery", "FlaskManaRecovery"],
        _ => return None,
    };
    let value = number(num)?;
    Some(parsed(
        names
            .iter()
            .map(|name| Mod::number(name, ModType::Inc, value))
            .collect(),
    ))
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

/// Parses `[#% of] [<resource>] leech is instant` (`ModParser.lua:589-595, 2715-2716`). Without
/// the `#% of` prefix the proportion is 100.
fn parse_instant_leech(lower: &str) -> Option<ParseResult> {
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
    Some(parsed(
        names
            .iter()
            .map(|name| Mod::number(&format!("Instant{name}Leech"), ModType::Base, value))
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

/// Parses `gain additional maximum life equal to #% of the item energy shield on equipped body
/// armour`.
fn parse_crimson_power(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("gain additional maximum life equal to ")?
        .strip_suffix("% of the item energy shield on equipped body armour")?;
    Some(parsed(vec![
        Mod::number("Life", ModType::Base, 1.0).with_tag(ModTag::PercentStat(PercentStatTag {
            stat: "EnergyShieldOnBody Armour".to_owned(),
            percent: Some(number(num)?),
            ..PercentStatTag::default()
        })),
    ]))
}

/// Parses `regenerate mana equal to #% of maximum life per second`.
fn parse_life_to_mana_regen(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("regenerate mana equal to ")?
        .strip_suffix("% of maximum life per second")?;
    Some(parsed(vec![
        Mod::number("ManaRegen", ModType::Base, 1.0).with_tag(ModTag::PercentStat(
            PercentStatTag {
                stat: "Life".to_owned(),
                percent: Some(number(num)?),
                ..PercentStatTag::default()
            },
        )),
    ]))
}

/// Parses `#% of life loss from hits is prevented, then that much life is lost over 4 seconds
/// instead` and `when taking damage from hits, #% of life loss is prevented, then #% of life
/// loss prevented this way is lost over 4 seconds`.
fn parse_life_loss_prevented(lower: &str) -> Option<ParseResult> {
    if let Some(num) = lower.strip_suffix(
        "% of life loss from hits is prevented, then that much life is lost over 4 seconds instead",
    ) {
        return Some(parsed(vec![Mod::number(
            "LifeLossPrevented",
            ModType::Base,
            number(num)?,
        )]));
    }
    let rest = lower.strip_prefix("when taking damage from hits, ")?;
    let (prevented, rest) = rest.split_once("% of life loss is prevented, then ")?;
    let lost = rest.strip_suffix("% of life loss prevented this way is lost over 4 seconds")?;
    Some(parsed(vec![
        Mod::number("LifeLossPrevented", ModType::Base, number(prevented)?),
        Mod::number("LifeLossLost", ModType::Base, number(lost)?),
    ]))
}

/// Parses the wordings that change the number of curses that enemies can have
/// (`ModParser.lua:4352-4357`).
fn parse_curse_limit(lower: &str) -> Option<ParseResult> {
    let value = match lower {
        "enemies can have 1 additional curse" | "you can apply an additional curse" => 1.0,
        "you can apply one fewer curse" => -1.0,
        _ => return None,
    };
    Some(parsed(vec![Mod::number(
        "EnemyCurseLimit",
        ModType::Base,
        value,
    )]))
}

/// Parses `#% of skill mana costs converted to life costs`.
fn parse_mana_to_life_cost(lower: &str) -> Option<ParseResult> {
    let num = lower.strip_suffix("% of skill mana costs converted to life costs")?;
    Some(parsed(vec![Mod::number(
        "HybridManaAndLifeCost_Life",
        ModType::Base,
        number(num)?,
    )]))
}

/// Parses `#% of your current energy shield is added to your armour for determining your
/// physical damage reduction from armour`.
fn parse_es_to_armour_pdr(lower: &str) -> Option<ParseResult> {
    let num = lower.strip_suffix(
        "% of your current energy shield is added to your armour for determining your physical damage reduction from armour",
    )?;
    Some(parsed(vec![Mod::number(
        "EnergyShieldAppliesToPhysicalDamageTaken",
        ModType::Base,
        number(num)?,
    )]))
}

/// Parses `gain #% base chance to block from equipped shield instead of the shield's value`.
fn parse_replace_shield_block(lower: &str) -> Option<ParseResult> {
    let num = lower.strip_prefix("gain ")?.strip_suffix(
        "% base chance to block from equipped shield instead of the shield's value",
    )?;
    Some(parsed(vec![
        Mod::number("ReplaceShieldBlock", ModType::Override, number(num)?)
            .with_tag(ModTag::condition("UsingShield")),
    ]))
}

/// Parses `immune to <ailment> if a majority of your socketed support gems are <color>`.
fn parse_majority_support_immunity(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("immune to ")?;
    let (ailment, color) = rest.split_once(" if a majority of your socketed support gems are ")?;
    let flag = match ailment {
        "chill" => "ChillImmune",
        "ignite" => "IgniteImmune",
        "shock" => "ShockImmune",
        _ => return None,
    };
    let condition = match color {
        "red" => "MajorityRedSocketedSupports",
        "green" => "MajorityGreenSocketedSupports",
        "blue" => "MajorityBlueSocketedSupports",
        _ => return None,
    };
    Some(parsed(vec![
        Mod::flag(flag).with_tag(ModTag::condition(condition)),
    ]))
}

/// Parses `#% increased <stat> if you have at least # <color> support gems socketed`.
fn parse_support_gem_threshold(lower: &str) -> Option<ParseResult> {
    let (left, right) = lower.split_once(" if you have at least ")?;
    let (count_str, rest) = right.split_once(' ')?;
    let (stat, mod_type, val_str) = if let Some(n) = left.strip_suffix("% increased maximum life") {
        ("Life", ModType::Inc, n)
    } else if let Some(n) = left.strip_suffix("% increased maximum mana") {
        ("Mana", ModType::Inc, n)
    } else {
        let n = left.strip_suffix("% increased movement speed")?;
        ("MovementSpeed", ModType::Inc, n)
    };
    let mult_var = match rest {
        "red support gems socketed" => "RedSupportGems",
        "blue support gems socketed" => "BlueSupportGems",
        "green support gems socketed" => "GreenSupportGems",
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number(stat, mod_type, number(val_str)?).with_tag(ModTag::MultiplierThreshold(
            MultiplierThresholdTag {
                var: mult_var.to_owned(),
                threshold: Some(number(count_str)?),
                ..MultiplierThresholdTag::default()
            },
        )),
    ]))
}

/// Parses `you and allies in your presence have <mod>` by delegating the inner mod text.
fn parse_you_and_allies_presence(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("you and allies in your presence have ")?;
    let res = super::parse_mod(rest);
    res.is_complete().then_some(res)
}

/// Parses `#% of strength requirements from boots, gloves and helmets also added to armour` and
/// `gain armour equal to #% of total strength requirements of equipped boots, gloves and helmet`.
fn parse_str_req_armour(lower: &str) -> Option<ParseResult> {
    let pct_str = lower
        .strip_prefix("gain armour equal to ")
        .and_then(|s| {
            s.strip_suffix("% of total strength requirements of equipped boots, gloves and helmet")
        })
        .or_else(|| {
            lower.strip_suffix(
                "% of strength requirements from boots, gloves and helmets also added to armour",
            )
        })?;
    let percent = Some(number(pct_str)?);
    let mods = [
        "StrRequirementsOnBoots",
        "StrRequirementsOnGloves",
        "StrRequirementsOnHelmet",
    ]
    .into_iter()
    .map(|stat| {
        Mod::number("Armour", ModType::Base, 1.0).with_tag(ModTag::PercentStat(PercentStatTag {
            stat: stat.to_owned(),
            percent,
            ..PercentStatTag::default()
        }))
    })
    .collect();
    Some(parsed(mods))
}

/// Parses `skills have #% chance to not consume a cooldown when used` (`ModParser.lua:3439`).
fn parse_cooldown_not_consume(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("skills have ")?
        .strip_suffix("% chance to not consume a cooldown when used")?;
    Some(parsed(vec![
        Mod::number(
            "CooldownChanceNotConsume",
            ModType::Base,
            number(num)? / 100.0,
        )
        .with_tag(ModTag::SkillType {
            skill_type: skill_type_id("Cooldown"),
            neg: false,
        }),
    ]))
}

/// Parses `#% increased/reduced Minion Duration` (`ModParser.lua:648`).
fn parse_minion_duration(lower: &str) -> Option<ParseResult> {
    let (value, sign) = if let Some(v) = lower.strip_suffix(" increased minion duration") {
        (v, 1.0)
    } else {
        (lower.strip_suffix(" reduced minion duration")?, -1.0)
    };
    let amount = number(value)? * sign;
    Some(parsed(vec![
        Mod::number("Duration", ModType::Inc, amount).with_tag(ModTag::SkillType {
            skill_type: skill_type_id("CreatesMinion"),
            neg: false,
        }),
    ]))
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
        .or_else(|| super::on_kill::parse_percent_on_kill(lower))
        .or_else(|| parse_crimson_power(lower))
        .or_else(|| parse_life_to_mana_regen(lower))
        .or_else(|| parse_life_loss_prevented(lower))
        .or_else(|| parse_mana_to_life_cost(lower))
        .or_else(|| parse_es_to_armour_pdr(lower))
        .or_else(|| parse_replace_shield_block(lower))
        .or_else(|| parse_support_gem_threshold(lower))
        .or_else(|| parse_majority_support_immunity(lower))
        .or_else(|| parse_you_and_allies_presence(lower))
        .or_else(|| parse_str_req_armour(lower))
        .or_else(|| parse_cooldown_not_consume(lower))
        .or_else(|| parse_minion_duration(lower))
        .or_else(|| super::wordings::parse_wording(lower))
        .or_else(|| super::cost::parse_cost_wording(lower))
        .or_else(|| super::projectiles::parse_projectile_line(lower))
        .or_else(|| super::defence::parse_defend_with_armour(lower))
        .or_else(|| super::defence::parse_defence_gain_as(lower))
        .or_else(|| super::defence::parse_armour_break(lower))
        .or_else(|| super::defence::parse_extra_ailment_threshold(lower))
        .or_else(|| parse_curse_limit(lower))
        .or_else(|| super::defence::parse_ignore_non_negative_resistance(lower))
}
