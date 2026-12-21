//! Skill-local stat maps and fixed modifiers, including nested LIST modifiers.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use super::super::syntax::{Key, Table, Value, integer};
use super::{Encoder, name_key, number, optional_table, text};

impl Encoder<'_> {
    pub(super) fn add_base_mods(&self, out: &mut Json, skill: &Table) -> Result<(), String> {
        let mods = self.mods(skill.get("baseMods"))?;
        if !mods.is_empty() {
            out["base_mods"] = json!(mods);
        }
        Ok(())
    }

    fn mods(&self, value: &Value) -> Result<Vec<Json>, String> {
        let mut mods = Vec::new();
        for item in optional_table(value)?.into_iter().flat_map(Table::ipairs) {
            let item = item.table()?;
            item.get("name").text()?;
            if item.get("type").text().is_ok() {
                mods.push(self.modifier(item)?);
            }
        }
        Ok(mods)
    }

    pub(super) fn stat_map(&self, value: &Value) -> Result<BTreeMap<String, Json>, String> {
        optional_table(value)?
            .into_iter()
            .flat_map(Table::entries)
            .map(|(key, entry)| {
                let stat = name_key(key)?;
                let mapping = self
                    .entry(entry.table()?)
                    .map_err(|err| format!("{stat}: {err}"))?;
                Ok((stat.to_owned(), mapping))
            })
            .collect()
    }

    fn entry(&self, entry: &Table) -> Result<Json, String> {
        check_fields(entry, true)?;
        let mut mods = Vec::new();
        let mut groups = Vec::new();
        for item in entry.ipairs() {
            let item = item.table()?;
            if item.get("name").is_nil() {
                groups.push(self.group(item)?);
            } else if item.get("type").text().is_ok() {
                mods.push(self.modifier(item)?);
            }
        }
        if i64::try_from(entry.ipairs().count()).ok() != Some(entry.last_index()) {
            return Err("sparse stat map entry".to_owned());
        }
        let mut result = scalars(entry)?;
        result["mods"] = json!(mods);
        result["groups"] = json!(groups);
        result["skill_flag"] = json!(text(entry.get("skillFlag"))?);
        if let Some(ailment) = text(entry.get("fakeHitAilment"))? {
            result["fake_hit_ailment"] = json!(ailment);
        }
        Ok(result)
    }

    fn group(&self, group: &Table) -> Result<Json, String> {
        check_fields(group, false)?;
        let mods = group
            .ipairs()
            .map(|value| self.modifier(value.table()?))
            .collect::<Result<Vec<_>, _>>()?;
        let mut result = scalars(group)?;
        result["mods"] = json!(mods);
        Ok(result)
    }

    fn modifier(&self, modifier: &Table) -> Result<Json, String> {
        let tags = modifier
            .ipairs()
            .map(|value| {
                let tag = value.table()?;
                tag.get("type").text()?;
                self.plain(value)
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(json!({
            "name": modifier.get("name").text()?,
            "mod_type": modifier.get("type").text()?,
            "value": self.plain(modifier.get("value"))?,
            "flags": integer(modifier.get("flags").number()?)?,
            "keyword_flags": integer(modifier.get("keywordFlags").number()?)?,
            "tags": tags,
        }))
    }

    fn plain(&self, value: &Value) -> Result<Json, String> {
        match value {
            Value::Nil => Ok(Json::Null),
            Value::Boolean(value) => Ok(json!(value)),
            Value::Number(value) => Ok(json!(value)),
            Value::Text(value) => Ok(json!(value)),
            Value::Table(table) => self.plain_table(table),
            Value::Function => Err("exported modifier field contains a function".to_owned()),
        }
    }

    fn plain_table(&self, table: &Table) -> Result<Json, String> {
        if table.get("name").text().is_ok()
            && table.get("type").text().is_ok()
            && !table.get("keywordFlags").is_nil()
        {
            return self.modifier(table);
        }
        if table.entries().count() == table.ipairs().count() {
            return table
                .ipairs()
                .map(|value| self.plain(value))
                .collect::<Result<Vec<_>, _>>()
                .map(Json::Array);
        }
        let mut fields = serde_json::Map::new();
        for (key, value) in table.entries() {
            let key = name_key(key)?;
            let value = match key {
                "skillType" => json!(self.type_name(integer(value.number()?)?)?),
                "skillTypeList" => json!(self.type_list(value)?),
                _ => self.plain(value)?,
            };
            fields.insert(key.to_owned(), value);
        }
        Ok(Json::Object(fields))
    }
}

fn check_fields(table: &Table, entry: bool) -> Result<(), String> {
    for (key, _) in table.entries() {
        if let Key::Name(name) = key
            && !matches!(name.as_str(), "div" | "mult" | "value" | "base")
            && !(entry && matches!(name.as_str(), "skillFlag" | "fakeHitAilment"))
        {
            return Err(format!("unknown stat map field {name:?}"));
        }
    }
    Ok(())
}

fn scalars(table: &Table) -> Result<Json, String> {
    let value = match table.get("value") {
        Value::Boolean(true) => Some(1.0),
        value => number(value)?,
    };
    Ok(json!({
        "div": number(table.get("div"))?,
        "mult": number(table.get("mult"))?,
        "value": value,
        "base": number(table.get("base"))?,
    }))
}
