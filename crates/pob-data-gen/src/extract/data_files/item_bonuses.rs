//! `PoE` 2 bonuses that equipped items grant: the Wildwood Empowerment of each charm, with the
//! rules of upstream `Export/Scripts/miscdata.lua` that write `Data/CharmEmpowerments.lua`, and the
//! affinity bonuses, with the rules of `Export/Scripts/statLookups.lua` that write
//! `Data/Affinities.lua`.

use std::collections::{BTreeMap, HashMap};

use crate::assets::game_files::OpenInstall;
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{FormatterLookups, StatRange, describe_stats};
use crate::extract::descriptions::poe2_lookups;
use crate::extract::skills::dat::{Dat, Row};
use crate::game_data::AffinityDef;

const TABLES: [&str; 9] = [
    "Affinities",
    "AffinityTypes",
    "BaseItemTypes",
    "BuffDefinitions",
    "BuffTemplates",
    "CharmEmpowerments",
    "Stats",
    "Tags",
    "Words",
];

/// The stat describer of `stat_descriptions.csd`, with the names of the description functions.
pub(super) struct Describer {
    dat: Dat,
    descriptors: StatDescriptorTable,
    lookups: FormatterLookups,
}

impl Describer {
    pub(super) fn load(install: &OpenInstall) -> Result<Self, String> {
        Ok(Self {
            dat: Dat::load(install, &TABLES)?,
            descriptors: StatDescriptorTable::load_files(
                &install.files,
                install.game,
                &["Data/StatDescriptions/stat_descriptions.csd"],
            )?,
            lookups: poe2_lookups::load(&install.files, &install.schema)?,
        })
    }

    fn describe(&self, stats: &[(String, f64)]) -> Vec<String> {
        let stats: HashMap<_, _> = stats
            .iter()
            .map(|(id, value)| {
                let range = StatRange {
                    min: *value,
                    max: *value,
                };
                (id.clone(), range)
            })
            .collect();
        describe_stats(&self.descriptors, &stats, &self.lookups).lines
    }
}

/// The description lines of each charm's Wildwood Empowerment, by lowercase unique charm name or
/// charm base name. A later row for the same name replaces an earlier one.
pub(super) fn charm_empowerments(
    describer: &Describer,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let dat = &describer.dat;
    let mut empowerments = BTreeMap::new();
    for row in dat.rows("CharmEmpowerments")? {
        let template = required(&row, "BuffTemplate", "BuffTemplates")?;
        let definition = required(&template, "BuffDefinition", "BuffDefinitions")?;
        let values = template.ints("StatValues")?;
        let stats = definition
            .link_ids("Stats", "Stats")?
            .into_iter()
            .enumerate()
            .map(|(index, id)| {
                let value = values.get(index).copied().ok_or_else(|| {
                    format!("BuffTemplate of {} has no value for {id}", row_id(&row))
                })?;
                Ok((id, value))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let name = match row.link("Word", "Words")? {
            Some(word) => word.str("Text")?,
            None => required(&row, "BaseItemType", "BaseItemTypes")?.str("Name")?,
        };
        empowerments.insert(name.to_lowercase(), describer.describe(&stats));
    }
    Ok(empowerments)
}

/// The bonuses of each affinity by lowercase name, in the order that equipped items with a
/// modifier of the affinity's tag grant them. A stat without a description keeps an empty line, so
/// that later bonuses keep their item count.
pub(super) fn affinities(describer: &Describer) -> Result<BTreeMap<String, AffinityDef>, String> {
    let dat = &describer.dat;
    let mut affinities = BTreeMap::new();
    for row in dat.rows("Affinities")? {
        let kind = required(&row, "Type", "AffinityTypes")?;
        let tag = required(&kind, "Tag", "Tags")?.str("Id")?;
        let mut lines = Vec::new();
        for index in 1..=7 {
            if let Some(stat) = row.link(&format!("Stat{index}"), "Stats")? {
                let value = f64::from(row.int(&format!("Value{index}"))?);
                lines.push(describer.describe(&[(stat.str("Id")?, value)]).join(" "));
            }
        }
        affinities.insert(row.str("Name")?.to_lowercase(), AffinityDef { tag, lines });
    }
    Ok(affinities)
}

fn required<'a>(row: &Row<'a>, column: &str, table: &'static str) -> Result<Row<'a>, String> {
    row.link(column, table)?
        .ok_or_else(|| format!("{} has no {column}", row_id(row)))
}

fn row_id(row: &Row<'_>) -> String {
    row.str("Id")
        .or_else(|_| row.str("Name"))
        .unwrap_or_else(|_| "a row".to_owned())
}
