//! The hideouts.

use super::super::{is_unused, named};
use crate::extract::skills::dat::Dat;
use crate::reference::{ReferenceArt, ReferenceEntry};

/// The hideouts, by name.
pub(super) fn hideouts(dat: &Dat) -> Result<Vec<ReferenceEntry>, String> {
    let mut entries: Vec<ReferenceEntry> = Vec::new();
    for hideout in dat.rows("Hideouts")? {
        let Some(area) = hideout.link("HideoutArea", "WorldAreas")? else {
            continue;
        };
        let name = area.str("Name")?;
        if !hideout.flag("IsEnabled")? || is_unused(&name) {
            continue;
        }
        entries.push(ReferenceEntry {
            art: Some(ReferenceArt::File(hideout.str("HideoutImage")?)),
            ..named(area.str("Id")?, &name, "Hideouts")
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}
