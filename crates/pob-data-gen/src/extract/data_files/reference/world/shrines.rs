//! The shrines and what they do.

use super::is_unused;
use crate::extract::data_files::ModText;
use crate::extract::data_files::reference::{fact, lines};
use crate::extract::skills::dat::{Dat, Row};
use crate::reference::{ReferenceArt, ReferenceEntry};

/// The shrines, without the copies for events and for `PvP`, which have the same names.
pub(super) fn shrines(dat: &Dat, mods: &ModText) -> Result<Vec<ReferenceEntry>, String> {
    let mut entries: Vec<ReferenceEntry> = Vec::new();
    for shrine in dat.rows("Shrines")? {
        let text = |column| -> Result<String, String> {
            let string = shrine.link(column, "ClientStrings")?;
            string.map_or(Ok(String::new()), |string| string.str("Text"))
        };
        let name = text("Name")?.trim().to_owned();
        if is_unused(&name) || entries.iter().any(|entry| entry.name == name) {
            continue;
        }
        let (effect, icon) = effect(mods, shrine)?;
        let mut blocks = effect;
        blocks.push(lines(&text("Description")?));
        blocks.retain(|block| !block.is_empty());
        let duration = shrine.int("Duration")?;
        let is_lesser = shrine.flag("LesserShrine")?;
        entries.push(ReferenceEntry {
            id: shrine.str("Id")?,
            name,
            kind: if is_lesser {
                "Lesser Shrines"
            } else {
                "Shrines"
            }
            .to_owned(),
            text: blocks,
            facts: (duration > 0)
                .then(|| fact("Duration", &format!("{duration} s")))
                .into_iter()
                .collect(),
            tables: Vec::new(),
            art: icon.map(ReferenceArt::File),
        });
    }
    entries.sort_by(|a, b| (b.kind.as_str(), &a.name).cmp(&(a.kind.as_str(), &b.name)));
    Ok(entries)
}

/// What the buff of `shrine` does, with its stats, and the icon of the buff.
fn effect(mods: &ModText, shrine: Row<'_>) -> Result<(Vec<Vec<String>>, Option<String>), String> {
    let Some(template) = shrine.link("PlayerBuff", "BuffTemplates")? else {
        return Ok((Vec::new(), None));
    };
    let Some(buff) = template.link("BuffDefinition", "BuffDefinitions")? else {
        return Ok((Vec::new(), None));
    };
    let stats = buff.link_ids("Stats", "Stats")?;
    let stats: Vec<_> = stats
        .into_iter()
        .zip(template.ints("StatValues")?)
        .collect();
    let described = mods.describe_stats(&stats);
    let described = lines(&described.join("\n"));
    let icon = match buff.link("Visual", "BuffVisuals")? {
        Some(visual) => Some(visual.str("Icon")?),
        None => None,
    };
    let text = vec![lines(&buff.str("Description")?), described];
    Ok((text, icon.filter(|icon| !icon.is_empty())))
}
