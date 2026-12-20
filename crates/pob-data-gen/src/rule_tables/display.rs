//! The display lists of the sidebar and the Calcs tab (`data-src/<game>/display.json`), from
//! upstream `Modules/BuildDisplayStats.lua` and `Modules/CalcSections.lua`.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::constants::misc_numbers;
use super::{game_dir, read_json};
use crate::assets::export::replace_file_atomic;
use crate::display::DisplayData;

/// The lists of `display.json`. Colors are `{color:<name>}` markers, and a Lua function is
/// `{"function": "<source>"}`.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DisplaySource {
    sidebar: Value,
    minion_sidebar: Value,
    extra_save_stats: Value,
    calc_sections: Value,
}

/// The display file: the lists with the game and the upstream commit that they follow.
#[derive(Serialize)]
struct DisplayFile<'a> {
    game: Game,
    upstream_commit: &'a str,
    #[serde(flatten)]
    lists: DisplaySource,
}

const MISC_PREFIX: &str = "data.misc.";

/// Puts the value of each `data.misc.<name>` in the text of a function, as the functions run
/// outside `PoB`. Only whole numbers can be in the text.
fn inline_misc(text: &str, misc: &BTreeMap<String, f64>) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(MISC_PREFIX) {
        out.push_str(&rest[..start]);
        let after = &rest[start + MISC_PREFIX.len()..];
        let end = after
            .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .unwrap_or(after.len());
        let name = &after[..end];
        let value = misc
            .get(name)
            .filter(|value| value.fract() == 0.0)
            .ok_or_else(|| format!("data.misc.{name} is not a whole number in constants.toml"))?;
        out.push_str(&value.to_string());
        rest = &after[end..];
    }
    out.push_str(rest);
    Ok(out)
}

fn inline_functions(value: &mut Value, misc: &BTreeMap<String, f64>) -> Result<(), String> {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(source)) = object.get_mut("function") {
                *source = inline_misc(source, misc)?;
            }
            object
                .values_mut()
                .try_for_each(|value| inline_functions(value, misc))
        }
        Value::Array(items) => items
            .iter_mut()
            .try_for_each(|value| inline_functions(value, misc)),
        _ => Ok(()),
    }
}

/// Writes the display file of `game` to `out`, after a check that the app can read it.
pub(super) fn export(
    game: Game,
    upstream_commit: &str,
    data_src: &Path,
    out: &Path,
) -> Result<Value, String> {
    let source_path = game_dir(data_src, game).join("display.json");
    let mut lists: DisplaySource = read_json(&source_path)?;
    let misc = misc_numbers(data_src, game)?;
    inline_functions(&mut lists.sidebar, &misc)?;
    inline_functions(&mut lists.minion_sidebar, &misc)?;
    inline_functions(&mut lists.calc_sections, &misc)?;
    let file = DisplayFile {
        game,
        upstream_commit,
        lists,
    };
    let text = serde_json::to_string(&file)
        .map_err(|err| format!("failed to serialize {}: {err}", out.display()))?;
    let data: DisplayData = serde_json::from_str(&text)
        .map_err(|err| format!("invalid display lists in {}: {err}", source_path.display()))?;
    replace_file_atomic(out, &text)?;
    Ok(json!({
        "sidebar_lines": data.sidebar.len(),
        "minion_sidebar_lines": data.minion_sidebar.len(),
        "calc_sections": data.calc_sections.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_get_whole_misc_numbers() -> Result<(), String> {
        let misc = BTreeMap::from([
            ("DotDpsCap".to_owned(), 35_791_394.0),
            ("LowPoolThreshold".to_owned(), 0.5),
        ]);
        let mut value = json!([{ "warn_func": {
            "function": "function(v) return v >= data.misc.DotDpsCap and \"cap\" end"
        } }]);
        inline_functions(&mut value, &misc)?;
        assert_eq!(
            value,
            json!([{ "warn_func": {
                "function": "function(v) return v >= 35791394 and \"cap\" end"
            } }])
        );
        assert!(inline_misc("data.misc.LowPoolThreshold", &misc).is_err());
        assert!(inline_misc("data.misc.Missing", &misc).is_err());
        Ok(())
    }
}
