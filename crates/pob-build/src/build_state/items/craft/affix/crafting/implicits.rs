//! The implicit modifiers of an item text that a crafting method can add.

use std::ops::Range;

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use pob_poe2::item::parse_mod_line;

use super::super::matching::{ParsedPattern, line_matches, parse_mod_pattern};
use super::super::pool::{EffectiveItemTags, affix_spawn_weight};
use crate::build_state::items::craft::ItemCraftPatch;
use crate::build_state::items::craft::special::{ELDRITCH_INFLUENCES, is_corruption_target};
use crate::build_state::items::craft::text::CraftText;
use crate::{BuildError, GameData};

/// An implicit modifier in the text of an item.
pub(super) struct TextImplicit<'a> {
    pub(super) affix: &'a ItemAffixDef,
    /// The original lines of its text.
    lines: Vec<Range<usize>>,
}

/// An implicit line that no modifier matched yet.
struct Line {
    source: Range<usize>,
    text: String,
    pattern: ParsedPattern,
}

/// The kinds that methods add, with their table and the influence that an item with one has.
const KINDS: [(AffixType, AffixSource, Option<&str>); 3] = [
    (
        AffixType::Exarch,
        AffixSource::Eldritch,
        Some(ELDRITCH_INFLUENCES[0]),
    ),
    (
        AffixType::Eater,
        AffixSource::Eldritch,
        Some(ELDRITCH_INFLUENCES[1]),
    ),
    (AffixType::Corrupted, AffixSource::Corrupted, None),
];

/// Whether an implicit line `text` can be of `kind`. An eldritch line without a flag can be of both
/// eldritch kinds.
fn can_be(game: Game, kind: AffixType, text: &str) -> bool {
    match kind {
        AffixType::Exarch => !text.contains("{eater}"),
        AffixType::Eater => !text.contains("{exarch}"),
        _ => {
            !text.contains("{exarch}")
                && !text.contains("{eater}")
                && is_corruption_target(game, text, &parse_mod_line(text))
        }
    }
}

/// The positions of the `lines` that `affix` consists of, or `None` when a line is missing.
fn positions(game: Game, affix: &ItemAffixDef, lines: &[Line]) -> Option<Vec<usize>> {
    let mut found = Vec::new();
    for text in &affix.lines {
        let wanted = parse_mod_pattern(text);
        let at = lines.iter().enumerate().position(|(at, line)| {
            !found.contains(&at)
                && can_be(game, affix.affix_type, &line.text)
                && line_matches(&line.pattern, &wanted, true)
        })?;
        found.push(at);
    }
    (!found.is_empty()).then_some(found)
}

impl CraftText {
    /// The eldritch and corrupted implicit modifiers of the item.
    pub(super) fn known_implicits<'a>(
        &self,
        game_data: &'a GameData,
        base: &BaseItemDef,
        tags: &EffectiveItemTags,
    ) -> Vec<TextImplicit<'a>> {
        let mut lines: Vec<Line> = self
            .implicit_entries()
            .into_iter()
            .map(|(_, source, text)| Line {
                source,
                pattern: parse_mod_pattern(&parse_mod_line(&text).line),
                text,
            })
            .collect();
        let mut known = Vec::new();
        for (kind, source, influence) in KINDS {
            let present = match influence {
                Some(name) => self.properties.influences.iter().any(|own| own == name),
                None => self.properties.corrupted,
            };
            if !present {
                continue;
            }
            if kind == AffixType::Corrupted {
                // A corruption can keep the implicit modifiers of the base.
                let own: Vec<ParsedPattern> = base
                    .implicit
                    .iter()
                    .flat_map(|text| text.lines())
                    .map(|text| parse_mod_pattern(&parse_mod_line(text).line))
                    .collect();
                lines.retain(|line| !own.iter().any(|own| line_matches(&line.pattern, own, true)));
            }
            let candidates = game_data.data.item_affixes.iter().filter(|affix| {
                affix.affix_type == kind
                    && affix.source == source
                    && affix_spawn_weight(affix, Some(base), tags).is_some()
            });
            for affix in candidates {
                let Some(mut at) = positions(game_data.game, affix, &lines) else {
                    continue;
                };
                at.sort_unstable();
                let taken = at.into_iter().rev().map(|at| lines.remove(at).source);
                known.push(TextImplicit {
                    affix,
                    lines: taken.collect(),
                });
                // An item has one modifier of each eldritch kind.
                if influence.is_some() {
                    break;
                }
            }
        }
        known
    }

    /// Removes the implicit modifiers of `known` that are not in `kept`, with the influence that a
    /// removed eldritch modifier gave the item.
    pub(super) fn keep_implicits(
        &mut self,
        game_data: &GameData,
        known: &[TextImplicit<'_>],
        kept: &[&ItemAffixDef],
    ) -> Result<(), BuildError> {
        let lost = known
            .iter()
            .filter(|own| !kept.iter().any(|kept| std::ptr::eq(own.affix, *kept)));
        let mut influences = self.properties.influences.clone();
        for implicit in lost {
            for lines in &implicit.lines {
                self.remove_source(lines);
            }
            let kind = implicit.affix.affix_type;
            if !kept.iter().any(|kept| kept.affix_type == kind) {
                let own = KINDS.iter().find(|(other, ..)| *other == kind);
                let name = own.and_then(|&(.., influence)| influence);
                influences.retain(|influence| Some(influence.as_str()) != name);
            }
        }
        if influences == self.properties.influences {
            return Ok(());
        }
        let patch = ItemCraftPatch {
            influences: Some(influences),
            ..ItemCraftPatch::default()
        };
        self.edit_properties(game_data.game, &patch, Some(&game_data.data))
    }
}
