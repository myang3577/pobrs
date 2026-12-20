//! `global.toml`: the `ModFlag`, `KeywordFlag`, and `SkillType` tables of upstream
//! `Data/Global.lua`. The statement lines of the skill templates and the skill files read them.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::super::syntax::Value;
use super::read_rule_file;

/// The largest integer that a Lua number holds exactly (2^53).
const LUA_EXACT_INTEGER: u64 = 1 << 53;

/// The tables of `global.toml`, by name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::skills) struct GlobalTables {
    mod_flags: BTreeMap<String, u64>,
    keyword_flags: BTreeMap<String, u64>,
    skill_types: BTreeMap<String, u64>,
}

impl GlobalTables {
    /// Reads `data-src/<game>/global.toml`.
    pub(in crate::extract::skills) fn read(data_src: &Path, game: Game) -> Result<Self, String> {
        read_rule_file(data_src, game, "global.toml", Self::parse)
    }

    pub(in crate::extract::skills) fn parse(text: &str) -> Result<Self, String> {
        let tables: Self = toml::from_str(text).map_err(|err| err.to_string())?;
        for (_, entries) in tables.lua_tables() {
            for (name, &value) in entries {
                if !is_lua_name(name) {
                    return Err(format!("{name} is not a Lua name"));
                }
                if value == 0 || value > LUA_EXACT_INTEGER {
                    return Err(format!(
                        "{name} = {value} must be a positive exact Lua integer"
                    ));
                }
            }
        }
        Ok(tables)
    }

    pub(super) fn contains(&self, table: &str, name: &str) -> bool {
        self.lua_tables()
            .iter()
            .any(|(kind, entries)| *kind == table && entries.contains_key(name))
    }

    pub(super) fn check_flags(&self, table: &str, bits: u64) -> Result<(), String> {
        let entries = if table == "ModFlag" {
            &self.mod_flags
        } else {
            &self.keyword_flags
        };
        let known = entries.values().fold(0, |mask, value| mask | value);
        let unknown = bits & !known;
        if unknown != 0 {
            return Err(format!("unknown {table} bits {unknown:#x} in {bits:#x}"));
        }
        Ok(())
    }

    pub(in crate::extract::skills) fn reference(
        &self,
        table: &str,
        name: &str,
    ) -> Result<Value, String> {
        let value = self
            .lua_tables()
            .into_iter()
            .find(|(kind, _)| *kind == table)
            .and_then(|(_, entries)| entries.get(name))
            .ok_or_else(|| format!("unknown {table}.{name}"))?;
        value
            .to_string()
            .parse()
            .map(Value::Number)
            .map_err(|err| format!("invalid {table}.{name}: {err}"))
    }

    pub(in crate::extract::skills) fn skill_type_names(
        &self,
    ) -> Result<BTreeMap<i64, &str>, String> {
        let mut names = BTreeMap::new();
        for (name, &value) in &self.skill_types {
            let canonical = match name.as_str() {
                "Hit" => "Damage",
                "ShieldSkill" => "RequiresShield",
                "Strike" => "MeleeSingleTarget",
                "TriggersOtherSkill" => "Triggers",
                "TriggeredByTrap" => "Trapped",
                name => name,
            };
            if self
                .skill_types
                .get(canonical)
                .is_some_and(|&other| other != value)
            {
                return Err(format!("SkillType.{name} and SkillType.{canonical} differ"));
            }
            let index = i64::try_from(value).map_err(|err| err.to_string())?;
            if let Some(previous) = names.insert(index, canonical)
                && previous != canonical
            {
                return Err(format!(
                    "duplicate SkillType value {value} for {previous} and {name}"
                ));
            }
        }
        Ok(names)
    }

    fn lua_tables(&self) -> [(&'static str, &BTreeMap<String, u64>); 3] {
        [
            ("ModFlag", &self.mod_flags),
            ("KeywordFlag", &self.keyword_flags),
            ("SkillType", &self.skill_types),
        ]
    }
}

/// Whether `name` is a Lua identifier, which a table constructor takes as a key.
fn is_lua_name(name: &str) -> bool {
    const KEYWORDS: [&str; 22] = [
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
        "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ];
    !KEYWORDS.contains(&name)
        && name
            .chars()
            .next()
            .is_some_and(|first| !first.is_ascii_digit())
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::GlobalTables;

    #[test]
    fn global_tables_resolve_names() -> Result<(), String> {
        let tables = GlobalTables::parse(
            "[mod_flags]\nSpell = 0x2\n[keyword_flags]\nHit = 0x40000\n[skill_types]\nHit = 8\n",
        )?;
        assert_eq!(
            tables.reference("ModFlag", "Spell")?.number()?.to_bits(),
            2.0_f64.to_bits()
        );
        assert_eq!(tables.skill_type_names()?.get(&8), Some(&"Damage"));
        assert!(tables.reference("SkillType", "Unknown").is_err());
        Ok(())
    }

    #[test]
    fn global_tables_reject_names_and_values_that_lua_cannot_hold() {
        let tables = |entry: &str| {
            GlobalTables::parse(&format!(
                "[mod_flags]\n{entry}\n[keyword_flags]\n[skill_types]\n"
            ))
        };
        assert!(tables("\"Two Words\" = 1").is_err());
        assert!(tables("1H = 1").is_err());
        assert!(tables("Big = 0x20000000000001").is_err());
        assert!(tables("Weapon1H = 0x400000000").is_ok());
        assert!(GlobalTables::parse("[mod_flags]\n[keyword_flags]\n").is_err());
    }
}
