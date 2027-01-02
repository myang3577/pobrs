//! The entries of the reference data, which no calculation needs.

use pob_data_gen::reference::{ReferenceArt, ReferenceCategory, ReferenceData, ReferenceEntry};

use super::{DatabaseEntry, EntryArt, EntryFilter};

/// The entries of `category`, in the order of the data.
pub(super) fn reference(data: &ReferenceData, category: ReferenceCategory) -> Vec<DatabaseEntry> {
    let entries = data.entries.get(&category).into_iter().flatten();
    entries.map(|item| entry(category, item)).collect()
}

fn entry(category: ReferenceCategory, entry: &ReferenceEntry) -> DatabaseEntry {
    let text = entry.text.iter().flatten();
    let detail = text.clone().next().cloned();
    let cells = entry.tables.iter().flat_map(|table| &table.rows).flatten();
    let detail = detail.unwrap_or_else(|| {
        if entry.facts.is_empty() {
            cells.clone().next().cloned().unwrap_or_default()
        } else {
            facts(entry)
        }
    });
    DatabaseEntry {
        key: entry.id.clone(),
        name: entry.name.clone(),
        detail: match category {
            // The values of an area or a monster are too many for a row, and a quest has none.
            ReferenceCategory::Areas | ReferenceCategory::Quests | ReferenceCategory::Monsters => {
                entry.kind.clone()
            }
            // The name of a recipe, such as `Gloves`, needs the kind to say what it does.
            ReferenceCategory::BeastRecipes => format!("{detail} · {}", entry.kind),
            _ => detail,
        },
        group: Some(entry.kind.clone()),
        level: None,
        filters: vec![EntryFilter::Kind(entry.kind.clone())],
        lines: text.chain(cells).cloned().collect(),
        legacy_lines: Vec::new(),
        art: match &entry.art {
            Some(ReferenceArt::File(path)) => EntryArt::File(path.clone()),
            Some(ReferenceArt::Item(id)) => EntryArt::Base(id.clone()),
            None if category.has_items() => EntryArt::Base(entry.id.clone()),
            None => EntryArt::None,
        },
    }
}

/// The values of an entry without a text.
fn facts(entry: &ReferenceEntry) -> String {
    let facts = entry.facts.iter();
    let facts: Vec<_> = facts
        .map(|fact| format!("{} {}", fact.label, fact.value))
        .collect();
    facts.join(", ")
}
