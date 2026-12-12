//! Test fixtures of the build planner export: a build as the app holds it, and the exported game
//! data that its build planner file reads. The tests of `pob-app` compare the file with the one of
//! upstream (`tools/parity/build-export`).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use pob_app::{AppState, GameBundle};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;
use serde_json::{Map, Value, json};

/// Options of [`write_fixture`].
#[derive(Debug, Clone)]
pub struct FixtureOptions<'a> {
    /// Exported game data.
    pub data: &'a Path,
    /// Build XML.
    pub build: &'a Path,
    /// Directory for `build.xml` and `data.json`.
    pub out: &'a Path,
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

/// The entries of `array` that `keep` accepts.
fn filtered(array: &Value, keep: impl Fn(&Value) -> bool) -> Value {
    let kept = array.as_array().into_iter().flatten().filter(|v| keep(v));
    Value::Array(kept.cloned().collect())
}

/// A node with the fields that the export reads, and empty values in the other fields.
fn node_slice(node: &Value) -> Value {
    json!({
        "id": node["id"], "name": node["name"], "kind": node["kind"],
        "ascendancy_name": node["ascendancy_name"], "string_id": node["string_id"],
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
        "mastery_effect_ids": [], "free_allocate": node["free_allocate"],
    })
}

/// The tree with the classes and the nodes of the specs of `version`.
fn tree_slice(tree: &Value, doc: &BuildDocument, version: &str) -> Value {
    let nodes: BTreeSet<u64> = (doc.specs.iter())
        .filter(|spec| {
            spec.tree_version
                .as_deref()
                .unwrap_or(default_tree_version(doc.game))
                == version
        })
        .flat_map(|spec| spec.nodes.iter().map(|&id| u64::from(id)))
        .collect();
    let mut slice = tree.clone();
    let kept = filtered(&tree["nodes"], |node| {
        node["id"].as_u64().is_some_and(|id| nodes.contains(&id))
    });
    slice["nodes"] = kept
        .as_array()
        .into_iter()
        .flatten()
        .map(node_slice)
        .collect();
    for class in slice["classes"].as_array_mut().into_iter().flatten() {
        class["background"] = Value::Null;
        for ascendancy in class["ascendancies"].as_array_mut().into_iter().flatten() {
            ascendancy["background"] = Value::Null;
        }
    }
    slice["groups"] = json!([]);
    slice["mastery_effects"] = json!({});
    slice
}

/// The gems and skills of the groups of the build. Skills keep no level rows.
fn skill_slice(data: &Value, doc: &BuildDocument) -> (Value, Value) {
    let gems = doc
        .skill_sets
        .iter()
        .flat_map(|set| &set.groups)
        .flat_map(|g| &g.gems);
    let mut skill_ids: BTreeSet<String> = BTreeSet::new();
    let mut gem_keys: BTreeSet<String> = BTreeSet::new();
    for gem in gems {
        gem_keys.extend(gem.gem_id.iter().cloned());
        gem_keys.insert(gem.name_spec.clone());
        skill_ids.extend(gem.skill_id.iter().cloned());
    }
    let gem_list = filtered(&data["gems"], |gem| {
        gem_keys.contains(&text_of(gem, "id"))
            || gem_keys.contains(&text_of(gem, "name"))
            || skill_ids.contains(&text_of(gem, "granted_effect_id"))
    });
    for gem in gem_list.as_array().into_iter().flatten() {
        skill_ids.insert(text_of(gem, "granted_effect_id"));
        skill_ids.extend(
            gem["secondary_granted_effect_id"]
                .as_str()
                .map(str::to_owned),
        );
        let additional = gem["additional_granted_effect_ids"]
            .as_array()
            .into_iter()
            .flatten();
        skill_ids.extend(additional.filter_map(Value::as_str).map(str::to_owned));
    }
    let mut skills = filtered(&data["skills"], |skill| {
        skill_ids.contains(&text_of(skill, "id"))
    });
    for skill in skills.as_array_mut().into_iter().flatten() {
        skill["levels"] = json!([]);
        skill["skill_types"] = json!([]);
        for set in skill["stat_sets"].as_array_mut().into_iter().flatten() {
            set["levels"] = json!([]);
        }
    }
    (gem_list, skills)
}

/// Whether `c` starts a number of a modifier line.
fn starts_number(c: char) -> bool {
    c.is_ascii_digit() || c == '-'
}

