//! The jewel maps: the `PoE` 1 Abyss notable names and the `PoE` 2 jewel radii.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{lua_number, read_json, read_toml};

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
