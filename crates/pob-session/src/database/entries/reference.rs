//! The entries of the reference data, which no calculation needs.

use pob_data_gen::reference::{ReferenceCategory, ReferenceData, ReferenceEntry};

use super::{DatabaseEntry, EntryArt, EntryFilter};

/// The entries of `category`, in the order of the data.
pub(super) fn reference(data: &ReferenceData, category: ReferenceCategory) -> Vec<DatabaseEntry> {
    let entries = data.entries.get(&category).into_iter().flatten();
    entries.map(entry).collect()
}

fn entry(entry: &ReferenceEntry) -> DatabaseEntry {
    let text = entry.text.iter().flatten();
    let cells = entry.tables.iter().flat_map(|table| &table.rows).flatten();
    DatabaseEntry {
        key: entry.id.clone(),
        name: entry.name.clone(),
        detail: text.clone().next().cloned().unwrap_or_default(),
        group: Some(entry.kind.clone()),
        level: None,
        filters: vec![EntryFilter::Kind(entry.kind.clone())],
        lines: text.chain(cells).cloned().collect(),
        legacy_lines: Vec::new(),
        art: EntryArt::Base(entry.id.clone()),
    }
}