/// `line` with each number and range as `#`, as the keys of `mod_scalability`.
fn line_key(line: &str) -> String {
    let mut key = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '(' && chars.peek().copied().is_some_and(starts_number) {
            let _range: String = chars.by_ref().take_while(|&n| n != ')').collect();
            key.push('#');
        } else if c.is_ascii_digit() {
            while chars.next_if(|n| n.is_ascii_digit() || *n == '.').is_some() {}
            key.push('#');
        } else {
            key.push(c);
        }
    }
    key
}

/// The bases, runes, uniques, and modifier tables that the item texts name.
fn item_slice(data: &Value, doc: &BuildDocument, out: &mut Map<String, Value>) {
    let texts: Vec<&str> = doc.items.iter().map(|item| item.text.as_str()).collect();
    let named = |entry: &Value| {
        let name = text_of(entry, "name");
        !name.is_empty() && texts.iter().any(|text| text.contains(&name))
    };
    for table in ["bases", "runes", "uniques"] {
        out.insert(table.to_owned(), filtered(&data[table], named));
    }
    let keys: BTreeSet<String> = texts
        .iter()
        .flat_map(|text| text.lines())
        .map(|line| {
            line_key(
                line.rsplit('}')
                    .next()
                    .unwrap_or(line)
                    .trim_start_matches(['+', '-']),
            )
            .to_ascii_lowercase()
        })
        .collect();
    let scalability = data["mod_scalability"].as_object().into_iter().flatten();
    let kept: Map<String, Value> = scalability
        .filter(|(key, _)| {
            keys.iter()
                .any(|line| line.contains(&key.trim_start_matches(['+', '-']).to_ascii_lowercase()))
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    out.insert("mod_scalability".to_owned(), Value::Object(kept));
    out.insert(
        "planner_mod_order".to_owned(),
        planner_order_slice(data, &keys),
    );
}

fn planner_order_slice(data: &Value, keys: &BTreeSet<String>) -> Value {
    ["exact", "normalised"]
        .into_iter()
        .map(|table| {
            let orders = data["planner_mod_order"][table]
                .as_object()
                .into_iter()
                .flatten();
            let kept: Map<String, Value> = orders
                .filter(|(key, _)| keys.contains(&line_key(key.trim_start_matches(['+', '-']))))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            (table.to_owned(), Value::Object(kept))
        })
        .collect::<Map<String, Value>>()
        .into()
}

/// Writes `build.xml`, the build after the app imports it, and `data.json`, the part of the
/// exported `PoE` 2 data that its build planner files read.
///
/// # Errors
///
/// Returns a message when a file cannot be read or written, or the build is not a `PoE` 2 build.
pub fn write_fixture(options: &FixtureOptions<'_>) -> Result<String, String> {
    let bundle = GameBundle::load_from_dir(Game::Poe2, options.data).map_err(|e| e.to_string())?;
    let mut state = AppState::default();
    state.load_bundle(bundle);
    let xml = fs::read_to_string(options.build).map_err(|err| err.to_string())?;
    let _summary = state.import_build(&xml).map_err(|err| err.to_string())?;
    let doc = state.active_build().ok_or("no build")?.clone();
    let synced = state.export_build_xml().map_err(|err| err.to_string())?;

    let data = read_json(&options.data.join("game-data-poe2.json"))?;
    let mut trees = Map::new();
    for spec in &doc.specs {
        let version = spec
            .tree_version
            .as_deref()
            .unwrap_or(default_tree_version(doc.game));
        let tree = read_json(&options.data.join(format!("tree-poe2-{version}.json")))?;
        trees.insert(version.to_owned(), tree_slice(&tree, &doc, version));
    }
    let (gems, skills) = skill_slice(&data, &doc);
    let mut tables = Map::new();
    tables.insert("gems".to_owned(), gems);
    tables.insert("skills".to_owned(), skills);
    item_slice(&data, &doc, &mut tables);
    let fixture = json!({ "trees": trees, "data": tables });

    fs::create_dir_all(options.out).map_err(|err| err.to_string())?;
    let text = serde_json::to_string_pretty(&fixture).map_err(|err| err.to_string())?;
    fs::write(options.out.join("data.json"), text).map_err(|err| err.to_string())?;
    fs::write(options.out.join("build.xml"), synced).map_err(|err| err.to_string())?;
    Ok(format!(
        "wrote the fixture of {} to {}",
        options.build.display(),
        options.out.display()
    ))
}
