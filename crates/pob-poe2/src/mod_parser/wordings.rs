//! Chill, penetration, and totem speed wordings (`ModParser.lua:1281`, `3410`, `4112`).

use std::collections::BTreeMap;

use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag, PerStatTag,
};

use super::ParseResult;
use crate::calc::skill_type_id;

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
        "targets can be affected by two of your shocks at the same time" => vec![
            Mod::flag("ShockCanStack"),
            Mod::new("ShockStacksMax", ModType::Override, ModValue::Number(2.0)),
        ],
        "all damage from hits contributes to shock chance" => ["Physical", "Fire", "Cold", "Chaos"]
            .iter()
            .map(|kind| Mod::flag(&format!("{kind}CanShock")))
            .collect(),
        "arcane surge grants more life regeneration rate instead of mana regeneration rate" => {
            vec![Mod::flag("ArcaneSurgeLifeRegen")]
        }
        "enemies chilled by your hits have damage taken increased by chill effect"
        | "enemies chilled by your hits increase damage taken by chill magnitude" => {
            vec![Mod::flag("ChillEffectIncDamageTaken")]
        }
        _ => return None,
    }))
}

/// Parses `#% increased blind effect` (`ModParser.lua:2402-2403`). The effect applies to the enemy.
fn parse_blind_effect(lower: &str) -> Option<ParseResult> {
    let num: f64 = lower
        .strip_suffix("% increased blind effect")
        .or_else(|| lower.strip_suffix("% increased effect of blind from melee weapons"))?
        .parse()
        .ok()?;
    let inner = BTreeMap::from([
        ("name".to_owned(), ModValue::Text("BlindEffect".to_owned())),
        ("type".to_owned(), ModValue::Text("INC".to_owned())),
        ("value".to_owned(), ModValue::Number(num)),
    ]);
    let entry = BTreeMap::from([("mod".to_owned(), ModValue::ListEntry(inner))]);
    Some(parsed(vec![Mod::new(
        "EnemyModifier",
        ModType::List,
        ModValue::ListEntry(entry),
    )]))
}

/// An `EnemyModifier` that adds a `BASE` modifier to the enemy, optionally with a `condition`.
fn enemy_base_mod(name: &str, value: f64, condition: Option<&str>) -> Mod {
    let mut inner = BTreeMap::from([
        ("name".to_owned(), ModValue::Text(name.to_owned())),
        ("type".to_owned(), ModValue::Text("BASE".to_owned())),
        ("value".to_owned(), ModValue::Number(value)),
    ]);
    if let Some(var) = condition {
        inner.insert("condition".to_owned(), ModValue::Text(var.to_owned()));
    }
    let entry = BTreeMap::from([("mod".to_owned(), ModValue::ListEntry(inner))]);
    Mod::new("EnemyModifier", ModType::List, ModValue::ListEntry(entry))
}

/// Parses the exposure and frozen resistance wordings that act on the enemy
/// (`ModParser.lua:3448`, `4376`, `4605`, `ModCache.lua:7273`):
/// `enemies in your presence have [fire|cold|lightning] exposure` (20 exposure),
/// `inflict elemental exposure on hit, lowering total elemental resistances by #%`, and
/// `enemies frozen by you have -#% to cold resistance`.
fn parse_enemy_exposure(lower: &str) -> Option<ParseResult> {
    const ELEMENTS: [&str; 3] = ["Fire", "Cold", "Lightning"];
    if let Some(kind) = lower
        .strip_prefix("enemies in your presence have ")
        .and_then(|rest| rest.strip_suffix("exposure"))
    {
        let kind = kind.trim();
        return Some(parsed(
            ELEMENTS
                .iter()
                .filter(|element| kind.is_empty() || kind.eq_ignore_ascii_case(element))
                .map(|element| enemy_base_mod(&format!("{element}Exposure"), 20.0, None))
                .collect(),
        ))
        .filter(|result| !result.mods.is_empty());
    }
    if let Some(num) = lower
        .strip_prefix("inflict elemental exposure on hit, lowering total elemental resistances by ")
        .and_then(|rest| rest.strip_suffix('%'))
    {
        let value = num.parse().ok()?;
        let mods = ELEMENTS.iter().flat_map(|element| {
            [
                enemy_base_mod(&format!("{element}Exposure"), value, None),
                Mod::flag(&format!("Condition:CanApply{element}Exposure")),
            ]
        });
        return Some(parsed(mods.collect()));
    }
    let num: f64 = lower
        .strip_prefix("enemies frozen by you have -")?
        .strip_suffix("% to cold resistance")?
        .parse()
        .ok()?;
    Some(parsed(vec![enemy_base_mod(
        "ColdResist",
        -num,
        Some("Frozen"),
    )]))
}

