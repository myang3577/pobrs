//! `#skill` of the `PoE` 2 export: the skill header, its levels, and its quality stats.

use std::collections::BTreeSet;

use super::super::dat::{Dat, Row};
use super::super::gem_list::{ExportedGems, base_item, support_name};
use super::super::level::{SkillLevel, write_levels};
use super::super::lua::{capitalise, clean_and_split, skill_args};
use super::super::rules::GlobalTables;
use super::super::shared::{
    write_cast_time, write_description, write_flavour_text, write_skill_types, write_support_flags,
    write_support_types, write_weapon_types,
};
use super::super::syntax::Table;
use super::super::template::Template;
use super::levels::{Quality, read_levels};
use super::stat_set::BaseSet;
use super::weapon_type;
use crate::extract::descriptions::csd_line::sanitise_text;

/// The directive state that a `#skill` reads.
pub(super) struct SkillState<'s> {
    pub(super) no_gem: bool,
    pub(super) add_skill_types: Option<Vec<String>>,
    pub(super) from: Option<&'s str>,
    pub(super) minion_list: Option<&'s [String]>,
    /// The `ActiveSkills.SkillTotem` ids that have a totem monster.
    pub(super) totem_ids: &'s BTreeSet<i32>,
}

/// The state of a skill between `#skill` and `#skillEnd`.
pub(super) struct Skill<'a> {
    pub(super) granted: Row<'a>,
    pub(super) granted_id: String,
    pub(super) is_support: bool,
    pub(super) display_name: String,
    /// The stat rows of each gem level (`baseStatRow`), which later stat sets add to.
    pub(super) base_stat_rows: Vec<Option<Row<'a>>>,
    pub(super) levels: Vec<SkillLevel>,
    /// The 1-based index of the next stat set.
    pub(super) set_index: usize,
    pub(super) base_set: Option<BaseSet>,
    pub(super) add_skill_types: Option<Vec<String>>,
    /// Whether a support's gem has the `meta` tag (`isMeta`), once a stat set found it.
    pub(super) is_meta: bool,
}

/// The rows that a `#skill` reads for its granted effect.
struct SkillRows<'a> {
    granted: Row<'a>,
    active: Option<Row<'a>>,
    gem_effect: Option<Row<'a>>,
    skill_gem: Option<Row<'a>>,
    is_support: bool,
}

impl<'a> SkillRows<'a> {
    fn find(
        dat: &'a Dat,
        gems: &mut ExportedGems,
        template: &str,
        granted_id: &str,
    ) -> Result<Self, String> {
        let granted = dat
            .row_by_str("GrantedEffects", "Id", granted_id)?
            .ok_or_else(|| {
                format!(
                    "Skills/{template}.txt: #skill {granted_id} is not in GrantedEffects. It was \
                     probably renamed or removed in the game data"
                )
            })?;
        // `GetRow` of the list column `AdditionalGrantedEffects` never matches, so only the main
        // effect of a gem finds it.
        let gem_effect = dat.row_by_key("GemEffects", "GrantedEffect", granted)?;
        let skill_gem = match gem_effect {
            Some(effect) => gems.find_skill_gem(dat, effect, "GemEffects")?,
            None => None,
        };
        Ok(Self {
            granted,
            active: granted.link("ActiveSkill", "ActiveSkills")?,
            gem_effect,
            skill_gem,
            is_support: granted.flag("IsSupport")?,
        })
    }

    fn active(&self) -> Result<Row<'a>, String> {
        self.active
            .ok_or_else(|| "an active skill has no ActiveSkill".to_owned())
    }

    /// Writes the name of the skill and returns its display name for the stat set labels. A
    /// skill of a gem is exported with the gem, unless `#noGem` came before it.
    fn write_name(
        &self,
        gems: &mut ExportedGems,
        args: &str,
        no_gem: bool,
        out: &mut Table,
    ) -> Result<String, String> {
        let true_name = gems.true_name(self.gem_effect)?;
        match (self.skill_gem, self.gem_effect) {
            (Some(gem), Some(effect)) if !no_gem => {
                gems.effects.insert(effect.str("Id")?);
                if self.is_support {
                    let name = sanitise_text(&support_name(base_item(gem)?)?);
                    out.set("name", name.as_str());
                    write_description(out, &effect.str("Description")?);
                    return Ok(name);
                }
                let base_type = self.active()?.str("DisplayName")?;
                let name = true_name.unwrap_or_else(|| base_type.clone());
                out.set("name", sanitise_text(&name));
                out.set("baseTypeName", base_type.as_str());
                Ok(name)
            }
            _ => {
                let (_, display_name) = skill_args(args);
                let name = match true_name {
                    _ if display_name != args || self.is_support => display_name.to_owned(),
                    Some(name) => name,
                    None => self.active()?.str("DisplayName")?,
                };
                out.set("name", name.as_str());
                out.set("hidden", true);
                Ok(sanitise_text(&name))
            }
        }
    }
}

