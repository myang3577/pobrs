//! The Mercenaries of Trarthus (`PoE` 1).

use super::super::{add_new, fact, is_unused, join_names, lines, named, table};
use super::League;
use crate::extract::skills::dat::Row;
use crate::reference::{ReferenceArt, ReferenceEntry};

/// The columns with the skills that a mercenary can have.
const SKILLS: [&str; 3] = ["Skill1", "Skill2", "Skill3"];

impl League<'_> {
    pub(super) fn mercenaries(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for build in self.dat.rows("MercenaryBuilds")? {
            let name = build.str("BuildName")?;
            let Some(class) = build.link("Class", "MercenaryClasses")? else {
                continue;
            };
            let weapons = weapons(build)?;
            // One class without a weapon is not in the game.
            if is_unused(&name) || weapons.is_empty() {
                continue;
            }
            let icon = class.str("Icon")?;
            // The name of the icon ends with the class, such as `MercClassIconWitch`.
            let kind = icon
                .rsplit_once("MercClassIcon")
                .map_or("Other", |(_, class)| class);
            let attribute = class.link("Attribute", "MercenaryAttributes")?;
            let attribute = attribute.map(|row| row.str("Name")).transpose()?;
            let attribute = attribute.map(|name| fact("Attributes", &name));
            let weapons = fact("Weapons", &join_names(&weapons));
            entries.push(ReferenceEntry {
                facts: attribute.into_iter().chain([weapons]).collect(),
                tables: table("Skills", &["Skill", "Description"], skills(build)?)
                    .into_iter()
                    .collect(),
                ..named(build.str("Id")?, &name, kind)
            });
            if let Some(entry) = entries.last_mut() {
                entry.art = Some(ReferenceArt::File(icon));
            }
        }
        entries.sort_by(|a, b| a.kind.cmp(&b.kind));
        Ok(entries)
    }
}

fn weapons(build: Row<'_>) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for weapon in build.links("WeaponTypes", "MercenaryWieldableTypes")? {
        if let Some(class) = weapon.link("ItemClasses", "ItemClasses")? {
            add_new(&mut names, class.str("Name")?);
        }
    }
    Ok(names)
}

/// The skills that the mercenary can have, each with what it does.
fn skills(build: Row<'_>) -> Result<Vec<Vec<String>>, String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for column in SKILLS {
        for skill in build.links(column, "MercenarySkills")? {
            let name = skill.str("Name")?;
            let is_known = rows.iter().any(|row| row[0] == name);
            if !is_unused(&name) && !is_known {
                rows.push(vec![name, lines(&skill.str("Description")?).join(" ")]);
            }
        }
    }
    Ok(rows)
}