/// Parses `#% of [spell] mana cost[s] converted to life cost[s]` (`ModParser.lua:221-222`).
fn parse_mana_cost_converted_to_life(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% of ")?;
    let mut hybrid = Mod::number(
        "HybridManaAndLifeCost_Life",
        ModType::Base,
        num.parse().ok()?,
    );
    match rest {
        "spell mana cost converted to life cost" => {
            hybrid = hybrid.with_tag(ModTag::SkillType {
                skill_type: skill_type_id("Spell"),
                neg: false,
            });
        }
        "skill mana costs converted to life costs" => {}
        _ => return None,
    }
    Some(parsed(vec![hybrid]))
}

/// Parses the Unleash seal wordings (`ModParser.lua:6097-6098`).
fn parse_seals(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("skills supported by unleash have ")?;
    if let Some(num) = rest
        .strip_suffix(" to maximum number of seals")
        .and_then(|n| n.strip_prefix('+'))
    {
        return Some(parsed(vec![Mod::number(
            "SealCount",
            ModType::Base,
            num.parse().ok()?,
        )]));
    }
    let num: f64 = rest
        .strip_suffix("% increased seal gain frequency")?
        .parse()
        .ok()?;
    Some(parsed(vec![Mod::number(
        "SealGainFrequency",
        ModType::Inc,
        num,
    )]))
}

/// Parses `debuffs on you expire #% faster` and `poisons on you expire #% slower`
/// (`ModParser.lua:4231`, `4664`).
fn parse_debuff_expiration(lower: &str) -> Option<ParseResult> {
    let (name, num) = if let Some(rest) = lower.strip_prefix("debuffs on you expire ") {
        ("SelfDebuffExpirationRate", rest.strip_suffix("% faster")?)
    } else {
        let rest = lower.strip_prefix("poisons on you expire ")?;
        (
            "SelfPoisonDebuffExpirationRate",
            rest.strip_suffix("% slower")?,
        )
    };
    let value: f64 = num.parse().ok()?;
    let value = if name == "SelfDebuffExpirationRate" {
        value
    } else {
        -value
    };
    Some(parsed(vec![Mod::number(name, ModType::Base, value)]))
}

/// Parses the inherent rage loss wordings (`ModParser.lua:5950-5953`).
fn parse_inherent_rage_loss(lower: &str) -> Option<ParseResult> {
    if lower == "no inherent loss of rage" {
        return Some(parsed(vec![Mod::flag("InherentRageLossIsPrevented")]));
    }
    if let Some(num) = lower
        .strip_prefix("inherent rage loss starts ")
        .and_then(|rest| {
            rest.strip_suffix(" seconds later")
                .or_else(|| rest.strip_suffix(" second later"))
        })
    {
        let value: f64 = num.parse().ok()?;
        return Some(parsed(vec![Mod::number(
            "InherentRageLossDelay",
            ModType::Base,
            value,
        )]));
    }
    let rest = lower.strip_prefix("inherent loss of rage is ")?;
    let (num, sign) = rest
        .strip_suffix("% slower")
        .map(|n| (n, -1.0))
        .or_else(|| rest.strip_suffix("% faster").map(|n| (n, 1.0)))?;
    let value: f64 = num.parse().ok()?;
    Some(parsed(vec![Mod::number(
        "InherentRageLoss",
        ModType::Inc,
        sign * value,
    )]))
}

