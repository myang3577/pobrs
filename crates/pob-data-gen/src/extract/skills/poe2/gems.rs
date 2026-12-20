//! `Data/Gems.lua` of the `PoE` 2 skill export.

use std::fmt::Write as _;

use super::super::dat::{Dat, Row};
use super::super::gem_list::{ExportedGems, GemList, GemRows, progression_levels};
use super::super::lua::num;
use super::skill::support_gem;
use super::weapon_type;
use crate::extract::descriptions::csd_line::{escape_ggg_string, sanitise_text};

/// The `Data/Gems.lua` of the export.
pub(in super::super) const GEM_LIST: GemList = GemList {
    effects: "GemEffects",
    once: false,
    write: write_gem,
};

fn write_gem<'a>(
    dat: &'a Dat,
    gems: &ExportedGems,
    gem: &GemRows<'a>,
    out: &mut String,
) -> Result<(), String> {
    let id = &gem.id;
    let is_support = gem.skill_gem.flag("IsSupport")?;
    gem.write_head(out, &sanitise_text(&gems.gem_name(gem.base, id)?))?;
    write_effect_lists(out, gem)?;
    gem.write_secondary(out)?;
    // The first named tag is the gem type, the others the tag string.
    let mut names = gem.write_tags(out)?.into_iter();
    let gem_type = names
        .next()
        .ok_or_else(|| format!("{id} has no named tag for its gem type"))?;
    let _ = writeln!(out, "\t\tgemType = \"{gem_type}\",");
    if is_support {
        let families = support_gem(dat, gem.skill_gem)?
            .links("Family", "SupportGemFamily")?
            .iter()
            .map(|family| family.str("Name"))
            .collect::<Result<Vec<_>, _>>()?;
        if !families.is_empty() {
            let _ = writeln!(out, "\t\tgemFamily = \"{}\",", families.join(", "));
        }
    }
    let names: Vec<String> = names.collect();
    let _ = writeln!(out, "\t\ttagString = \"{}\",", names.join(", "));
    let active = gem.granted.link("ActiveSkill", "ActiveSkills")?;
    let requirements = weapon_requirements(active)?;
    if !requirements.is_empty() {
        let _ = writeln!(
            out,
            "\t\tweaponRequirements = \"{}\",",
            requirements.join(", ")
        );
    }
    gem.write_requirements(out)?;
    let _ = writeln!(out, "\t\tTier = {},", gem.skill_gem.int("Tier")?);
    // Upstream gives supports level 1: their level progression is wrong in the game data.
    let levels = if is_support {
        1
    } else {
        progression_levels(dat, gem.skill_gem)?.len().max(1)
    };
    let _ = writeln!(out, "\t\tnaturalMaxLevel = {levels},");
    out.push_str("\t},\n");
    Ok(())
}

/// Writes the additional stat sets, the additional granted effects, and their display order.
fn write_effect_lists(out: &mut String, gem: &GemRows<'_>) -> Result<(), String> {
    let stat_sets = gem
        .granted
        .link_ids("AdditionalStatSets", "GrantedEffectStatSets")?;
    for (count, set) in stat_sets.iter().enumerate() {
        let _ = writeln!(out, "\t\tadditionalStatSet{} = \"{set}\",", count + 1);
    }
    let effects = gem
        .gem_effect
        .link_ids("AdditionalGrantedEffects", "GrantedEffects")?;
    for (count, effect) in effects.iter().enumerate() {
        let _ = writeln!(
            out,
            "\t\tadditionalGrantedEffectId{} = \"{effect}\",",
            count + 1
        );
    }
    let display_order = gem.gem_effect.ints("GrantedEffectDisplayOrder")?;
    if !display_order.is_empty() {
        let order: Vec<String> = display_order.iter().map(|value| num(*value)).collect();
        let _ = writeln!(
            out,
            "\t\tgrantedEffectDisplayOrder = {{ {} }},",
            order.join(", ")
        );
    }
    Ok(())
}

/// The weapon requirement texts of an active skill: the text of its requirement, or the item
/// class category of each weapon class.
fn weapon_requirements(active: Option<Row<'_>>) -> Result<Vec<String>, String> {
    let Some(requirement) = active
        .map(|active| active.link("WeaponRestrictions", "ActiveSkillWeaponRequirement"))
        .transpose()?
        .flatten()
    else {
        return Ok(Vec::new());
    };
    if let Some(text) = requirement.link("String", "ClientStrings")? {
        return Ok(vec![escape_ggg_string(&text.str("Text")?)]);
    }
    let mut names = Vec::new();
    for wieldable in requirement.links("WeaponClass", "WieldableClasses")? {
        let class = wieldable
            .link("ItemClass", "ItemClasses")?
            .ok_or("a wieldable class has no item class")?;
        if weapon_type(&class.str("Id")?).is_some() {
            let category = class
                .link("ItemClassCategory", "ItemClassCategories")?
                .ok_or("an item class has no category")?;
            names.push(escape_ggg_string(&category.str("Name")?));
        }
    }
    Ok(names)
}
