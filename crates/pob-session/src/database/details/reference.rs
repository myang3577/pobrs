//! The details of the entries of the reference data.

use pob_data_gen::reference::{ReferenceCategory, ReferenceData, ReferenceTable};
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
    let sections = entry.tables.iter().map(section);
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

/// What the reference data has about the boss `name`: its stats, and the areas where it is the
/// boss. Empty for a monster that is no boss.
pub(super) fn boss(data: &ReferenceData, name: &str) -> Vec<DetailSection> {
    let monsters = data.entries.get(&ReferenceCategory::Monsters);
    let mut monsters = monsters.into_iter().flatten();
    let Some(boss) = monsters.find(|monster| monster.name == name) else {
        return Vec::new();
    };
    let table = |title| boss.tables.iter().find(|table| table.title == title);
    let Some(areas) = table("Boss of") else {
        return Vec::new();
    };
    let stats = table("Versions").map_or_else(
        || {
            // The skills are in a section of the Spectre.
            let stats = boss.facts.iter().filter(|fact| fact.label != "Skills");
            let (columns, row) = stats
                .map(|stat| (stat.label.clone(), stat.value.clone()))
                .unzip();
            (columns, vec![row])
        },
        |versions| (versions.columns.clone(), versions.rows.clone()),
    );
    let (columns, rows) = stats;
    let stats = DetailSection {
        title: "As a boss".to_owned(),
        body: SectionBody::Table(Table { columns, rows }),
    };
    vec![section(areas), stats]
}

fn section(table: &ReferenceTable) -> DetailSection {
    DetailSection {
        title: table.title.clone(),
        body: SectionBody::Table(Table {
            columns: table.columns.clone(),
            rows: table.rows.clone(),
        }),
    }
}