/// Parses `+#% to quality of all skills` and its negative form (`ModParser.lua:3535`).
fn parse_all_skills_quality(lower: &str) -> Option<ParseResult> {
    let signed = lower.strip_suffix("% to quality of all skills")?;
    if !signed.starts_with(['+', '-']) {
        return None;
    }
    let num: f64 = signed.parse().ok()?;
    Some(parsed(vec![Mod::number(
        "ActiveGemQuality",
        ModType::Base,
        num,
    )]))
}

/// Parses `gain #% of damage as extra damage of all elements` (`ModParser.lua:3753`).
fn parse_extra_all_elements(lower: &str) -> Option<ParseResult> {
    let num: f64 = lower
        .strip_prefix("gain ")?
        .strip_suffix("% of damage as extra damage of all elements")?
        .parse()
        .ok()?;
    Some(parsed(
        ["Lightning", "Cold", "Fire"]
            .iter()
            .map(|element| Mod::number(&format!("DamageGainAs{element}"), ModType::Base, num))
            .collect(),
    ))
}

/// Parses `#% increased damage for each type of elemental ailment on enemy` (`ModParser.lua:3877`).
fn parse_damage_per_ailment_type(lower: &str) -> Option<ParseResult> {
    let num: f64 = lower
        .strip_suffix("% increased damage for each type of elemental ailment on enemy")?
        .parse()
        .ok()?;
    Some(parsed(
        ["Electrocuted", "Frozen", "Chilled", "Ignited", "Shocked"]
            .iter()
            .map(|ailment| {
                Mod::number("Damage", ModType::Inc, num).with_tag(ModTag::ActorCondition {
                    actor: Some("enemy".to_owned()),
                    var: Some((*ailment).to_owned()),
                    neg: false,
                })
            })
            .collect(),
    ))
}

/// Parses `damage penetrates #% <element> resistance` and `... of enemy elemental resistances`,
/// with an optional `while shapeshifted` suffix.
fn parse_penetration(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("damage penetrates ")?;
    let (rest, shapeshifted) = rest
        .strip_suffix(" while shapeshifted")
        .map_or((rest, false), |stem| (stem, true));
    let (num, rest) = rest.split_once("% ")?;
    let name = match rest.strip_prefix("of enemy ").unwrap_or(rest) {
        "elemental resistances" => "ElementalPenetration",
        "fire resistance" => "FirePenetration",
        "cold resistance" => "ColdPenetration",
        "lightning resistance" => "LightningPenetration",
        "chaos resistance" => "ChaosPenetration",
        _ => return None,
    };
    let mut penetration = Mod::number(name, ModType::Base, num.parse().ok()?);
    if shapeshifted {
        penetration = penetration.with_tag(ModTag::condition("Shapeshifted"));
    }
    Some(parsed(vec![penetration]))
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
    let (rest, per_totem) = rest
        .strip_suffix(" per summoned totem")
        .map_or((rest, false), |stem| (stem, true));
    let num: f64 = rest.strip_suffix(suffix)?.parse().ok()?;
    let mut speed = Mod::number("Speed", ModType::Inc, num)
        .with_flags(flags)
        .with_keyword_flags(KeywordFlags::TOTEM);
    if per_totem {
        speed = speed.with_tag(ModTag::PerStat(PerStatTag {
            stat: "TotemsSummoned".to_owned(),
            ..PerStatTag::default()
        }));
    }
    Some(parsed(vec![speed]))
}

/// Parses `totems gain +#% to [all] [maximum] [<element>] resistance(s)` (`ModParser.lua:4741`).
fn parse_totem_resistance(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("totems gain +")?;
    let (num, rest) = rest.split_once("% to ")?;
    let name = match rest {
        "all elemental resistances" => "TotemElementalResist".to_owned(),
        "all maximum elemental resistances" => "TotemElementalResistMax".to_owned(),
        other => {
            let element = other.strip_suffix(" resistance")?;
            let mut chars = element.chars();
            let first = chars.next()?.to_uppercase();
            format!("Totem{first}{}Resist", chars.as_str())
        }
    };
    Some(parsed(vec![Mod::number(
        &name,
        ModType::Base,
        num.parse().ok()?,
    )]))
}

