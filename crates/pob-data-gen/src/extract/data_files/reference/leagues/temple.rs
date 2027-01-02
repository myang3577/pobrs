//! The rooms of the Temple of Atzoatl (`PoE` 1) and of the Vaal temple (`PoE` 2).

use super::super::{fact, is_unused, lines, merge_same_names, named};
use super::League;
use crate::reference::{ReferenceArt, ReferenceEntry};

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
                ..named(room.str("Id")?, name, &tier_kind(tier))
            };
            entries.push((tier, entry));
        }
        entries.sort_by_key(|(tier, _)| if *tier == 0 { i32::MAX } else { *tier });
        Ok(entries.into_iter().map(|(_, entry)| entry).collect())
    }

    pub(super) fn vaal_temple(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut rooms = Vec::new();
        for room in self.dat.rows("Incursion2RoomPerLevel")? {
            let name = room.str("Name")?;
            if is_unused(&name) {
                continue;
            }
            let mut text = vec![lines(&room.str("Description")?)];
            if let Some(modifier) = room.link("Mod", "Mods")? {
                text.push(self.mod_lines(modifier)?);
            }
            text.push(lines(&room.str("Description2")?));
            text.retain(|lines| !lines.is_empty());
            let level = room.int("Level")?;
            let icon = room.str("Icon_DDSFile")?;
            let id = format!("Incursion2RoomPerLevel{}", room.index());
            let entry = ReferenceEntry {
                text,
                art: (!icon.is_empty()).then_some(ReferenceArt::File(icon)),
                ..named(id, name, &tier_kind(level))
            };
            rooms.push((level, entry));
        }
        rooms.sort_by_key(|(level, _)| *level);
        let mut entries: Vec<_> = rooms.into_iter().map(|(_, entry)| entry).collect();
        for (table, kind) in [
            ("Incursion2Medallions", "Medallions"),
            ("Incursion2Crafting", "Devices"),
        ] {
            for row in self.dat.rows(table)? {
                let (id, name) = (row.str("Id")?, row.str("Name")?);
                if !is_unused(&name) && !id.ends_with("_DEPRECATED") {
                    let text = row.str("Description")?.replace("{0}", "#");
                    entries.push(ReferenceEntry {
                        text: vec![lines(&text)],
                        art: Some(ReferenceArt::File(row.str("Icon_DDSFile")?)),
                        ..named(id, name, kind)
                    });
                }
            }
        }
        Ok(merge_same_names(entries))
    }
}

fn tier_kind(tier: i32) -> String {
    match tier {
        0 => "Other Rooms".to_owned(),
        tier => format!("Tier {tier} Rooms"),
    }
}
