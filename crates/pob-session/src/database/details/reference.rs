//! The details of the entries of the reference data.

use pob_data_gen::reference::{ReferenceCategory, ReferenceData};
use pob_format::localize_number;

use super::{DetailSection, EntryCard, EntryDetails, SectionBody, Table, TextBlock};

/// The details of the entry `key` of `category`.
pub(super) fn reference(
    data: &ReferenceData,
    category: ReferenceCategory,
    key: &str,
) -> Option<EntryDetails> {
    let mut entries = data.entries.get(&category)?.iter();
    let entry = entries.find(|entry| entry.id == key)?;
    let facts = entry.facts.iter().map(|fact| {
        let value = localize_number(&fact.value);
        format!("{}: {value}", fact.label)
    });
    let blocks = entry.text.iter().cloned().chain([facts.collect()]);
    let blocks = blocks.filter(|lines: &Vec<String>| !lines.is_empty());
    let sections = entry.tables.iter().map(|table| DetailSection {
        title: table.title.clone(),
        body: SectionBody::Table(Table {
            columns: table.columns.clone(),
            rows: table.rows.clone(),
        }),
    });
    Some(EntryDetails {
        card: EntryCard::Text(
            blocks
                .map(|lines| TextBlock {
                    heading: None,
                    lines,
                })
                .collect(),
        ),
        sections: sections.collect(),
    })
}
