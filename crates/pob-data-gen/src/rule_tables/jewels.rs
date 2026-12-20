//! The jewel maps: the frozen timeless jewel passives and node index, the `PoE` 1 Abyss notable
//! names, and the `PoE` 2 jewel radii.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{lua_number, read_json, read_toml};
use crate::game_data::{LegionNodeDef, LegionSource, TimelessIndex, ZORATH};

fn encode_legion_nodes(nodes: Vec<LegionNodeDef>) -> Result<Vec<Value>, String> {
    nodes
        .into_iter()
        .map(|node| {
            let stats = node
                .stats
                .into_iter()
                .map(|stat| {
                    Ok(json!({
                        "fmt": stat.fmt,
                        "index": stat.index,
                        "key": stat.key,
                        "max": lua_number(stat.max)?,
                        "min": lua_number(stat.min)?,
                    }))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(json!({
                "id": node.id,
                "name": node.name,
                "sorted_stats": node.sorted_stats,
                "stat_lines": node.stat_lines,
                "stats": stats,
            }))
        })
        .collect()
}

/// `source` as `legion.json` and the bundle write it: numbers in the Lua format, without
/// `abyss_notable_names`.
pub(crate) fn encode_legion_source(source: LegionSource) -> Result<Map<String, Value>, String> {
    let mut legion = Map::new();
    legion.insert(
        "additions".to_owned(),
        Value::Array(encode_legion_nodes(source.additions)?),
    );
    legion.insert(
        "nodes".to_owned(),
        Value::Array(encode_legion_nodes(source.nodes)?),
    );
    Ok(legion)
}

/// The frozen Legion passives (`timeless/legion.json`) with `abyss_notable_names` attached.
pub(super) fn legion(dir: &Path, abyss_notable_names: Map<String, Value>) -> Result<Value, String> {
    let source = LegionSource::from_path(&dir.join("timeless/legion.json"))?;
    let mut legion = encode_legion_source(source)?;
    legion.insert(
        "abyss_notable_names".to_owned(),
        Value::Object(abyss_notable_names),
    );
    Ok(Value::Object(legion))
}

/// The frozen `PoE` 1 timeless jewel node index (`timeless/timeless_index.json`).
pub(super) fn timeless_index(dir: &Path) -> Result<Value, String> {
    let index: TimelessIndex = read_json(&dir.join("timeless/timeless_index.json"))?;
    if index.nodes.is_empty() {
        return Err("timeless/timeless_index.json has no node".to_owned());
    }
    if index.local_to_global.len() != usize::from(ZORATH) {
        return Err(format!(
            "timeless/timeless_index.json has {} local_to_global tables, expected {ZORATH}",
            index.local_to_global.len()
        ));
    }
    serde_json::to_value(&index).map_err(|err| format!("failed to encode timeless_index: {err}"))
}

/// The display names of the Abyss notables by stat id (`abyss_notable_names.toml`).
pub(super) fn abyss_notable_names(dir: &Path) -> Result<Map<String, Value>, String> {
    let names: BTreeMap<String, String> = read_toml(&dir.join("abyss_notable_names.toml"))?;
    if names.is_empty() {
        return Err("abyss_notable_names.toml has no name".to_owned());
    }
    Ok(names
        .into_iter()
        .map(|(stat, name)| (stat, Value::String(name)))
        .collect())
}

/// An entry of upstream `data.jewelRadii["0_1"]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JewelRadius {
    inner: f64,
    outer: f64,
    /// A color code `^xRRGGBB`.
    col: String,
    label: String,
    #[serde(default)]
    increased: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JewelRadii {
    radii: Vec<JewelRadius>,
}

/// `^xRRGGBB` as `#rrggbb`.
fn hex_color(code: &str) -> Result<String, String> {
    code.strip_prefix("^x")
        .filter(|hex| hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit()))
        .map(|hex| format!("#{}", hex.to_ascii_lowercase()))
        .ok_or_else(|| format!("invalid jewel radius color '{code}'"))
}

/// The `PoE` 2 jewel radii in source order, with `PassiveTreeJewelDistanceMultiplier` of `misc`
/// (the extracted `Data/Misc.lua` table) applied.
pub(super) fn jewel_radii(dir: &Path, misc_path: &Path) -> Result<Value, String> {
    let misc: Value = read_json(misc_path)?;
    let multiplier = misc
        .pointer("/gameConstants/PassiveTreeJewelDistanceMultiplier")
        .and_then(Value::as_f64)
        .filter(|multiplier| *multiplier > 0.0)
        .ok_or("Data/Misc.lua has no PassiveTreeJewelDistanceMultiplier")?;
    let source: JewelRadii = read_toml(&dir.join("jewel_radii.toml"))?;
    if source.radii.is_empty() {
        return Err("jewel_radii.toml has no radius".to_owned());
    }
    source
        .radii
        .into_iter()
        .map(|radius| {
            Ok(json!({
                "label": radius.label,
                "inner": lua_number(radius.inner * multiplier)?,
                "outer": lua_number(radius.outer * multiplier)?,
                "color": hex_color(&radius.col)?,
                "increased": radius.increased,
            }))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Value::Array)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_fixtures::DesktopFixture;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A folder with `timeless/<name>` holding `value`.
    fn timeless_dir(label: &str, name: &str, value: &Value) -> Result<DesktopFixture, String> {
        let fixture = DesktopFixture::new(label).map_err(|err| err.to_string())?;
        let dir = fixture.root().join("timeless");
        fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        fs::write(dir.join(name), value.to_string()).map_err(|err| err.to_string())?;
        Ok(fixture)
    }

    fn legion_node() -> Value {
        json!({
            "id": "vaal_small_fire_damage",
            "name": "Fire Damage",
            "sorted_stats": ["fire_damage_+%"],
            "stat_lines": ["(7-12)% increased Fire Damage"],
            "stats": [{ "fmt": "d", "index": 1, "key": "fire_damage_+%", "max": 12, "min": 7 }],
        })
    }

    fn read_legion(label: &str, source: &Value) -> Result<Value, String> {
        let fixture = timeless_dir(label, "legion.json", source)?;
        legion(fixture.root(), Map::new())
    }

    fn index_source(local_to_global: usize) -> Value {
        json!({
            "local_to_global": vec![vec![[0, 0]]; local_to_global],
            "nodes": [{ "id": 6, "index": 0, "size": 28419 }],
            "size": 1,
            "size_notable": 1,
        })
    }

    fn read_index(label: &str, source: &Value) -> Result<Value, String> {
        let fixture = timeless_dir(label, "timeless_index.json", source)?;
        timeless_index(fixture.root())
    }

    #[test]
    fn legion_reads_nodes_and_additions() -> TestResult {
        let source = json!({ "nodes": [legion_node()], "additions": [legion_node()] });
        let legion = read_legion("legion_valid", &source)?;
        assert_eq!(legion["nodes"][0], legion_node());
        assert_eq!(legion["abyss_notable_names"], json!({}));
        Ok(())
    }

    #[test]
    fn legion_rejects_unknown_fields_at_every_level() {
        let mut root = json!({ "nodes": [legion_node()], "additions": [legion_node()] });
        root["extra"] = json!(1);
        let mut node = legion_node();
        node["dn"] = json!("Fire Damage");
        let mut stat = legion_node();
        stat["stats"][0]["step"] = json!(1);
        for (label, source) in [
            ("legion_unknown_root", root),
            (
                "legion_unknown_node",
                json!({ "nodes": [node], "additions": [legion_node()] }),
            ),
            (
                "legion_unknown_stat",
                json!({ "nodes": [legion_node()], "additions": [stat] }),
            ),
        ] {
            let error = read_legion(label, &source).err().unwrap_or_default();
            assert!(error.contains("unknown field"), "{label}: {error}");
        }
    }

    #[test]
    fn legion_needs_nodes_and_additions() {
        let no_nodes = json!({ "nodes": [], "additions": [legion_node()] });
        let error = read_legion("legion_no_nodes", &no_nodes)
            .err()
            .unwrap_or_default();
        assert!(error.ends_with("has no node"), "{error}");
        let no_additions = json!({ "nodes": [legion_node()], "additions": [] });
        let error = read_legion("legion_no_additions", &no_additions)
            .err()
            .unwrap_or_default();
        assert!(error.ends_with("has no addition"), "{error}");
    }

    #[test]
    fn timeless_index_reads_a_table_per_jewel_type() -> TestResult {
        let source = index_source(usize::from(ZORATH));
        assert_eq!(read_index("index_valid", &source)?, source);
        Ok(())
    }

    #[test]
    fn timeless_index_rejects_unknown_fields() {
        let mut root = index_source(usize::from(ZORATH));
        root["version"] = json!(1);
        let mut node = index_source(usize::from(ZORATH));
        node["nodes"][0]["notable"] = json!(true);
        for (label, source) in [("index_unknown_root", root), ("index_unknown_node", node)] {
            let error = read_index(label, &source).err().unwrap_or_default();
            assert!(error.contains("unknown field"), "{label}: {error}");
        }
    }

    #[test]
    fn timeless_index_needs_nodes_and_a_table_per_jewel_type() {
        let mut no_nodes = index_source(usize::from(ZORATH));
        no_nodes["nodes"] = json!([]);
        let error = read_index("index_no_nodes", &no_nodes)
            .err()
            .unwrap_or_default();
        assert!(error.ends_with("has no node"), "{error}");
        for (label, tables) in [
            ("index_no_tables", 0),
            ("index_few_tables", usize::from(ZORATH) - 1),
            ("index_many_tables", usize::from(ZORATH) + 1),
        ] {
            let error = read_index(label, &index_source(tables))
                .err()
                .unwrap_or_default();
            assert!(
                error.contains(&format!("has {tables} local_to_global tables")),
                "{label}: {error}"
            );
        }
    }

    #[test]
    fn colors_become_lowercase_hex() {
        assert_eq!(hex_color("^xBB6600"), Ok("#bb6600".to_owned()));
        assert!(hex_color("^7").is_err());
        assert!(hex_color("#bb6600").is_err());
    }
}