impl<'a> Skill<'a> {
    /// Runs `#skill <GrantedEffectId> [<Display name>]` and writes the skill header.
    pub(super) fn start(
        dat: &'a Dat,
        gems: &mut ExportedGems,
        template: &str,
        args: &str,
        state: SkillState<'_>,
        template_out: &mut Template<'_>,
    ) -> Result<Self, String> {
        let (granted_id, _) = skill_args(args);
        let rows = SkillRows::find(dat, gems, template, granted_id)?;
        let globals = template_out.globals();
        let out = template_out.start_skill(granted_id)?;
        let display_name = rows.write_name(gems, args, state.no_gem, out)?;
        // A support of a gem has one level.
        let level_count = if rows.is_support && rows.skill_gem.is_some() && !state.no_gem {
            1
        } else {
            dat.row_list("GrantedEffectsPerLevel", "GrantedEffect", rows.granted)?
                .len()
        };
        write_sources(out, rows.active, &state)?;
        // Upstream clears `noGem` before it checks it again, so any gem gives a colour and a level
        // progression. The colour is the client's, not upstream's attribute rule.
        if let Some(gem) = rows.skill_gem {
            out.set("color", gem.int("GemColour")?);
        }
        let (levels, base_stat_rows) = read_levels(dat, rows.granted, rows.skill_gem, level_count)?;
        let quality = if rows.skill_gem.is_some() && rows.is_support {
            None
        } else {
            Some(Quality::read(dat, rows.granted)?)
        };
        if rows.is_support {
            write_support(dat, out, rows.granted, rows.skill_gem, globals)?;
        } else {
            write_active(
                out,
                rows.granted,
                rows.active()?,
                state.add_skill_types.as_deref(),
                state.totem_ids,
                globals,
            )?;
        }
        if let Some(quality) = &quality {
            quality.write(out);
        }
        write_levels(out, &levels)?;
        Ok(Self {
            granted: rows.granted,
            granted_id: granted_id.to_owned(),
            is_support: rows.is_support,
            display_name,
            base_stat_rows,
            levels,
            set_index: 1,
            base_set: None,
            add_skill_types: state.add_skill_types,
            is_meta: false,
        })
    }
}

/// Writes the icon, the `#from` source, and the `#minionList` of a skill.
fn write_sources(
    out: &mut Table,
    active: Option<Row<'_>>,
    state: &SkillState<'_>,
) -> Result<(), String> {
    if let Some(active) = active {
        out.set("icon", active.str("Icon")?);
    }
    if let Some(from) = state.from {
        out.set(format!("from{}", capitalise(from)), true);
    }
    if let Some(minions) = state.minion_list {
        out.set(
            "minionList",
            Table::sequence(minions.iter().map(String::as_str)),
        );
    }
    Ok(())
}

/// The `SkillTotem` ids of `SkillTotemVariations`: the totem types that have a totem monster.
/// Other ids, such as the one of skills without a totem, have no totem life multiplier.
pub(super) fn totem_ids(dat: &Dat) -> Result<BTreeSet<i32>, String> {
    dat.rows("SkillTotemVariations")?
        .into_iter()
        .map(|row| row.int("SkillTotem"))
        .collect()
}

fn write_support(
    dat: &Dat,
    out: &mut Table,
    granted: Row<'_>,
    skill_gem: Option<Row<'_>>,
    globals: &GlobalTables,
) -> Result<(), String> {
    out.set("support", true);
    let is_trigger = write_support_types(out, granted, globals)?;
    if let Some(gem) = skill_gem {
        write_support_gem(out, support_gem(dat, gem)?)?;
    }
    write_support_flags(out, granted, is_trigger)
}

/// Writes the gem families of a support gem, and the flavour text of a lineage support.
fn write_support_gem(out: &mut Table, support: Row<'_>) -> Result<(), String> {
    let families = support.link_ids("Family", "SupportGemFamily")?;
    if !families.is_empty() {
        out.set("gemFamily", Table::sequence(families));
    }
    if support.flag("Lineage")?
        && let Some(flavour) = support.link("FlavourText", "FlavourText")?
    {
        out.set("isLineage", true);
        write_flavour_text(out, &clean_and_split(&flavour.str("Text")?));
    }
    Ok(())
}

/// The `SupportGems` row of a support gem's base item:
/// `SupportGems:GetRow("SkillGem", SkillGems:GetRow("BaseItemType", BaseItemTypes:GetRow("Id",
/// <id>)))`.
pub(super) fn support_gem<'a>(dat: &'a Dat, skill_gem: Row<'_>) -> Result<Row<'a>, String> {
    let id = base_item(skill_gem)?.str("Id")?;
    let base = dat
        .row_by_str("BaseItemTypes", "Id", &id)?
        .ok_or_else(|| format!("no base item {id}"))?;
    let gem = dat
        .row_by_key("SkillGems", "BaseItemType", base)?
        .ok_or_else(|| format!("no skill gem of {id}"))?;
    dat.row_by_key("SupportGems", "SkillGem", gem)?
        .ok_or_else(|| format!("no support gem of {id}"))
}

fn write_active(
    out: &mut Table,
    granted: Row<'_>,
    active: Row<'_>,
    add_skill_types: Option<&[String]>,
    totem_ids: &BTreeSet<i32>,
    globals: &GlobalTables,
) -> Result<(), String> {
    write_description(out, &active.str("Description")?);
    write_skill_types(out, active, add_skill_types, globals)?;
    let totem = active.int("SkillTotem")?;
    if totem_ids.contains(&totem) {
        out.set("skillTotemId", totem);
    }
    let mut weapons = BTreeSet::new();
    for class in weapon_classes(active)? {
        weapons.extend(weapon_type(&class));
    }
    write_weapon_types(out, &weapons);
    write_cast_time(out, granted)
}

/// The item class ids of an active skill's weapon restriction.
pub(super) fn weapon_classes(active: Row<'_>) -> Result<Vec<String>, String> {
    let Some(requirement) = active.link("WeaponRestrictions", "ActiveSkillWeaponRequirement")?
    else {
        return Ok(Vec::new());
    };
    let mut classes = Vec::new();
    for wieldable in requirement.links("WeaponClass", "WieldableClasses")? {
        let class = wieldable
            .link("ItemClass", "ItemClasses")?
            .ok_or("a wieldable class has no item class")?;
        classes.push(class.str("Id")?);
    }
    Ok(classes)
}
