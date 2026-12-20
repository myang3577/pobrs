//! Gem fields extracted from the `PoE` 2 game tables.

use super::super::dat::{Dat, Row};
use super::super::gem_list::{
    ExportedGems, ExtractedGem, GemList, GemRows, natural_max_level, requirement,
};
use super::super::syntax::integer;
use super::skill::support_gem;
use super::weapon_type;
use crate::extract::descriptions::csd_line::{escape_ggg_string, sanitise_text};

pub(in super::super) const GEM_LIST: GemList = GemList {
    effects: "GemEffects",
    once: false,
    read: read_gem,
};

fn read_gem(dat: &Dat, gems: &ExportedGems, rows: &GemRows<'_>) -> Result<ExtractedGem, String> {
    let name = sanitise_text(&gems.gem_name(rows.base, &rows.id)?);
    let (mut gem, names) = rows.extract(name)?;
    let (gem_type, tags) = names
        .split_first()
        .ok_or_else(|| format!("{} has no named tag for its gem type", rows.id))?;
    gem.gem.gem_type = Some(gem_type.clone());
    gem.gem.tag_string = tags.join(", ");
    if rows.skill_gem.flag("IsSupport")? {
        let families = support_gem(dat, rows.skill_gem)?
            .links("Family", "SupportGemFamily")?
            .iter()
            .map(|family| family.str("Name"))
            .collect::<Result<Vec<_>, _>>()?;
        gem.gem.gem_family = (!families.is_empty()).then(|| families.join(", "));
    } else {
        gem.gem.natural_max_level = natural_max_level(dat, rows.skill_gem)?;
    }
    gem.gem.additional_granted_effect_ids = rows
        .gem_effect
        .link_ids("AdditionalGrantedEffects", "GrantedEffects")?;
    gem.gem.granted_effect_display_order = rows
        .gem_effect
        .ints("GrantedEffectDisplayOrder")?
        .into_iter()
        .map(|index| usize::try_from(integer(index)?).map_err(|err| err.to_string()))
        .collect::<Result<_, _>>()?;
    let active = rows.granted.link("ActiveSkill", "ActiveSkills")?;
    let requirements = weapon_requirements(active)?;
    gem.gem.weapon_requirements = (!requirements.is_empty()).then(|| requirements.join(", "));
    gem.gem.tier = Some(requirement(rows.skill_gem, "Tier")?);
    Ok(gem)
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