/// Parses `totems reserve # spirit each` (`ModParser.lua:4744`).
fn parse_totem_spirit_reservation(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("totems reserve ")?
        .strip_suffix(" spirit each")?;
    Some(parsed(vec![
        Mod::flag("AncestralBond"),
        Mod::number("ExtraSpirit", ModType::Base, num.parse().ok()?).with_tag(ModTag::SkillType {
            skill_type: skill_type_id("SummonsTotem"),
            neg: false,
        }),
    ]))
}

/// Parses `triggered spells deal #% increased spell damage`.
fn parse_triggered_spell_damage(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("triggered spells deal ")?
        .strip_suffix("% increased spell damage")?;
    Some(parsed(vec![
        Mod::number("Damage", ModType::Inc, num.parse().ok()?)
            .with_flags(ModFlags::SPELL)
            .with_keyword_flags(KeywordFlags::SPELL)
            .with_tag(ModTag::SkillType {
                skill_type: skill_type_id("Triggered"),
                neg: false,
            }),
    ]))
}

/// Reads `meta`, `minion`, `herald`, or `non-minion` and returns the tag of that skill group.
fn skill_group_tag(group: &str) -> Option<ModTag> {
    let (name, neg) = match group {
        "non-minion" => ("Minion", true),
        "meta" => ("Meta", false),
        "minion" => ("Minion", false),
        "herald" => ("Herald", false),
        _ => return None,
    };
    Some(ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg,
    })
}

/// Parses `<group> skills have #% increased|reduced|more|less reservation efficiency`, and
/// `#% increased|reduced reservation efficiency of <group> skills` (`ModParser.lua:226`).
fn parse_group_reservation_efficiency(lower: &str) -> Option<ParseResult> {
    let (group, rest) = if let Some((group, rest)) = lower.split_once(" skills have ") {
        (group, rest.strip_suffix(" reservation efficiency")?)
    } else {
        let rest = lower.strip_suffix(" skills")?;
        let (head, group) = rest.rsplit_once(" reservation efficiency of ")?;
        (group, head)
    };
    let (num, form) = rest.split_once("% ")?;
    let (mod_type, sign) = match form {
        "increased" => (ModType::Inc, 1.0),
        "reduced" => (ModType::Inc, -1.0),
        "more" => (ModType::More, 1.0),
        "less" => (ModType::More, -1.0),
        _ => return None,
    };
    let value = sign * num.parse::<f64>().ok()?;
    Some(parsed(vec![
        Mod::number("ReservationEfficiency", mod_type, value).with_tag(skill_group_tag(group)?),
    ]))
}

