//! Tables of the phrases that the parser reads.

mod conditions;
mod flags;
pub(super) mod forms;
mod names;
mod prefixes;
pub(super) mod skill_names;
mod words;

use std::sync::LazyLock;

use pob_core::mod_parser::words as shared_words;

use super::scan::{Captures, Keys, Table};
use super::scope::Scope;
use forms::Form;
pub(super) use words::KEYSTONES;

/// Makes the scope of a phrase from its captures.
pub(super) type Phrase = fn(&Captures) -> Scope;

/// Modifier forms (`formList` upstream).
pub(super) static FORMS: LazyLock<Table<Form>> =
    LazyLock::new(|| Table::new(Keys::Patterns, &[&forms::all()]));

/// Modifier names (`modNameList` upstream).
pub(super) static NAMES: LazyLock<Table<Phrase>> = LazyLock::new(|| {
    Table::new(
        Keys::Plain,
        &[
            names::AILMENTS,
            names::ATTRIBUTES_AND_POOLS,
            names::AVOIDANCE_AND_RECOVERY,
            names::DAMAGE,
            names::DAMAGE_TAKEN,
            names::DEFENCES,
            names::EFFECTS,
            names::FLASKS_AND_MISC,
            names::SKILLS,
        ],
    )
});

/// Phrases for flags (`modFlagList` upstream).
pub(super) static FLAGS: LazyLock<Table<Phrase>> =
    LazyLock::new(|| Table::new(Keys::Plain, &[flags::FLAGS]));

/// Phrases at the start of a line (`preFlagList` upstream).
pub(super) static PREFIXES: LazyLock<Table<Phrase>> =
    LazyLock::new(|| Table::new(Keys::Patterns, &[prefixes::PREFIXES]));

/// Conditions and multipliers (`modTagList` upstream).
pub(super) static CONDITIONS: LazyLock<Table<Phrase>> = LazyLock::new(|| {
    Table::new(
        Keys::Patterns,
        &[
            conditions::ENEMY,
            conditions::EQUIPMENT,
            conditions::MULTIPLIERS,
            conditions::PLAYER,
            conditions::PLAYER_EVENTS,
            conditions::STATS,
        ],
    )
});

/// Text after the modifier name that changes the name (`suffixTypes` upstream).
pub(super) static SUFFIXES: LazyLock<Table<&'static str>> =
    LazyLock::new(|| Table::new(Keys::Plain, &[shared_words::SUFFIXES, words::SUFFIXES]));

/// Names of penetration modifiers (`penTypes` upstream).
pub(super) static PENETRATION: LazyLock<Table<&'static str>> =
    LazyLock::new(|| Table::new(Keys::Plain, &[shared_words::PENETRATION]));

/// Names of the modifiers of `FLAG` forms (`flagTypes` upstream).
pub(super) static FLAG_TYPES: LazyLock<Table<&'static str>> =
    LazyLock::new(|| Table::new(Keys::Patterns, &[words::FLAG_TYPES]));

/// Resources of a regeneration or a cost (`resourceTypes` upstream).
pub(super) static RESOURCES: LazyLock<Table<&'static [&'static str]>> = LazyLock::new(|| {
    let maximum: Vec<(String, &[&str])> = words::RESOURCES
        .iter()
        .map(|(name, stats)| (format!("maximum {name}"), *stats))
        .collect();
    let maximum: Vec<(&str, &[&str])> = maximum
        .iter()
        .map(|(name, stats)| (name.as_str(), *stats))
        .collect();
    Table::new(Keys::Plain, &[words::RESOURCES, &maximum])
});
