//! Skill fields extracted from the game tables in both games.

use std::collections::BTreeSet;

use super::dat::Row;
use super::lua::description;
use super::rules::GlobalTables;
use super::syntax::{Key, Table, Value};

pub(super) fn write_description(out: &mut Table, text: &str) {
    if !text.is_empty() {
        out.set("description", description(text));
    }
}

pub(super) fn write_support_types(
    out: &mut Table,
    granted: Row<'_>,
    globals: &GlobalTables,
) -> Result<bool, String> {
    let mut is_trigger = false;
    for (key, column) in [
        ("requireSkillTypes", "SupportTypes"),
        ("addSkillTypes", "AddTypes"),
        ("excludeSkillTypes", "ExcludeTypes"),
    ] {
        let mut types = Vec::new();
        for row in granted.links(column, "ActiveSkillType")? {
            let name = row.str("Id")?;
            is_trigger |= column == "AddTypes" && name == "Triggered";
            types.push(globals.reference("SkillType", &name)?);
        }
        out.set(key, Table::sequence(types));
    }
    Ok(is_trigger)
}

pub(super) fn write_support_flags(
    out: &mut Table,
    granted: Row<'_>,
    is_trigger: bool,
) -> Result<(), String> {
    if is_trigger {
        out.set("isTrigger", true);
    }
    if granted.flag("SupportGemsOnly")? {
        out.set("supportGemsOnly", true);
    }
    if granted.flag("IgnoreMinionTypes")? {
        out.set("ignoreMinionTypes", true);
    }
    Ok(())
}

pub(super) fn write_skill_types(
    out: &mut Table,
    active: Row<'_>,
    add_skill_types: Option<&[String]>,
    globals: &GlobalTables,
) -> Result<(), String> {
    let mut types = type_set(active, "SkillTypes", globals)?;
    for name in add_skill_types.unwrap_or_default() {
        types.set(Key::try_from(globals.reference("SkillType", name)?)?, true);
    }
    out.set("skillTypes", types);
    out.set(
        "minionSkillTypes",
        type_set(active, "MinionSkillTypes", globals)?,
    );
    Ok(())
}

fn type_set(active: Row<'_>, column: &str, globals: &GlobalTables) -> Result<Table, String> {
    let mut types = Table::default();
    for row in active.links(column, "ActiveSkillType")? {
        let value = globals.reference("SkillType", &row.str("Id")?)?;
        types.set(Key::try_from(value)?, true);
    }
    Ok(types)
}

pub(super) fn write_cast_time(out: &mut Table, granted: Row<'_>) -> Result<(), String> {
    out.set("castTime", f64::from(granted.int("CastTime")?) / 1000.0);
    if granted.flag("CannotBeSupported")? {
        out.set("cannotBeSupported", true);
    }
    Ok(())
}

pub(super) fn write_weapon_types(out: &mut Table, types: &BTreeSet<&str>) {
    if !types.is_empty() {
        out.set(
            "weaponTypes",
            Table::fields(types.iter().map(|&name| (name, true))),
        );
    }
}

pub(super) fn write_flavour_text(out: &mut Table, lines: &[String]) {
    out.set(
        "flavourText",
        Table::sequence(lines.iter().map(String::as_str)),
    );
}

pub(super) fn write_stats(out: &mut Table, constant_stats: &[(String, f64)], stats: &[String]) {
    if !constant_stats.is_empty() {
        out.set(
            "constantStats",
            Table::sequence(constant_stats.iter().map(|(stat, value)| {
                Table::sequence([Value::from(stat.as_str()), Value::from(*value)])
            })),
        );
    }
    out.set("stats", Table::sequence(stats.iter().map(String::as_str)));
}

pub(super) fn write_base_mods(out: &mut Table, mods: Vec<Value>) {
    if !mods.is_empty() {
        out.set("baseMods", Table::sequence(mods));
    }
}
