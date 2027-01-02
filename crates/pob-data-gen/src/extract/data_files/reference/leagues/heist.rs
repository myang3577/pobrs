//! Heist (`PoE` 1): the rogues, their jobs and equipment, the contracts, and what to steal.

use super::super::{fact, is_unused, join_names, lines, named, table};
use super::{League, Row, StatDescriptorTable};
use crate::reference::{ReferenceArt, ReferenceEntry};

impl League<'_> {
    pub(super) fn heist(
        &self,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = self.rogues()?;
        entries.append(&mut self.jobs()?);
        entries.append(&mut self.contracts()?);
        entries.append(&mut self.blueprints()?);
        entries.append(&mut self.targets()?);
        entries.append(&mut self.equipment(descriptions)?);
        Ok(entries)
    }

    /// The jobs of a rogue with their highest levels.
    fn jobs_of(rogue: Row<'_>) -> Result<Vec<(String, String)>, String> {
        let jobs = rogue.links("SkillLevel_HeistJobsKeys", "HeistJobs")?;
        let levels = rogue.ints("SkillLevel_Values")?;
        let jobs = jobs.into_iter().zip(levels);
        jobs.map(|(job, level)| Ok((job.str("Name")?, level.to_string())))
            .collect()
    }

    fn rogue_name(rogue: Row<'_>) -> Result<Option<String>, String> {
        let npc = rogue.link("NPCsKey", "NPCs")?;
        npc.map(|npc| npc.str("Name")).transpose()
    }

    fn rogues(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for rogue in self.dat.rows("HeistNPCs")? {
            let Some(name) = Self::rogue_name(rogue)? else {
                continue;
            };
            let jobs = Self::jobs_of(rogue)?.into_iter();
            let jobs = jobs.map(|(job, level)| vec![job, level]).collect();
            entries.push(ReferenceEntry {
                tables: table("Jobs", &["Job", "Highest level"], jobs)
                    .into_iter()
                    .collect(),
                art: Some(ReferenceArt::File(rogue.str("PortraitFile")?)),
                ..named(format!("HeistNPCs{}", rogue.index()), &name, "Rogues")
            });
        }
        Ok(entries)
    }

    fn jobs(&self) -> Result<Vec<ReferenceEntry>, String> {
        let rogues = self.dat.rows("HeistNPCs")?;
        let mut entries = Vec::new();
        for job in self.dat.rows("HeistJobs")? {
            let name = job.str("Name")?;
            let mut rows = Vec::new();
            for rogue in &rogues {
                let jobs = Self::jobs_of(*rogue)?.into_iter();
                for (_, level) in jobs.filter(|(known, _)| *known == name) {
                    rows.extend(Self::rogue_name(*rogue)?.map(|rogue| vec![rogue, level]));
                }
            }
            entries.push(ReferenceEntry {
                tables: table("Rogues", &["Rogue", "Highest level"], rows)
                    .into_iter()
                    .collect(),
                art: Some(ReferenceArt::File(job.str("SkillIcon")?)),
                ..named(job.str("Id")?, &name, "Jobs")
            });
        }
        Ok(entries)
    }

    fn contracts(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for contract in self.dat.rows("HeistContracts")? {
            let Some(item) = contract.link("BaseItemTypesKey", "BaseItemTypes")? else {
                continue;
            };
            let area = contract.link("HeistAreasKey", "HeistAreas")?;
            entries.extend(opens(item, area, "Contracts")?);
        }
        Ok(entries)
    }

    fn blueprints(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for area in self.dat.rows("HeistAreas")? {
            if let Some(item) = area.link("Blueprint_BaseItemTypesKey", "BaseItemTypes")? {
                entries.extend(opens(item, Some(area), "Blueprints")?);
            }
        }
        Ok(entries)
    }

    /// The things that the clients of the contracts want.
    fn targets(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for target in self.dat.rows("HeistObjectives")? {
            let Some(item) = target.link("BaseItemType", "BaseItemTypes")? else {
                continue;
            };
            let client = target.str("Name")?;
            entries.extend(item_entry(item, "Targets")?.map(|entry| {
                // A target without a text is a fight, and its picture is a placeholder.
                let is_thing = !entry.text.is_empty();
                ReferenceEntry {
                    art: entry.art.filter(|_| is_thing),
                    facts: (!client.is_empty())
                        .then(|| fact("Client", &client))
                        .into_iter()
                        .collect(),
                    ..entry
                }
            }));
        }
        Ok(entries)
    }

    fn equipment(&self, descriptions: &StatDescriptorTable) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for row in self.dat.rows("HeistEquipment")? {
            let Some(item) = row.link("BaseItemTypesKey", "BaseItemTypes")? else {
                continue;
            };
            let class = item.link("ItemClass", "ItemClasses")?;
            let class = class.map(|class| class.str("Name")).transpose()?;
            let job = row.link("RequiredJob_HeistJobsKey", "HeistJobs")?;
            let job = job.map_or_else(|| Ok("Any job".to_owned()), |job| job.str("Name"))?;
            let level = row.int("RequiredLevel")?;
            let mut text = Vec::new();
            for modifier in item.links("ImplicitMods", "Mods")? {
                let described = self.describe(modifier, descriptions)?;
                text.push(lines(&described.lines.join("\n")));
            }
            entries.extend(item_entry(item, "Rogue Equipment")?.map(|entry| {
                let class = class.map(|class| fact("Item class", &class));
                let needs = (level > 0).then(|| fact("Requires", &format!("{job} level {level}")));
                ReferenceEntry {
                    text: text.into_iter().chain(entry.text).collect(),
                    facts: class.into_iter().chain(needs).collect(),
                    ..entry
                }
            }));
        }
        Ok(entries)
    }
}

/// The entry of an item that opens `area`, with the jobs that the area can need.
fn opens(
    item: Row<'_>,
    area: Option<Row<'_>>,
    kind: &str,
) -> Result<Option<ReferenceEntry>, String> {
    let Some(mut entry) = item_entry(item, kind)? else {
        return Ok(None);
    };
    if let Some(area) = area {
        if let Some(place) = area.links("WorldAreasKeys", "WorldAreas")?.first() {
            entry.facts.push(fact("Area", &place.str("Name")?));
        }
        let jobs = area.links("HeistJobsKeys", "HeistJobs")?.into_iter();
        let jobs: Vec<_> = jobs
            .map(|job| job.str("Name"))
            .collect::<Result<_, String>>()?;
        entry.facts.push(fact("Jobs", &join_names(&jobs)));
    }
    Ok(Some(entry))
}

/// The entry of `item` with its flavour text.
fn item_entry(item: Row<'_>, kind: &str) -> Result<Option<ReferenceEntry>, String> {
    let name = item.str("Name")?;
    if is_unused(&name) {
        return Ok(None);
    }
    let id = item.str("Id")?;
    let flavour = item.link("FlavourTextKey", "FlavourText")?;
    let flavour = flavour.map(|flavour| flavour.str("Text")).transpose()?;
    Ok(Some(ReferenceEntry {
        text: flavour.iter().map(|text| lines(text)).collect(),
        art: Some(ReferenceArt::Item(id.clone())),
        ..named(id, &name, kind)
    }))
}
