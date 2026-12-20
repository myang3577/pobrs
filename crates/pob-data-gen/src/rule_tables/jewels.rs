//! The jewel maps: the frozen timeless jewel passives and node index, the `PoE` 1 Abyss notable
//! names, and the `PoE` 2 jewel radii.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{lua_number, read_json, read_toml};
use crate::game_data::{LegionNodeDef, TimelessIndex, ZORATH};

/// Frozen Legion passives (`timeless/legion.json`), without `abyss_notable_names`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegionSource {
    nodes: Vec<LegionNodeDef>,
    additions: Vec<LegionNodeDef>,
}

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

/// The frozen Legion passives (`timeless/legion.json`) with `abyss_notable_names` attached.
pub(super) fn legion(dir: &Path, abyss_notable_names: Map<String, Value>) -> Result<Value, String> {
    let source: LegionSource = read_json(&dir.join("timeless/legion.json"))?;
    if source.nodes.is_empty() {
        return Err("timeless/legion.json has no node".to_owned());
    }
    if source.additions.is_empty() {
        return Err("timeless/legion.json has no addition".to_owned());
    }
    let mut legion = Map::new();
    legion.insert(
        "abyss_notable_names".to_owned(),
        Value::Object(abyss_notable_names),
    );
    legion.insert(
        "additions".to_owned(),
        Value::Array(encode_legion_nodes(source.additions)?),
    );
    legion.insert(
        "nodes".to_owned(),
        Value::Array(encode_legion_nodes(source.nodes)?),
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
    use super::*;

    #[test]
    fn colors_become_lowercase_hex() {
        assert_eq!(hex_color("^xBB6600"), Ok("#bb6600".to_owned()));
        assert!(hex_color("^7").is_err());
        assert!(hex_color("#bb6600").is_err());
    }
}
