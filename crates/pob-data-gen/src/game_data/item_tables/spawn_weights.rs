//! The estimated spawn weights of the `PoE` 2 modifiers (`data-src/spawn_weights_poe2.json`),
//! from the data file of Craft of Exile. The `PoE` 2 client has only 0 and 1 as weights.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::assets::export::replace_file_atomic;
use crate::game_data::{AffixSource, AffixType, SpawnWeightClass, SpawnWeights};
use crate::rule_tables::{read_json, read_text};

#[derive(Deserialize)]
struct Entries<T> {
    entries: Vec<T>,
}

#[derive(Deserialize)]
struct SourceItem {
    key: String,
    /// An item without modifiers can have no class.
    class: Option<u32>,
}

#[derive(Deserialize)]
struct SourceModifier {
    id: u32,
    key: String,
}

/// The tables of the Craft of Exile data file that hold the weights.
#[derive(Deserialize)]
struct SourceData {
    items: Entries<SourceItem>,
    mods: Entries<SourceModifier>,
    /// The weight of each modifier by item class. The weights 0 and 1 are not measured.
    classmods: BTreeMap<u32, BTreeMap<u32, u32>>,
}

#[derive(Deserialize)]
struct PoolBase {
    base_id: Option<String>,
    name: String,
    item_type: String,
    sub_type: Option<String>,
    tags: BTreeSet<String>,
}

#[derive(Deserialize)]
struct PoolAffix {
    id: String,
    affix_type: AffixType,
    source: AffixSource,
    group: String,
    weight_keys: Vec<String>,
    weight_vals: Vec<u32>,
}

/// The bases and the affixes of the game data bundle.
#[derive(Deserialize)]
struct Bundle {
    bases: Vec<PoolBase>,
    item_affixes: Vec<PoolAffix>,
}

impl PoolBase {
    /// The bases with the same kind have the same modifiers. Only the tags in `asked`, the tags
    /// that modifiers ask for, count.
    fn kind(&self, asked: &BTreeSet<&str>) -> (&str, Option<&str>, BTreeSet<&str>) {
        let tags = self.tags.iter().map(String::as_str);
        let tags = tags.filter(|tag| asked.contains(tag)).collect();
        (&self.item_type, self.sub_type.as_deref(), tags)
    }

    /// The source of the modifiers that the base can drop with.
    fn pool_source(&self) -> AffixSource {
        match self.item_type.as_str() {
            "Jewel" => AffixSource::Jewel,
            "Flask" => AffixSource::Flask,
            "Charm" => AffixSource::Charm,
            _ => AffixSource::Explicit,
        }
    }

    fn rolls(&self, affix: &PoolAffix) -> bool {
        if affix.source != self.pool_source()
            || !matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix)
        {
            return false;
        }
        let mut keys = affix.weight_keys.iter().zip(&affix.weight_vals);
        keys.find(|(key, _)| key.as_str() == "default" || self.tags.contains(*key))
            .is_some_and(|(_, &weight)| weight > 0)
    }
}

impl PoolAffix {
    /// The ID of the modifier in the client.
    fn client_id(&self) -> &str {
        self.id.rsplit(':').next().unwrap_or(&self.id)
    }
}

/// What changes for the items of one class. The modifiers are named by their groups.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct ClassReport {
    /// The old and the new weight of each modifier whose weight changes, by its ID.
    pub(super) changed: BTreeMap<String, (u32, u32)>,
    pub(super) added: BTreeSet<String>,
    pub(super) removed: BTreeSet<String>,
    /// The modifiers that an item of the class can roll and that have no known weight.
    pub(super) unknown: BTreeSet<String>,
}

/// The bases of each item class of `source`. A base that `source` does not have is in the class of
/// the bases of its kind.
fn classes<'a>(source: &SourceData, bundle: &'a Bundle) -> BTreeMap<u32, Vec<&'a PoolBase>> {
    let keys = bundle.item_affixes.iter().flat_map(|it| &it.weight_keys);
    let asked: BTreeSet<&str> = keys.map(String::as_str).collect();
    let items = source.items.entries.iter();
    let by_id: BTreeMap<&str, u32> = items
        .filter_map(|item| Some((item.key.as_str(), item.class?)))
        .collect();
    let class_of = |base: &PoolBase| by_id.get(base.base_id.as_deref()?).copied();
    let bases = bundle.bases.iter();
    let by_kind: BTreeMap<_, u32> = bases
        .filter_map(|base| Some((base.kind(&asked), class_of(base)?)))
        .collect();
    let mut classes: BTreeMap<u32, Vec<&PoolBase>> = BTreeMap::new();
    for base in &bundle.bases {
        let class = class_of(base).or_else(|| by_kind.get(&base.kind(&asked)).copied());
        if let Some(class) = class {
            classes.entry(class).or_default().push(base);
        }
    }
    classes
}

