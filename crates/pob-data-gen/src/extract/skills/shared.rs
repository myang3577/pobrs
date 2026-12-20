//! The parts of upstream `Export/Scripts/skills.lua` that both games share.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::dat::Row;
use super::lua::{description, num};

/// `mapAST`: a skill type as the Lua constant `SkillType.<Id>`.
pub(super) fn skill_type(row: Row<'_>) -> Result<String, String> {
    Ok(format!("SkillType.{}", row.str("Id")?))
}

/// Writes `\tdescription = "..."` when `text` is not empty.
pub(super) fn write_description(out: &mut String, text: &str) {
    if !text.is_empty() {
        let _ = writeln!(out, "\tdescription = \"{}\",", description(text));
    }
}

/// Writes the skill type lists of a support and returns whether it adds `Triggered`
/// (`isTrigger`).
pub(super) fn write_support_types(out: &mut String, granted: Row<'_>) -> Result<bool, String> {
    let mut is_trigger = false;
    for (key, column) in [
        ("requireSkillTypes", "SupportTypes"),
        ("addSkillTypes", "AddTypes"),
        ("excludeSkillTypes", "ExcludeTypes"),
    ] {
        let _ = write!(out, "\t{key} = {{ ");
        for row in granted.links(column, "ActiveSkillType")? {
            let name = skill_type(row)?;
            is_trigger |= column == "AddTypes" && name == "SkillType.Triggered";
            let _ = write!(out, "{name}, ");
        }
        out.push_str("},\n");
    }
    Ok(is_trigger)
}

/// Writes `isTrigger`, `supportGemsOnly`, and `ignoreMinionTypes` of a support.
pub(super) fn write_support_flags(
    out: &mut String,
    granted: Row<'_>,
    is_trigger: bool,
) -> Result<(), String> {
    if is_trigger {
        out.push_str("\tisTrigger = true,\n");
    }
    if granted.flag("SupportGemsOnly")? {
        out.push_str("\tsupportGemsOnly = true,\n");
    }
    if granted.flag("IgnoreMinionTypes")? {
        out.push_str("\tignoreMinionTypes = true,\n");
    }
    Ok(())
}

/// Writes `skillTypes`, with the types of `#addSkillTypes`, and `minionSkillTypes` of an active
/// skill.
pub(super) fn write_skill_types(
    out: &mut String,
    active: Row<'_>,
    add_skill_types: Option<&[String]>,
) -> Result<(), String> {
    out.push_str("\tskillTypes = { ");
    for row in active.links("SkillTypes", "ActiveSkillType")? {
        let _ = write!(out, "[{}] = true, ", skill_type(row)?);
    }
    for name in add_skill_types.unwrap_or_default() {
        let _ = write!(out, "[SkillType.{name}] = true, ");
    }
    out.push_str("},\n");
    let minion_types = active.links("MinionSkillTypes", "ActiveSkillType")?;
    if !minion_types.is_empty() {
        out.push_str("\tminionSkillTypes = { ");
        for row in minion_types {
            let _ = write!(out, "[{}] = true, ", skill_type(row)?);
        }
        out.push_str("},\n");
    }
    Ok(())
}

/// Writes `castTime` and `cannotBeSupported` of an active skill.
pub(super) fn write_cast_time(out: &mut String, granted: Row<'_>) -> Result<(), String> {
    let cast_time = f64::from(granted.int("CastTime")?) / 1000.0;
    let _ = writeln!(out, "\tcastTime = {},", num(cast_time));
    if granted.flag("CannotBeSupported")? {
        out.push_str("\tcannotBeSupported = true,\n");
    }
    Ok(())
}

/// Writes `weaponTypes` when `types` is not empty.
pub(super) fn write_weapon_types(out: &mut String, types: &BTreeSet<&str>) {
    if types.is_empty() {
        return;
    }
    out.push_str("\tweaponTypes = {\n");
    for name in types {
        let _ = writeln!(out, "\t\t[\"{name}\"] = true,");
    }
    out.push_str("\t},\n");
}

/// Writes `\t<key> = {"line", "line", },` for flavour text.
pub(super) fn write_flavour_text(out: &mut String, lines: &[String]) {
    out.push_str("\tflavourText = {");
    for line in lines {
        let _ = write!(out, "\"{line}\", ");
    }
    out.push_str("},\n");
}

/// Writes `constantStats`, `stats`, and `notMinionStat` with `indent` before each key.
pub(super) fn write_stats(
    out: &mut String,
    indent: &str,
    constant_stats: &[(String, f64)],
    stats: &[String],
    not_minion_stats: &[String],
) {
    if !constant_stats.is_empty() {
        let _ = writeln!(out, "{indent}constantStats = {{");
        for (stat, value) in constant_stats {
            let _ = writeln!(out, "{indent}\t{{ \"{stat}\", {} }},", num(*value));
        }
        let _ = writeln!(out, "{indent}}},");
    }
    let _ = writeln!(out, "{indent}stats = {{");
    for stat in stats {
        let _ = writeln!(out, "{indent}\t\"{stat}\",");
    }
    let _ = writeln!(out, "{indent}}},");
    if !not_minion_stats.is_empty() {
        let _ = writeln!(out, "{indent}notMinionStat = {{");
        for stat in not_minion_stats {
            let _ = writeln!(out, "{indent}\t\"{stat}\",");
        }
        let _ = writeln!(out, "{indent}}},");
    }
}

/// Writes `baseMods` when `mods` is not empty.
pub(super) fn write_base_mods(out: &mut String, indent: &str, mods: &[String]) {
    if mods.is_empty() {
        return;
    }
    let _ = writeln!(out, "{indent}baseMods = {{");
    for line in mods {
        let _ = writeln!(out, "{indent}\t{line},");
    }
    let _ = writeln!(out, "{indent}}},");
}