/// Parses `persistent buffs have #% less reservation` (`ModParser.lua:230`).
fn parse_persistent_buff_reservation(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("persistent buffs have ")?
        .strip_suffix("% less reservation")?;
    let tag = |name: &str| ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg: false,
    };
    Some(parsed(vec![
        Mod::number("Reserved", ModType::More, -num.parse::<f64>().ok()?)
            .with_tag(tag("Persistent"))
            .with_tag(tag("Buff")),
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

/// Parses `#% increased|more accuracy rating at close range` (`ModParser.lua:2663-2664`). The
/// mod is `AccuracyVsEnemy`, so it changes the hit chance and not the displayed accuracy.
fn parse_close_range_accuracy(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% ")?;
    let mod_type = match rest.strip_suffix(" accuracy rating at close range")? {
        "increased" => ModType::Inc,
        "more" => ModType::More,
        _ => return None,
    };
    Some(parsed(vec![
        Mod::number("AccuracyVsEnemy", mod_type, num.parse().ok()?)
            .with_tag(ModTag::condition("AtCloseRange")),
    ]))
}

/// Parses `grants # passive skill point(s)` (`ModParser.lua:2786`).
fn parse_extra_passive_points(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("grants ")?;
    let num = rest
        .strip_suffix(" passive skill points")
        .or_else(|| rest.strip_suffix(" passive skill point"))?;
    Some(parsed(vec![Mod::number(
        "ExtraPoints",
        ModType::Base,
        num.parse().ok()?,
    )]))
}

/// Parses the lucky hit wordings (`ModParser.lua:4322-4335`).
fn parse_lucky_hits(lower: &str) -> Option<ParseResult> {
    const TYPES: [&str; 5] = ["Physical", "Fire", "Cold", "Lightning", "Chaos"];
    let capitalised = |word: &str| {
        TYPES
            .iter()
            .find(|name| name.eq_ignore_ascii_case(word))
            .copied()
    };
    let (chance, kind) = if lower == "your damage with hits is lucky" {
        (100.0, "")
    } else if let Some(word) = lower.strip_suffix(" damage with hits is lucky") {
        (100.0, capitalised(word)?)
    } else {
        let (num, rest) = lower.split_once("% chance for ")?;
        let word = rest
            .strip_suffix("damage with hits to be lucky")?
            .trim_end();
        let kind = if word.is_empty() {
            ""
        } else {
            capitalised(word)?
        };
        (num.parse().ok()?, kind)
    };
    Some(parsed(vec![Mod::number(
        &format!("{kind}LuckyHitsChance"),
        ModType::Base,
        chance,
    )]))
}

/// Parses `#% chance to gain arcane surge when you deal a critical hit` (`ModParser.lua:92`,
/// `975`). Upstream ignores the chance and reads the `CritRecently` condition.
fn parse_arcane_surge_on_crit(lower: &str) -> Option<ParseResult> {
    let chance =
        lower.strip_suffix("% chance to gain arcane surge when you deal a critical hit")?;
    if chance.is_empty() || !chance.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(parsed(vec![
        Mod::flag("Condition:ArcaneSurge").with_tag(ModTag::condition("CritRecently")),
    ]))
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_wording(lower: &str) -> Option<ParseResult> {
    parse_chill_effect(lower)
        .or_else(|| super::defence::parse_surrounded_minimum(lower))
        .or_else(|| parse_arcane_surge_on_crit(lower))
        .or_else(|| parse_close_range_accuracy(lower))
        .or_else(|| parse_blind_effect(lower))
        .or_else(|| parse_enemy_exposure(lower))
        .or_else(|| parse_mana_cost_converted_to_life(lower))
        .or_else(|| parse_seals(lower))
        .or_else(|| parse_debuff_expiration(lower))
        .or_else(|| parse_extra_passive_points(lower))
        .or_else(|| parse_inherent_rage_loss(lower))
        .or_else(|| parse_lucky_hits(lower))
        .or_else(|| parse_all_skills_quality(lower))
        .or_else(|| parse_extra_all_elements(lower))
        .or_else(|| parse_damage_per_ailment_type(lower))
        .or_else(|| parse_penetration(lower))
        .or_else(|| parse_totem_speed(lower))
        .or_else(|| parse_totem_resistance(lower))
        .or_else(|| parse_totem_spirit_reservation(lower))
        .or_else(|| parse_triggered_spell_damage(lower))
        .or_else(|| parse_group_reservation_efficiency(lower))
        .or_else(|| parse_persistent_buff_reservation(lower))
        .or_else(|| parse_flask_charges(lower))
}

/// Reads `if you've consumed a(n) <charge> charge recently` and returns its tag and the rest of
/// the line (`ModParser.lua:1462`).
pub(super) fn take_consumed_charge(line: &str) -> Option<(ModTag, String)> {
    ["Power", "Frenzy", "Endurance"]
        .into_iter()
        .find_map(|kind| {
            ["a", "an"].into_iter().find_map(|article| {
                let phrase = format!(
                    "if you've consumed {article} {} charge recently",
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
        })
}