/// The weights of the modifiers that `bases`, the bases of one class, can roll, and what changes
/// from `old`. `known` gives the new weight of a modifier.
fn class_weights(
    bases: &[&PoolBase],
    affixes: &[PoolAffix],
    known: impl Fn(&PoolAffix) -> Option<u32>,
    old: Option<&SpawnWeights>,
) -> (BTreeMap<String, u32>, ClassReport) {
    let old = bases
        .iter()
        .find_map(|base| old?.of_base(base.base_id.as_deref()?));
    let mut weights = BTreeMap::new();
    let mut report = ClassReport::default();
    for affix in affixes {
        if !bases.iter().any(|base| base.rolls(affix)) {
            continue;
        }
        let before = old.and_then(|old| old.get(&affix.id)).copied();
        let now = known(affix);
        match (before, now) {
            (Some(before), Some(now)) if before != now => {
                report.changed.insert(affix.id.clone(), (before, now));
            }
            (None, Some(_)) => {
                report.added.insert(affix.group.clone());
            }
            (Some(_), None) => {
                report.removed.insert(affix.group.clone());
            }
            _ => {}
        }
        if let Some(weight) = now {
            weights.insert(affix.id.clone(), weight);
        } else {
            report.unknown.insert(affix.group.clone());
        }
    }
    (weights, report)
}

/// The weights of `source` for the modifiers that the bases of `bundle` can roll, and what changes
/// from `old` in each class.
fn convert(
    source: &SourceData,
    bundle: &Bundle,
    patch: &str,
    old: Option<&SpawnWeights>,
) -> (SpawnWeights, BTreeMap<String, ClassReport>) {
    let modifiers = source.mods.entries.iter();
    let ids: BTreeMap<&str, u32> = modifiers.map(|it| (it.key.as_str(), it.id)).collect();
    let mut converted = Vec::new();
    let mut reports = BTreeMap::new();
    for (class, bases) in classes(source, bundle) {
        let source_weights = source.classmods.get(&class);
        let known = |affix: &PoolAffix| {
            let weight = source_weights?.get(ids.get(affix.client_id())?)?;
            (*weight > 1).then_some(*weight)
        };
        let (weights, report) = class_weights(&bases, &bundle.item_affixes, known, old);
        // Jewels, flasks, and charms have no measured weights.
        if weights.is_empty() && report.removed.is_empty() {
            continue;
        }
        if let Some(first) = bases.first() {
            let sub_type = first.sub_type.as_deref();
            let kind = sub_type.map_or_else(String::new, |sub_type| format!(" ({sub_type})"));
            let name = format!("{}{kind}: {}", first.item_type, first.name);
            reports.insert(name, report);
        }
        let bases = bases.iter().filter_map(|base| base.base_id.clone());
        converted.push(SpawnWeightClass {
            bases: bases.collect(),
            weights,
        });
    }
    converted.sort_by(|a, b| a.bases.cmp(&b.bases));
    let weights = SpawnWeights {
        patch: patch.to_owned(),
        classes: converted,
    };
    (weights, reports)
}

/// Reads the data file of Craft of Exile, a script that assigns one JSON object.
fn parse_source(text: &str) -> Result<SourceData, String> {
    let start = text.find('{').ok_or("no data in the Craft of Exile file")?;
    let mut values = serde_json::Deserializer::from_str(&text[start..]).into_iter();
    values
        .next()
        .ok_or("no data in the Craft of Exile file")?
        .map_err(|err| format!("invalid Craft of Exile file: {err}"))
}

fn weights_path(data_src: &Path) -> PathBuf {
    data_src.join("spawn_weights_poe2.json")
}

/// The weights of `data_src`. `None` until the file exists.
pub(super) fn read(data_src: &Path) -> Result<Option<SpawnWeights>, String> {
    let path = weights_path(data_src);
    path.exists().then(|| read_json(&path)).transpose()
}

