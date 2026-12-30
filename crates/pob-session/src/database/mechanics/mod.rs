//! The mechanics of special items, each with its own data.

pub(super) mod affinities;
pub(super) mod bonded;
pub(super) mod buffs;
pub(super) mod charms;
pub(super) mod passives;
pub(super) mod runes;
pub(super) mod timeless;
pub(super) mod unlocks;
pub(super) mod upgrades;
pub(super) mod viscera;

use super::{EffectGroup, EntryEffect};

/// Adds `row` to the group `title` of `groups`, which gets the group when it is new.
fn add_to_group(groups: &mut Vec<EffectGroup>, title: String, row: EntryEffect) {
    match groups.iter_mut().find(|group| group.title == title) {
        Some(group) => group.rows.push(row),
        None => groups.push(EffectGroup {
            title,
            rows: vec![row],
        }),
    }
}
