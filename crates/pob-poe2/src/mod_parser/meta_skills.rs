//! Wordings of meta gem Energy, dodge rolls, and skills that items and passives trigger.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue};

use super::ParseResult;
use crate::calc::skill_type_id;

/// Conditions after `meta skills gain #% increased energy`.
const ENERGY_CONDITIONS: [(&str, &str); 2] = [
    (
        "energy if you've dealt a critical hit recently",
        "CritRecently",
    ),
    ("energy while on full mana", "FullMana"),
];

fn skill_type(name: &str) -> ModTag {
    ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg: false,
    }
}

/// Reads `#% <rest>`.
fn percent(text: &str) -> Option<(f64, &str)> {
    let (num, rest) = text.split_once("% ")?;
    Some((num.parse().ok()?, rest))
}

/// Parses `meta skills gain #% increased|reduced|more energy`, with an optional condition.
fn parse_energy_gain(lower: &str) -> Option<Mod> {
    let (value, rest) = percent(lower.strip_prefix("meta skills gain ")?)?;
    let (form, rest) = rest.split_once(' ')?;
    let (mod_type, value) = match form {
        "increased" => (ModType::Inc, value),
        "reduced" => (ModType::Inc, -value),
        "more" => (ModType::More, value),
        _ => return None,
    };
    let modifier = Mod::number("EnergyGenerated", mod_type, value).with_tag(skill_type("Meta"));
    if rest == "energy" {
        return Some(modifier);
    }
    let (_, condition) = ENERGY_CONDITIONS.iter().find(|(text, _)| *text == rest)?;
    Some(modifier.with_tag(ModTag::condition(condition)))
}

fn parse_energy_spent(lower: &str) -> Option<Mod> {
    let skill_mod = |name: &str, mod_type, value, kind: &str| {
        Mod::number(name, mod_type, value).with_tag(skill_type(kind))
    };
    if lower == "trigger skills refund half of energy spent" {
        return Some(skill_mod(
            "EnergyRefundChance",
            ModType::Base,
            100.0,
            "Triggers",
        ));
    }
    if let Some(rest) = lower.strip_prefix("invocated skills have ") {
        let (value, _) = percent(rest).filter(|(_, rest)| *rest == "increased maximum energy")?;
        return Some(skill_mod(
            "MaximumEnergy",
            ModType::Inc,
            value,
            "Invocation",
        ));
    }
    if let Some(rest) = lower.strip_prefix("invocated spells have ") {
        let (value, _) =
            percent(rest).filter(|(_, rest)| *rest == "chance to consume half as much energy")?;
        return Some(skill_mod(
            "EnergyConsumeHalfChance",
            ModType::Base,
            value,
            "Invocation",
        ));
    }
    let (value, rest) = percent(lower)?;
    match rest {
        "chance for trigger skills to refund half of energy spent" => Some(skill_mod(
            "EnergyRefundChance",
            ModType::Base,
            value,
            "Triggers",
        )),
        "faster dodge roll" => Some(Mod::number("DodgeRollSpeed", ModType::Inc, value)),
        _ => None,
    }
}

/// Whether the line triggers a skill that another line of the same source grants.
fn is_trigger_line(lower: &str) -> bool {
    let Some(rest) = lower.strip_prefix("trigger ") else {
        return false;
    };
    rest.contains(" skill on ") || rest.contains(" every ") && rest.ends_with(" metres travelled")
}

/// Marks the skill of a line such as `Trigger Elemental Storm on Critical Hit with Spells` as
/// triggered. Another line of the same source grants the skill.
fn parse_trigger_on_crit(lower: &str) -> Option<Vec<Mod>> {
    let rest = lower.strip_prefix("trigger ")?;
    let skill = rest
        .strip_suffix(" on melee critical hit")
        .or_else(|| rest.strip_suffix(" on critical hit with spells"))?;
    let data = |key: &str| {
        let entry = BTreeMap::from([
            ("key".to_owned(), ModValue::Text(key.to_owned())),
            ("value".to_owned(), ModValue::Number(1.0)),
        ]);
        Mod::new("SkillData", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::skill_name(&[skill]))
    };
    Some(vec![data("triggered"), data("triggerOnCrit")])
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_meta_skill_wording(lower: &str) -> Option<ParseResult> {
    let mods = if let Some(mods) = parse_trigger_on_crit(lower) {
        mods
    } else if is_trigger_line(lower) {
        Vec::new()
    } else {
        vec![parse_energy_gain(lower).or_else(|| parse_energy_spent(lower))?]
    };
    Some(ParseResult {
        mods,
        unparsed_remainder: None,
    })
}
