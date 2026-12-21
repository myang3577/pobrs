//! Skill type ids and names against the `SkillType` table of upstream `Data/Global.lua`, which
//! `data-src/poe2/global.toml` ports.

use std::collections::BTreeMap;
use std::path::Path;

use super::skill_type_name;
use crate::calc::skill::skill_type_id;

/// The names of each `SkillType` value.
fn names_by_value() -> Result<BTreeMap<i64, Vec<String>>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data-src/poe2/global.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let table: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
    let types = table
        .get("skill_types")
        .and_then(toml::Value::as_table)
        .ok_or("global.toml has no [skill_types]")?;
    let mut by_value: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for (name, value) in types {
        let value = value
            .as_integer()
            .ok_or_else(|| format!("SkillType.{name} is not an integer"))?;
        by_value.entry(value).or_default().push(name.clone());
    }
    Ok(by_value)
}

/// Names with one value, such as a type that 1.0 renamed and its older name, have one id. Names
/// with different values have different ids.
#[test]
fn skill_types_with_one_value_have_one_id() -> Result<(), String> {
    let by_value = names_by_value()?;
    let mut values_by_id = BTreeMap::new();
    for (value, names) in &by_value {
        let id = skill_type_id(&names[0]);
        for name in names {
            assert_eq!(skill_type_id(name), id, "{name} and {} differ", names[0]);
        }
        assert_eq!(
            values_by_id.insert(id, *value),
            None,
            "{names:?} share an id"
        );
    }
    Ok(())
}

/// Every skill type has a name for its id, so the mod tables can show it.
#[test]
fn every_skill_type_has_a_name() -> Result<(), String> {
    for names in names_by_value()?.values() {
        let id = skill_type_id(&names[0]);
        let name = skill_type_name(id);
        assert!(
            name.is_some_and(|name| names.iter().any(|n| n == name)),
            "{names:?} show as {name:?}"
        );
    }
    Ok(())
}
