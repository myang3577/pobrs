//! Stat lines of a choice node with a chosen option, for each game's choice text layout.

use pob_core::Game;
use pob_data_gen::tree::NodeVariant;

/// `PoE 1` choice node header that tells the user to pick an option instead of starting the stat
/// sentence.
const POE1_INSTRUCTION_HEADER: &str = "Select a type of content to have additional chance to spawn";

/// `PoE 2` choice node parent lines that start with this prefix tell the user to pick an option.
const POE2_INSTRUCTION_PREFIX: &str = "Select ";

/// Returns the stat lines of a choice node with parent stats `header` and the chosen `variant`.
pub(super) fn chosen_lines(game: Game, header: &[String], variant: &NodeVariant) -> Vec<String> {
    match game {
        Game::Poe1 => poe1_chosen_lines(header, variant),
        Game::Poe2 => poe2_chosen_lines(header, variant),
    }
}

/// `PoE 1` options complete the header sentence.
///
/// A header stat can hold several lines separated by `\n`. Each header line is followed by each
/// option line, joined with a space (`... to be` + `Strength aligned`). The instruction header
/// [`POE1_INSTRUCTION_HEADER`] is skipped, and its option lines are full stat lines.
fn poe1_chosen_lines(header: &[String], variant: &NodeVariant) -> Vec<String> {
    let header_lines: Vec<&str> = header
        .iter()
        .flat_map(|stat| stat.split('\n'))
        .filter(|line| *line != POE1_INSTRUCTION_HEADER)
        .collect();
    if header_lines.is_empty() {
        return variant.stats.clone();
    }
    header_lines
        .iter()
        .flat_map(|line| {
            variant
                .stats
                .iter()
                .map(move |option| format!("{line} {option}"))
        })
        .collect()
}

/// `PoE 2` options are either labels or full stat sentences.
///
/// A label option (`Contaminated`, `Vaal Unique Item`) only names what the parent line leaves
/// open, so it joins each parent line as `{parent}: {label}`. A sentence option restates the
/// parent with its own values and stands alone, so it sums with the same line from other nodes
/// and Masters. A parent line then stays only if it has a value that no option line restates (the
/// Rarity line of `Well-equipped Opponents`); parent lines without values only describe the
/// choice. Instruction lines (`Select ...`) never show.
fn poe2_chosen_lines(header: &[String], variant: &NodeVariant) -> Vec<String> {
    let parents = header
        .iter()
        .filter(|line| !line.starts_with(POE2_INSTRUCTION_PREFIX));
    if variant.stats.iter().all(|line| is_label(line)) {
        return parents
            .flat_map(|parent| {
                variant
                    .stats
                    .iter()
                    .map(move |label| format!("{parent}: {label}"))
            })
            .collect();
    }
    let option_values: Vec<&str> = variant.stats.iter().flat_map(|line| values(line)).collect();
    let kept_parents =
        parents.filter(|parent| values(parent).any(|value| !option_values.contains(&value)));
    variant.stats.iter().chain(kept_parents).cloned().collect()
}

/// Returns whether `line` is a label: a title-case name without numbers, not a stat sentence.
fn is_label(line: &str) -> bool {
    !line.chars().any(|c| c.is_ascii_digit())
        && line
            .split_whitespace()
            .all(|word| word.chars().next().is_some_and(char::is_uppercase))
}

/// Returns the words of `line` that hold a number (`100%`, `+4`).
fn values(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace()
        .filter(|word| word.chars().any(|c| c.is_ascii_digit()))
}
