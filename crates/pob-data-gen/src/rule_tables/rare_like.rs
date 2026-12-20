//! The spawn tags of the `validBases` of the `PoE` 1 rare-like uniques
//! (`data-src/poe1/rare_like_uniques.toml`), as the block of upstream `Modules/Data.lua` that
//! defines `data.rareLikeUniques` makes them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::mod_pools::ModPools;
use super::read_toml;

/// The bases of a rare-like unique.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum ValidBases {
    /// The shown bases of `data.itemBaseLists`: `<type>` or `<type>: <sub type>`.
    List { base_list: String },
    /// One base with extra spawn tags.
    Base {
        base: String,
        #[serde(default)]
        add_tags: Vec<String>,
        #[serde(default)]
        add_veiled_prefix_tags: bool,
    },
}

/// The fields of a bundle base that the rules read.
#[derive(Deserialize)]
struct Base {
    name: String,
    item_type: String,
    sub_type: Option<String>,
    tags: Vec<String>,
    hidden: bool,
}

impl Base {
    /// The key of the base in `data.itemBaseLists`.
    fn list_key(&self) -> String {
        match &self.sub_type {
            Some(sub_type) => format!("{}: {sub_type}", self.item_type),
            None => self.item_type.clone(),
        }
    }
}

/// Whether `tag` matches the Lua pattern `^[%a_]+<suffix>`.
fn matches_tag_pattern(tag: &str, suffix: &str) -> bool {
    tag.match_indices(suffix).any(|(start, _)| {
        start > 0
            && tag[..start]
                .chars()
                .all(|ch| ch.is_ascii_alphabetic() || ch == '_')
    })
}

/// The veiled prefix tags of the spawn weights of the veiled modifiers (upstream
/// `veiledMasterSpawnTags` with "prefix").
fn veiled_prefix_tags(mods: &ModPools) -> Result<BTreeSet<String>, String> {
    Ok(mods
        .pool("ModVeiled")?
        .values()
        .flat_map(|entry| &entry.weight_key)
        .filter(|tag| {
            matches_tag_pattern(tag, "_veiled_prefix") || matches_tag_pattern(tag, "_veiled_suffix")
        })
        .filter(|tag| tag.contains("prefix"))
        .cloned()
        .collect())
}

fn sorted_tags<'a>(tags: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    tags.into_iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The spawn tags of the valid bases of each rare-like unique, by lowercase title. The lists of
/// bases are in the order of the base names.
pub(super) fn unique_valid_bases(
    dir: &Path,
    bundle: &Map<String, Value>,
    mods: &ModPools,
) -> Result<Value, String> {
    let uniques: BTreeMap<String, ValidBases> = read_toml(&dir.join("rare_like_uniques.toml"))?;
    let bases: Vec<Base> = serde_json::from_value(
        bundle
            .get("bases")
            .cloned()
            .ok_or("the game data has no bases")?,
    )
    .map_err(|err| format!("invalid bases in the game data: {err}"))?;
    let by_name = |name: &str| {
        bases
            .iter()
            .find(|base| base.name == name)
            .ok_or_else(|| format!("no base item {name}"))
    };
    let mut out = Map::new();
    for (title, valid) in uniques {
        let tag_lists = match valid {
            ValidBases::List { base_list } => {
                let mut listed: Vec<&Base> = bases
                    .iter()
                    .filter(|base| !base.hidden && base.list_key() == base_list)
                    .collect();
                if listed.is_empty() {
                    return Err(format!("{title}: no shown base in {base_list}"));
                }
                listed.sort_by(|a, b| a.name.cmp(&b.name));
                listed.iter().map(|base| sorted_tags(&base.tags)).collect()
            }
            ValidBases::Base {
                base,
                add_tags,
                add_veiled_prefix_tags,
            } => {
                let veiled = if add_veiled_prefix_tags {
                    veiled_prefix_tags(mods)?
                } else {
                    BTreeSet::new()
                };
                let base = by_name(&base)?;
                vec![sorted_tags(
                    base.tags.iter().chain(&add_tags).chain(&veiled),
                )]
            }
        };
        out.insert(title, json!(tag_lists));
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn veiled_tag_pattern_needs_letters_before_the_suffix() {
        assert!(matches_tag_pattern(
            "catarina_veiled_prefix",
            "_veiled_prefix"
        ));
        assert!(matches_tag_pattern(
            "of_the_order_veiled_suffix",
            "_veiled_suffix"
        ));
        assert!(!matches_tag_pattern("_veiled_prefix", "_veiled_prefix"));
        assert!(!matches_tag_pattern(
            "tier2_veiled_prefix",
            "_veiled_prefix"
        ));
    }
}