/// Replaces the weights of `data_src` with those of the Craft of Exile file `source` for `patch`,
/// and returns what changes. Only the modifiers and the bases of `bundle` count.
pub(super) fn update(
    source: &Path,
    patch: &str,
    bundle: &Path,
    data_src: &Path,
) -> Result<Value, String> {
    let old = read(data_src)?;
    let source = parse_source(&read_text(source)?)?;
    let (weights, reports) = convert(&source, &read_json(bundle)?, patch, old.as_ref());
    if weights.classes.is_empty() {
        return Err("the Craft of Exile file has no weights for the bundle".to_owned());
    }
    let text = serde_json::to_string_pretty(&weights)
        .map_err(|err| format!("failed to encode the weights: {err}"))?;
    replace_file_atomic(&weights_path(data_src), &format!("{text}\n"))?;
    Ok(json!({
        "old_patch": old.map(|old| old.patch),
        "patch": patch,
        "classes": reports,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> Result<Bundle, serde_json::Error> {
        let affix = |id: &str, source: &str, key: &str| {
            json!({"id": id, "affix_type": "prefix", "source": source, "group": id,
                "weight_keys": [key, "default"], "weight_vals": [1, 0]})
        };
        serde_json::from_value(json!({
            "bases": [
                {"base_id": "Rings/1", "name": "Iron Ring", "item_type": "Ring",
                    "sub_type": null, "tags": ["ring", "default"]},
                // Craft of Exile does not have this one. No modifier asks for its first tag.
                {"base_id": "Rings/2", "name": "New Ring", "item_type": "Ring",
                    "sub_type": null, "tags": ["not_for_sale", "ring", "default"]},
                {"base_id": "Jewels/1", "name": "Ruby", "item_type": "Jewel",
                    "sub_type": null, "tags": ["jewel", "default"]},
            ],
            "item_affixes": [
                affix("Life1", "explicit", "ring"),
                affix("Mana1", "explicit", "ring"),
                affix("Thorns1", "explicit", "ring"),
                affix("Armour1", "explicit", "str_armour"),
                affix("Abyss1", "desecrated", "ring"),
                affix("flask:Charges1", "flask", "default"),
                affix("jewel:Damage1", "jewel", "jewel"),
            ],
        }))
    }

    const SOURCE: &str = r#"coedata={
        "items": {"entries": [{"key": "Rings/1", "class": 33}, {"key": "Jewels/1", "class": 73},
            {"key": "Gold", "class": null}]},
        "mods": {"entries": [
            {"id": 1, "key": "Life1"}, {"id": 2, "key": "Mana1"}, {"id": 3, "key": "Thorns1"},
            {"id": 4, "key": "Armour1"}, {"id": 5, "key": "Abyss1"}, {"id": 6, "key": "Damage1"}]},
        "classmods": {
            "33": {"1": 1000, "2": 250, "3": 1, "4": 500, "5": 1000},
            "73": {"6": 1}}
    };"#;

    #[test]
    fn only_measured_weights_of_modifiers_that_can_roll_count()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = parse_source(SOURCE)?;
        let (weights, reports) = convert(&source, &bundle()?, "1.0", None);
        let expected = BTreeMap::from([("Life1".to_owned(), 1000), ("Mana1".to_owned(), 250)]);
        assert_eq!(weights.classes.len(), 1, "the jewel has no measured weight");
        assert_eq!(weights.of_base("Rings/1"), Some(&expected));
        assert_eq!(weights.of_base("Rings/2"), Some(&expected));
        assert_eq!(weights.of_base("Jewels/1"), None);
        let report = reports.get("Ring: Iron Ring").ok_or("no report")?;
        assert_eq!(report.unknown, BTreeSet::from(["Thorns1".to_owned()]));
        Ok(())
    }

    #[test]
    fn the_report_names_what_changes() -> Result<(), Box<dyn std::error::Error>> {
        let old = SpawnWeights {
            patch: "0.5".to_owned(),
            classes: vec![SpawnWeightClass {
                bases: BTreeSet::from(["Rings/1".to_owned()]),
                weights: BTreeMap::from([("Life1".to_owned(), 800), ("Thorns1".to_owned(), 100)]),
            }],
        };
        let source = parse_source(SOURCE)?;
        let (_, reports) = convert(&source, &bundle()?, "1.0", Some(&old));
        let group = |name: &str| BTreeSet::from([name.to_owned()]);
        let expected = ClassReport {
            changed: BTreeMap::from([("Life1".to_owned(), (800, 1000))]),
            added: group("Mana1"),
            removed: group("Thorns1"),
            unknown: group("Thorns1"),
        };
        assert_eq!(reports.get("Ring: Iron Ring"), Some(&expected));
        Ok(())
    }
}
