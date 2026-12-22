//! The notes below the affinity and the Wildwood Empowerment lines of an item card
//! (`ItemsTabClass:AddItemTooltip`). The build gives the item counts and the charms.

use std::collections::BTreeMap;

use pob_core::item::card_note::{CardNote, NoteStat};
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::ModParser;

const EMPOWERMENTS: &str = "WildwoodEmpowermentsFromCharms";

fn stat(line: &str, parser: &ModParser) -> NoteStat {
    NoteStat {
        text: line.to_owned(),
        supported: parser.parse_mod(line).is_complete(),
    }
}

/// The note of a modifier line of `text`, without the counts of a build.
pub(super) fn line_note(text: &str, data: &GameDataBundle, parser: &ModParser) -> Option<CardNote> {
    let lower = text.to_lowercase();
    let affinity = lower
        .strip_prefix("grants ")
        .filter(|name| name.ends_with(" affinity"))
        .and_then(|name| data.affinities.get(name));
    if let Some(affinity) = affinity {
        return Some(CardNote::Affinity {
            tag: affinity.tag.clone(),
            bonuses: affinity
                .lines
                .iter()
                .map(|line| stat(line, parser))
                .collect(),
            item_count: 0,
        });
    }
    let parsed = parser.parse_item_line(text, data);
    (parsed.mods.first()?.name == EMPOWERMENTS).then(|| CardNote::CharmEmpowerments(Vec::new()))
}

/// The empowerments of the equipped charms of `charms` (lowercase name to name), by name.
pub(super) fn charm_empowerments(
    charms: &BTreeMap<String, String>,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<(String, Vec<NoteStat>)> {
    let mut empowerments: Vec<_> = charms
        .iter()
        .filter_map(|(key, name)| {
            let lines = data.charm_empowerments.get(key)?;
            Some((
                name.clone(),
                lines.iter().map(|line| stat(line, parser)).collect(),
            ))
        })
        .collect();
    empowerments.sort_by(|(left, _), (right, _)| left.cmp(right));
    empowerments
}

/// Puts the counts and the charms of the build into `notes`.
pub(super) fn apply<'a>(
    notes: impl Iterator<Item = &'a mut CardNote>,
    affinity_items: &BTreeMap<String, u32>,
    charms: &[(String, Vec<NoteStat>)],
) {
    for note in notes {
        match note {
            CardNote::Affinity {
                tag, item_count, ..
            } => *item_count = affinity_items.get(tag.as_str()).copied().unwrap_or(0),
            CardNote::CharmEmpowerments(shown) => charms.clone_into(shown),
            CardNote::Reminders(_) => {}
        }
    }
}
