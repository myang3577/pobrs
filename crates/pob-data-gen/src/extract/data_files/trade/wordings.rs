//! The other wordings of the trade stats. The trade site has one text for each stat, such as
//! `Bow Attacks fire # additional Arrows`, but the game has a text for each kind of value, such as
//! `Bow Attacks fire an additional Arrow`. The stat descriptions of the game have all of them, and
//! the ID of a trade stat is a hash of the stats of a description.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_core::item::stat_hash::hash_stats;
use serde::{Deserialize, Serialize};

use super::site_stats::TradeStatGroup;
use crate::assets::game_files::OpenInstall;
use crate::extract::descriptions::csd::{
    Descriptor, Limit, StatDescriptorTable, Variant, csd_folder,
};
use crate::extract::mods::pools::poe2_radius_jewel_extra;

/// The files with the descriptions of the mods of items: equipment, maps, the items of leagues, and
/// relics. A file also has the descriptions of the files that it includes.
const fn description_files(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &[
            "map_stat_descriptions",
            "tincture_stat_descriptions",
            "graft_stat_descriptions",
            "heist_equipment_stat_descriptions",
            "sanctum_relic_stat_descriptions",
            "expedition_relic_stat_descriptions",
            "atlas_relic_stat_descriptions",
            "leaguestone_stat_descriptions",
            "deepwater_explicit_stat_descriptions",
            "deepwater_implicit_stat_descriptions",
        ],
        Game::Poe2 => &[
            "map_stat_descriptions",
            "endgame_map_stat_descriptions",
            "tablet_stat_descriptions",
            "sanctum_relic_stat_descriptions",
            "expedition_relic_stat_descriptions",
        ],
    }
}

/// Another text that the game has for a trade stat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TradeStatWording {
    /// The ID of the trade stat without its type, such as `stat_3885405204`.
    pub(crate) stat: String,
    /// The text, with `#` for each value.
    pub(crate) text: String,
    /// The value of the trade stat when the text does not have it, such as 1 for `an additional
    /// Arrow`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) value: Option<i32>,
    /// The text shows the opposite value, such as `reduced` for `increased`.
    #[serde(default, skip_serializing_if = "super::is_false")]
    pub(crate) negated: bool,
}

/// The wordings of the stats of `groups` that the trade site does not have.
pub(super) fn extract_wordings(
    open: &OpenInstall,
    groups: &[TradeStatGroup],
) -> Result<Vec<TradeStatWording>, String> {
    let folder = csd_folder(open.game);
    let tables = description_files(open.game)
        .iter()
        .map(|file| {
            let path = format!("{folder}{file}.csd");
            StatDescriptorTable::load_files(&open.files, open.game, &[&path])
        })
        .collect::<Result<Vec<_>, _>>()?;
    let descriptors = tables.iter().flat_map(|table| &table.descriptors);
    Ok(find_wordings(open.game, descriptors, groups))
}

pub(super) fn find_wordings<'a>(
    game: Game,
    descriptors: impl IntoIterator<Item = &'a Descriptor>,
    groups: &[TradeStatGroup],
) -> Vec<TradeStatWording> {
    let mut known: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (stat, text) in groups.iter().flat_map(|group| &group.stats) {
        known.entry(stat).or_default().insert(comparable(text));
    }
    // A time-lost jewel gives the mod to other passive skills: the text has more words, and the ID
    // has one more stat.
    let radius: &[Option<i32>] = match game {
        Game::Poe1 => &[],
        Game::Poe2 => &[Some(1), Some(2)],
    };
    let extras: Vec<(Option<&str>, &str)> = std::iter::once((None, ""))
        .chain(
            radius
                .iter()
                .filter_map(|node_type| poe2_radius_jewel_extra(*node_type))
                .map(|(stat, prefix)| (Some(stat), prefix)),
        )
        .collect();
    let mut wordings = Vec::new();
    for descriptor in descriptors {
        for (extra, prefix) in &extras {
            let stats = descriptor.stats.iter().map(String::as_str);
            let stats: Vec<&str> = stats.chain(*extra).collect();
            let stat = format!("stat_{}", hash_stats(&stats));
            if let Some(known) = known.get_mut(stat.as_str()) {
                let new = wordings_of(descriptor, prefix).into_iter();
                wordings.extend(
                    new.filter(|wording| known.insert(comparable(&wording.text)))
                        .map(|wording| TradeStatWording {
                            stat: stat.clone(),
                            ..wording
                        }),
                );
            }
        }
    }
    wordings.sort_by(|a, b| (&a.stat, &a.text).cmp(&(&b.stat, &b.text)));
    wordings
}

