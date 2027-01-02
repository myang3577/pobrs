//! The Corrupt Item dialog of `PoE` 1 and the Corrupted Item dialog of `PoE` 2 (upstream
//! `ItemsTab.lua` `CorruptDisplayItem`): the implicits or enchants of a corruption source, or the
//! Roll Ranges multipliers of the explicit modifiers.

use std::collections::HashMap;
use std::hash::BuildHasher;

use pob_build::{
    CorruptItemRequest, CorruptModOption, CorruptMode, CorruptRollRangeEdit, CorruptRollRangeLine,
    CorruptSourceOptions, ItemCorruptOptions, families_overlap,
};
use pob_core::Game;

/// The source whose modifiers also exclude each other by family.
const CORRUPTED: &str = "Corrupted";
/// The source whose first 2 slots take upsides and whose other slots take downsides.
pub const SCOURGE: &str = "Scourge";
/// Slots of [`SCOURGE`] that take upsides.
const SCOURGE_UPSIDE_SLOTS: usize = 2;
/// The lowest Roll Ranges multiplier, in hundredths.
pub const ROLL_MIN_STEP: u32 = 78;
/// The highest Roll Ranges multiplier, in hundredths.
pub const ROLL_MAX_STEP: u32 = 122;

/// The labels of the dialog of `game`: the title, the tab of the implicits, and the save button.
#[must_use]
pub const fn corrupt_labels(game: Game) -> (&'static str, &'static str, &'static str) {
    match game {
        Game::Poe1 => ("Corrupt item", "Implicits", "Corrupt"),
        Game::Poe2 => ("Corrupted item", "Enchants", "Corrupted"),
    }
}

/// The chosen source of `options`, else its default source, else its first source.
#[must_use]
pub fn active_source<'a>(
    options: &'a ItemCorruptOptions,
    chosen: &str,
) -> Option<&'a CorruptSourceOptions> {
    let find = |name: &str| options.sources.iter().find(|entry| entry.source == name);
    find(chosen)
        .or_else(|| find(&options.default_source))
        .or_else(|| options.sources.first())
}

/// The label of slot `index` of a source with `count` slots.
#[must_use]
pub fn slot_label(game: Game, index: usize, count: usize) -> String {
    let number = index + 1;
    match game {
        Game::Poe2 => format!("Enchant #{number}:"),
        Game::Poe1 if count == 1 => "Implicit:".to_owned(),
        Game::Poe1 => format!("Implicit #{number}:"),
    }
}

/// Whether slot `index` of `source` takes the downside modifiers.
#[must_use]
pub fn takes_downside(source: &CorruptSourceOptions, index: usize) -> bool {
    source.source == SCOURGE && index >= SCOURGE_UPSIDE_SLOTS
}

/// The other slots whose modifiers exclude the groups of slot `index`.
fn peer_slots(source: &CorruptSourceOptions, index: usize) -> Vec<usize> {
    let range = if source.source == SCOURGE {
        if index < SCOURGE_UPSIDE_SLOTS {
            0..SCOURGE_UPSIDE_SLOTS
        } else {
            SCOURGE_UPSIDE_SLOTS..source.slot_count.max(SCOURGE_UPSIDE_SLOTS)
        }
    } else {
        0..source.slot_count
    };
    range.filter(|&peer| peer != index).collect()
}

/// The modifiers of `pool` that slot `index` offers: its chosen one, and each one whose group no
/// other slot of its kind has chosen. Modifiers of [`CORRUPTED`] also exclude their families.
#[must_use]
pub fn slot_options<'a>(
    source: &CorruptSourceOptions,
    index: usize,
    pool: &'a [CorruptModOption],
    selections: &[String],
) -> Vec<&'a CorruptModOption> {
    let others: Vec<&CorruptModOption> = peer_slots(source, index)
        .into_iter()
        .filter_map(|peer| {
            let id = selections.get(peer)?;
            pool.iter().find(|entry| entry.id == *id)
        })
        .collect();
    let current = selections.get(index).map_or("", String::as_str);
    pool.iter()
        .filter(|entry| {
            entry.id == current
                || !others.iter().any(|other| {
                    entry.group == other.group
                        || source.source == CORRUPTED
                            && families_overlap(&entry.families, &other.families)
                })
        })
        .collect()
}

/// The request of the dialog: the chosen modifier of each slot of `source` (empty for none), or
/// the multiplier of each Roll Ranges line.
#[must_use]
pub fn corrupt_request<S: BuildHasher>(
    options: &ItemCorruptOptions,
    source: Option<&CorruptSourceOptions>,
    mode: CorruptMode,
    roll_values: &HashMap<usize, f64, S>,
    selections: &[String],
) -> CorruptItemRequest {
    match mode {
        CorruptMode::RollRanges => CorruptItemRequest {
            mode,
            source: None,
            affix_ids: Vec::new(),
            roll_ranges: options
                .roll_ranges
                .iter()
                .map(|line| CorruptRollRangeEdit {
                    explicit_index: line.explicit_index,
                    value: roll_value(line, roll_values),
                })
                .collect(),
        },
        CorruptMode::Implicits => CorruptItemRequest {
            mode,
            source: source.map(|entry| entry.source.clone()),
            affix_ids: (0..source.map_or(0, |entry| entry.slot_count))
                .map(|index| selections.get(index).cloned().unwrap_or_default())
                .collect(),
            roll_ranges: Vec::new(),
        },
    }
}

/// The multiplier of `line`: its chosen value, else its current value.
#[must_use]
pub fn roll_value<S: BuildHasher>(
    line: &CorruptRollRangeLine,
    roll_values: &HashMap<usize, f64, S>,
) -> f64 {
    roll_values
        .get(&line.explicit_index)
        .copied()
        .unwrap_or(line.current)
}

/// The multiplier `value` in hundredths, within the Roll Ranges steps.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the clamped value is a whole number between the step bounds"
)]
pub fn roll_step(value: f64) -> u32 {
    if value.is_nan() {
        return ROLL_MIN_STEP;
    }
    (value * 100.0)
        .round()
        .clamp(f64::from(ROLL_MIN_STEP), f64::from(ROLL_MAX_STEP)) as u32
}

/// The modifier text of `line` at multiplier `value`.
#[must_use]
pub fn roll_label(line: &CorruptRollRangeLine, value: f64) -> &str {
    let index = usize::try_from(roll_step(value) - ROLL_MIN_STEP).unwrap_or_default();
    line.labels
        .get(index)
        .or_else(|| line.labels.first())
        .map_or("", String::as_str)
}
