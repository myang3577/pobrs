//! What a player collects: hideouts and achievements.

mod achievements;
mod hideouts;
#[cfg(test)]
mod tests;

use super::Entries;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::skills::dat::Dat;
use crate::reference::ReferenceCategory;

/// The entries of each category about a collection of `install`.
pub(super) fn extract(install: &OpenInstall) -> Result<Entries, String> {
    let tables = ["Achievements", "AchievementItems", "Hideouts", "WorldAreas"].into_iter();
    let tables = tables.map(|name| Ok((name, read_table(install, name)?)));
    let dat = Dat::from_tables(tables.collect::<Result<_, String>>()?);
    Ok(Entries::from([
        (ReferenceCategory::Hideouts, hideouts::hideouts(&dat)?),
        (
            ReferenceCategory::Achievements,
            achievements::achievements(install.game, &dat)?,
        ),
    ]))
}