/// The texts of `descriptor` after `prefix`, without the ID of the trade stat.
fn wordings_of(descriptor: &Descriptor, prefix: &str) -> Vec<TradeStatWording> {
    let has_op = |variant: &&Variant, key: &str| variant.ops.iter().any(|op| op.key == key);
    // The text that the trade site has.
    let site_text = descriptor
        .variants
        .iter()
        .find(|variant| has_op(variant, "canonical_line"))
        .or_else(|| descriptor.variants.first());
    let Some(site_text) = site_text else {
        return Vec::new();
    };
    // The index of the stat that has the value of the trade stat.
    let ops = descriptor.variants.iter().flat_map(|variant| &variant.ops);
    let main = ops
        .filter(|op| op.key == "canonical_stat")
        .find_map(|op| op.stat_index)
        .map(|index| index.saturating_sub(1))
        .or_else(|| template(&site_text.text).1.first().copied())
        .unwrap_or(0);
    // The limits have the value in the unit of the game, such as milliseconds.
    let has_unit = site_text.ops.iter().any(|op| {
        op.stat_index == Some(main + 1)
            && !matches!(
                op.key.as_str(),
                "canonical_stat" | "negate" | "negate_and_double"
            )
    });
    // The game shows no line for an empty text, and `{{` is an error in the text of the game.
    let is_shown = |variant: &&Variant| {
        !variant.gem_quality && !variant.text.is_empty() && !variant.text.contains("{{")
    };
    let variants = descriptor.variants.iter().filter(is_shown);
    variants
        .map(|variant| {
            let (text, shown) = template(&variant.text);
            let value = exact_value(variant, main).filter(|_| !has_unit && !shown.contains(&main));
            let opposite = is_negated(site_text, main);
            TradeStatWording {
                stat: String::new(),
                text: format!("{prefix}{text}"),
                value: value.map(|value| if opposite { -value } else { value }),
                negated: value.is_none() && is_negated(variant, main) != opposite,
            }
        })
        .collect()
}

/// The value that the limits of `variant` give to its stat `main`: the only one, or the lowest
/// one. `None` for 0: such a text is about another stat.
fn exact_value(variant: &Variant, main: usize) -> Option<i32> {
    match variant.limits.get(main)? {
        Limit::Range(low, _) => low.filter(|low| *low != 0),
        Limit::Not(_) => None,
    }
}

/// Whether `variant` shows the opposite value of its stat `main`.
fn is_negated(variant: &Variant, main: usize) -> bool {
    variant.ops.iter().any(|op| {
        matches!(op.key.as_str(), "negate" | "negate_and_double") && op.stat_index == Some(main + 1)
    })
}

/// The text of a description with `#` for each `{...}`, and the index of the stat of each one.
fn template(text: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(text.len());
    let mut shown = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((stat, after)) = after.split_once('}') else {
            break;
        };
        out.push_str(before);
        out.push('#');
        let index = stat.split(':').next().unwrap_or_default();
        // `{}` is the stat after the one before it.
        shown.push(index.parse().unwrap_or(shown.len()));
        rest = after;
    }
    out.push_str(rest);
    (out.replace("\\n", " ").replace('\n', " "), shown)
}

/// `text` as the app compares it: without the case, the signs, and a note such as ` (Local)`.
fn comparable(text: &str) -> String {
    let text = text
        .strip_suffix(')')
        .and_then(|text| text.rsplit_once(" ("))
        .filter(|(_, note)| note.starts_with(char::is_uppercase) && !note.contains('#'))
        .map_or(text, |(text, _)| text);
    text.to_lowercase().replace("+#", "#").replace("-#", "#")
}
