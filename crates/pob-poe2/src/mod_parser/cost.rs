//! Skill cost wordings: doubled mana costs, rage cost, and costs paid from maximum life
//! (`ModParser.lua:2445`, `2457-2458`, `3701`, `6132`).

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType, PercentStatTag};

use super::ParseResult;
use crate::calc::skill_type_id;

fn parsed(mods: Vec<Mod>) -> ParseResult {
    ParseResult {
        mods,
        unparsed_remainder: None,
    }
}

/// Parses `+# to rage cost`, `skills cost +# rage`, and `+#% additional ... maximum life`
/// cost wordings.
fn parse_cost_base(lower: &str) -> Option<ParseResult> {
    if let Some(num) = lower
        .strip_prefix("skills have +")
        .and_then(|rest| rest.strip_suffix(" to rage cost"))
    {
        return Some(parsed(vec![
            Mod::number("RageCostBase", ModType::Base, num.parse().ok()?),
            Mod::flag("Condition:CanGainRage"),
        ]));
    }
    if let Some(num) = lower
        .strip_prefix("skills cost +")
        .and_then(|rest| rest.strip_suffix(" rage"))
    {
        return Some(parsed(vec![Mod::number(
            "RageCostBase",
            ModType::Base,
            num.parse().ok()?,
        )]));
    }
    let num = lower
        .strip_prefix("non-channelling spells cost an additional ")?
        .strip_suffix("% of your maximum life")?;
    Some(parsed(vec![
        Mod::number("LifeCostBase", ModType::Base, 1.0)
            .with_keyword_flags(KeywordFlags::SPELL)
            .with_tag(ModTag::PercentStat(PercentStatTag {
                stat: "Life".to_owned(),
                percent: Some(num.parse().ok()?),
                floor: true,
                ..PercentStatTag::default()
            }))
            .with_tag(ModTag::SkillType {
                skill_type: skill_type_id("Channel"),
                neg: true,
            }),
    ]))
}

/// Parses `skills from corrupted gems have #% increased cost efficiency during any flask effect`
/// (`ModParser.lua:6183`).
fn parse_corrupted_gem_cost_efficiency(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("skills from corrupted gems have ")?
        .strip_suffix("% increased cost efficiency during any flask effect")?;
    Some(parsed(vec![
        Mod::number("CostEfficiency", ModType::Inc, num.parse().ok()?)
            .with_tag(ModTag::condition("GemCorrupted"))
            .with_tag(ModTag::condition("UsingFlask")),
    ]))
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_cost_wording(lower: &str) -> Option<ParseResult> {
    match lower {
        "mana costs are doubled" | "doubles mana costs" => {
            Some(parsed(vec![Mod::number("ManaCost", ModType::More, 100.0)]))
        }
        "increases and reductions to mana regeneration rate also apply to rage regeneration rate" => {
            Some(parsed(vec![Mod::flag("ManaRegenAppliesToRageRegen")]))
        }
        _ => parse_cost_base(lower).or_else(|| parse_corrupted_gem_cost_efficiency(lower)),
    }
}
