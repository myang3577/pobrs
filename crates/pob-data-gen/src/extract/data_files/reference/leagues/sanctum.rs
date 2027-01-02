//! The Forbidden Sanctum (`PoE` 1) and the Trial of the Sekhemas (`PoE` 2), which have the same
//! tables: the floors, and the effects that stay until the end of a run.

use std::collections::HashSet;

use pob_core::Game;

use super::super::{add_new, is_unused, lines, named};
use super::{League, Row};
use crate::reference::{ReferenceArt, ReferenceEntry};

impl League<'_> {
    pub(super) fn sanctum(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for (number, floor) in (1..).zip(self.dat.rows("SanctumFloors")?) {
            let Some(area) = floor.link("Area", "WorldAreas")? else {
                continue;
            };
            let name = match self.game {
                Game::Poe1 => area.str("Name")?,
                // All floors are in the area "Trial of the Sekhemas".
                Game::Poe2 => format!("Floor {number}"),
            };
            entries.push(ReferenceEntry {
                text: vec![lines(&floor.str("Description")?)],
                art: Some(ReferenceArt::File(floor.str("BossIcon")?)),
                ..named(floor.str("Id")?, &name, "Floors")
            });
        }
        entries.append(&mut self.effects()?);
        Ok(entries)
    }

    fn effects(&self) -> Result<Vec<ReferenceEntry>, String> {
        // An effect that counts down has a row for each number. A row names the next one, or the
        // number is only at the end of the ID.
        let mut later = HashSet::new();
        for effect in self.dat.rows("SanctumPersistentEffects")? {
            let next = effect.link("NextEffect", "SanctumPersistentEffects")?;
            later.extend(next.map(|next| next.index()));
        }
        let mut first = HashSet::new();
        let mut effects = Vec::new();
        for effect in self.dat.rows("SanctumPersistentEffects")? {
            let category = effect.link("EffectCategory", "SanctumPersistentEffectCategories")?;
            let name = effect.str("Name")?;
            let Some(category) = category else { continue };
            let kind = category.str("Name")?;
            if is_unused(&name) || kind.is_empty() || later.contains(&effect.index()) {
                continue;
            }
            let id = effect.str("Id")?;
            let base_id = id.trim_end_matches(|character: char| character.is_ascii_digit());
            if !first.insert(base_id.to_owned()) {
                continue;
            }
            let text = effect_text(effect)?;
            if text.is_empty() {
                continue;
            }
            let entry = ReferenceEntry {
                text,
                art: Some(ReferenceArt::File(effect.str("Icon")?)),
                ..named(id, &name, &kind)
            };
            effects.push((category.index(), entry));
        }
        effects.sort_by_key(|(category, _)| *category);
        Ok(effects.into_iter().map(|(_, entry)| entry).collect())
    }
}

/// What `effect` does as a boon and as an affliction. Most have only one of the two.
fn effect_text(effect: Row<'_>) -> Result<Vec<Vec<String>>, String> {
    let values = effect.ints("StatValues")?;
    let mut text = Vec::new();
    for column in ["BoonDesc", "CurseDesc"] {
        let block = lines(&fill(&effect.str(column)?, &values));
        if block.first().is_some_and(|line| !is_unused(line)) {
            add_new(&mut text, block);
        }
    }
    Ok(text)
}

/// The text of an effect with the values of its stats.
fn fill(text: &str, values: &[f64]) -> String {
    let values = values.iter().enumerate();
    values.fold(text.to_owned(), |text, (index, value)| {
        text.replace(&format!("{{{index}}}"), &value.to_string())
    })
}
