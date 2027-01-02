//! The rooms of the Temple of Atzoatl (`PoE` 1) and of the Vaal temple (`PoE` 2).

use std::collections::HashSet;

use super::super::{fact, is_unused, lines, merge_same_names, named};
use super::{League, Row, StatDescriptorTable};
use crate::reference::{ReferenceArt, ReferenceEntry};

const STATS: [&str; 6] = ["Stat1", "Stat2", "Stat3", "Stat4", "Stat5", "Stat6"];

impl League<'_> {
    pub(super) fn temple_of_atzoatl(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for room in self.dat.rows("IncursionRooms")? {
            let name = room.str("Name")?;
            let tier = room.int("Tier")?;
            if is_unused(&name) {
                continue;
            }
            let text = [room.str("Description")?, room.str("FlavourText")?];
            let text = text.iter().map(|text| lines(text));
            let architect = room.link("IncursionArchitectKey", "IncursionArchitect")?;
            let architect = architect
                .map(|row| row.link("MonsterVarietiesKey", "MonsterVarieties"))
                .transpose()?;
            let architect = architect.flatten().map(|row| row.str("Name")).transpose()?;
            let upgrade = room.link("RoomUpgrade_IncursionRoomsKey", "IncursionRooms")?;
            let upgrade = upgrade.map(|row| row.str("Name")).transpose()?;
            let facts = [("Architect", architect), ("Upgrades to", upgrade)];
            let facts = facts
                .into_iter()
                .filter_map(|(label, value)| value.map(|value| fact(label, &value)));
            let entry = ReferenceEntry {
                text: text.filter(|lines| !lines.is_empty()).collect(),
                facts: facts.collect(),
                art: Some(ReferenceArt::File(room.str("UIIcon")?)),
                ..named(room.str("Id")?, &name, &tier_kind(tier))
            };
            entries.push((tier, entry));
        }
        entries.sort_by_key(|(tier, _)| if *tier == 0 { i32::MAX } else { *tier });
        Ok(entries.into_iter().map(|(_, entry)| entry).collect())
    }

    pub(super) fn vaal_temple(
        &self,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = self.vaal_rooms(descriptions)?;
        for (table, kind, has_icon) in [
            ("Incursion2Medallions", "Medallions", true),
            // The picture of a device is the background of its window.
            ("Incursion2Crafting", "Devices", false),
        ] {
            for row in self.dat.rows(table)? {
                let (id, name) = (row.str("Id")?, row.str("Name")?);
                if is_unused(&name) || id.ends_with("_DEPRECATED") {
                    continue;
                }
                let text = row.str("Description")?.replace("Room: {0}", "a Room");
                let icon = row.str("Icon_DDSFile")?;
                entries.push(ReferenceEntry {
                    text: vec![lines(&text)],
                    art: has_icon.then_some(ReferenceArt::File(icon)),
                    ..named(id, &name, kind)
                });
            }
        }
        Ok(merge_same_names(entries))
    }

    fn vaal_rooms(
        &self,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<ReferenceEntry>, String> {
        let mut with_tiers = HashSet::new();
        for room in self.dat.rows("Incursion2RoomPerLevel")? {
            if room.int("Level")? > 1 {
                with_tiers.extend(
                    room.link("Room", "Incursion2Rooms")?
                        .map(|room| room.index()),
                );
            }
        }
        let mut rooms = Vec::new();
        for room in self.dat.rows("Incursion2RoomPerLevel")? {
            let name = room.str("Name")?;
            let Some(family) = room.link("Room", "Incursion2Rooms")? else {
                continue;
            };
            let text = self.room_text(room, descriptions)?;
            if is_unused(&name) || family.flag("IsPathway")? || text.is_empty() {
                continue;
            }
            let tier = if with_tiers.contains(&family.index()) {
                room.int("Level")?
            } else {
                0
            };
            let icon = room.str("Icon_DDSFile")?;
            let id = format!("Incursion2RoomPerLevel{}", room.index());
            let entry = ReferenceEntry {
                text,
                art: (!icon.is_empty()).then_some(ReferenceArt::File(icon)),
                ..named(id, &name, &tier_kind(tier))
            };
            rooms.push((tier, entry));
        }
        rooms.sort_by_key(|(tier, _)| (*tier == 0, *tier));
        Ok(rooms.into_iter().map(|(_, entry)| entry).collect())
    }

    fn room_text(
        &self,
        room: Row<'_>,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<Vec<String>>, String> {
        let mut text = vec![lines(&room.str("Description")?)];
        if let Some(modifier) = room.link("Mod", "Mods")? {
            text.push(self.room_lines(modifier, room, descriptions)?);
        }
        text.push(lines(&room.str("Description2")?));
        text.retain(|lines| !lines.is_empty());
        Ok(text)
    }

    /// The lines of `modifier` with the values of `room`.
    fn room_lines(
        &self,
        modifier: Row<'_>,
        room: Row<'_>,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<String>, String> {
        let mut stats = Vec::new();
        for (column, value) in STATS.into_iter().zip(room.ints("ModValues")?) {
            if let Some(stat) = modifier.link(column, "Stats")? {
                stats.push((stat.str("Id")?, value));
            }
        }
        let described = self.mods.extractor.describe_values(&stats, descriptions);
        Ok(lines(&described.join("\n")))
    }
}

fn tier_kind(tier: i32) -> String {
    match tier {
        0 => "Other Rooms".to_owned(),
        tier => format!("Tier {tier} Rooms"),
    }
}
