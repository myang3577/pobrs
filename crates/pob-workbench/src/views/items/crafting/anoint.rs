//! The Anoint Item dialog of upstream `ItemsTab`: the notables of the passive tree that an item
//! can be anointed with, their search, and their ranking by the change of a stat.

use pob_app::{AnointRankEntry, PowerStat};
use pob_core::Game;
use pob_data_gen::tree::{NodeKind, TreeNode};

/// The most notables that the dialog lists.
pub const MAX_ANOINT_RESULTS: usize = 25;

/// The equipped slot of the item that the anoint ranking replaces. The ranking compares the
/// amulet of the active item set only.
pub const RANKED_ANOINT_SLOT: &str = "Amulet";

/// The stats that the anoint ranking offers, in the order of the drop-down.
pub const ANOINT_RANK_STATS: [PowerStat; 5] = [
    PowerStat::CombinedDps,
    PowerStat::FullDps,
    PowerStat::Life,
    PowerStat::Es,
    PowerStat::Ehp,
];

/// A notable that an item can be anointed with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnointOption {
    /// The node ID.
    pub id: u32,
    /// The notable name.
    pub name: String,
    /// The stat lines.
    pub stats: Vec<String>,
    /// The oils (`PoE` 1) or Distilled Emotions (`PoE` 2) of the anoint.
    pub recipe: Vec<String>,
}

/// The settings of the anoint ranking, which stay while the build is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnointRankSettings {
    /// Whether the dialog ranks the notables.
    pub enabled: bool,
    /// The stat that the ranking compares.
    pub stat: PowerStat,
}

impl Default for AnointRankSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            stat: PowerStat::CombinedDps,
        }
    }
}

/// The label of a ranking stat.
#[must_use]
pub const fn power_stat_label(stat: PowerStat) -> &'static str {
    match stat {
        PowerStat::Dps => "DPS",
        PowerStat::CombinedDps => "Combined DPS",
        PowerStat::FullDps => "Full DPS",
        PowerStat::Life => "Life",
        PowerStat::Es => "ES",
        PowerStat::Ehp => "EHP",
        PowerStat::PhysicalMaxHit => "Physical Max Hit",
        PowerStat::LightningMaxHit => "Lightning Max Hit",
        PowerStat::ColdMaxHit => "Cold Max Hit",
        PowerStat::FireMaxHit => "Fire Max Hit",
        PowerStat::ChaosMaxHit => "Chaos Max Hit",
    }
}

/// Whether an item in `equipped_slot` gets the anoint ranking: only the equipped amulet does,
/// since the changes of any other item would describe a change of the amulet.
#[must_use]
pub fn ranks_anoints(equipped_slot: Option<&str>) -> bool {
    equipped_slot == Some(RANKED_ANOINT_SLOT)
}

/// The placeholder of the search field, which names the recipe ingredient of `game`.
#[must_use]
pub const fn search_placeholder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Filter by name, stat, or oil…",
        Game::Poe2 => "Filter by name, stat, or emotion…",
    }
}

/// The label of an Anoint button: "Anoint..." for the first anoint, else "Anoint 2...".
#[must_use]
pub fn anoint_button_label(slot: usize) -> String {
    if slot == 0 {
        "Anoint...".to_owned()
    } else {
        format!("Anoint {}...", slot + 1)
    }
}

/// The number of Anoint buttons: a later anoint shows when the item has the anoints before it.
#[must_use]
pub fn anoint_button_count(slots: usize, anoints: usize) -> usize {
    slots.min(anoints + 1)
}

/// Whether `node` is a notable that an item can be anointed with.
fn is_anointable(node: &TreeNode) -> bool {
    node.kind == NodeKind::Notable && node.ascendancy_name.is_none() && !node.name.trim().is_empty()
}

/// The notables of `nodes` that an item can be anointed with, sorted by name. When the tree has
/// recipes, only the notables with a recipe count.
#[must_use]
pub fn anoint_notables<'a>(nodes: impl IntoIterator<Item = &'a TreeNode>) -> Vec<AnointOption> {
    let regular: Vec<&TreeNode> = nodes
        .into_iter()
        .filter(|node| is_anointable(node))
        .collect();
    let with_recipe: Vec<&TreeNode> = regular
        .iter()
        .copied()
        .filter(|node| !node.recipe.is_empty())
        .collect();
    let candidates = if with_recipe.is_empty() {
        regular
    } else {
        with_recipe
    };
    let mut options: Vec<AnointOption> = Vec::new();
    for node in candidates {
        let key = node.name.to_lowercase();
        if options.iter().any(|seen| seen.name.to_lowercase() == key) {
            continue;
        }
        options.push(AnointOption {
            id: node.id,
            name: node.name.clone(),
            stats: node.stats.clone(),
            recipe: node.recipe.clone(),
        });
    }
    options.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    options
}

/// Whether `option` matches the lowercase `needle` by name, stat, or recipe.
fn matches(option: &AnointOption, needle: &str) -> bool {
    option.name.to_lowercase().contains(needle)
        || option
            .stats
            .iter()
            .any(|stat| stat.to_lowercase().contains(needle))
        || option
            .recipe
            .iter()
            .any(|oil| oil.to_lowercase().contains(needle))
}

/// The first [`MAX_ANOINT_RESULTS`] notables that match `query`.
#[must_use]
pub fn filter_notables<'a>(notables: &'a [AnointOption], query: &str) -> Vec<&'a AnointOption> {
    let needle = query.trim().to_lowercase();
    notables
        .iter()
        .filter(|option| matches(option, &needle))
        .take(MAX_ANOINT_RESULTS)
        .collect()
}

/// The label of the apply button: anoint the chosen notable, remove the current anoint, or no
/// anoint.
#[must_use]
pub fn apply_label(selected: Option<&str>, current: Option<&str>) -> String {
    match (selected, current) {
        (Some(selected), _) => format!("Anoint {selected}"),
        (None, Some(current)) => format!("Remove {current}"),
        (None, None) => "No Anoint".to_owned(),
    }
}

/// The direction of a stat change, by the sign of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaDirection {
    /// A gain.
    Positive,
    /// A loss.
    Negative,
    /// No change.
    Neutral,
}

/// The text of a stat change that is not finite.
const NOT_FINITE: &str = "—";

/// `value` rounded to one decimal.
fn round_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// `magnitude` with one decimal at most, in thousands (`k`), millions (`M`), or billions (`B`)
/// from 1000.
fn compact_magnitude(magnitude: f64) -> String {
    let mut scaled = round_tenth(magnitude);
    let mut suffix = "";
    for (size, unit) in [(1e3, "k"), (1e6, "M"), (1e9, "B")] {
        if scaled < 1000.0 {
            break;
        }
        scaled = round_tenth(magnitude / size);
        suffix = unit;
    }
    if suffix.is_empty() {
        format!("{scaled}")
    } else {
        format!("{scaled:.1}{suffix}")
    }
}

/// The sign of a change of `value` shown as `shown`: none when it shows as zero.
fn sign_of(value: f64, shown: &str) -> &'static str {
    if shown.trim_end_matches(['k', 'M', 'B', '%']).parse::<f64>() == Ok(0.0) {
        ""
    } else if value < 0.0 {
        "-"
    } else {
        "+"
    }
}

/// A stat change such as `+1.2k`.
#[must_use]
pub fn format_signed_delta(delta: f64) -> String {
    if !delta.is_finite() {
        return NOT_FINITE.to_owned();
    }
    let text = compact_magnitude(delta.abs());
    format!("{}{text}", sign_of(delta, &text))
}

/// A relative stat change such as `+4.5%`.
#[must_use]
pub fn format_relative_delta(relative: f64) -> String {
    let percent = relative * 100.0;
    if !percent.is_finite() {
        return NOT_FINITE.to_owned();
    }
    let text = format!("{:.1}", percent.abs());
    format!("{}{text}%", sign_of(percent, &text))
}

/// The badge of a ranked notable: its stat change, with the relative change when it has one.
#[must_use]
pub fn delta_badge(entry: &AnointRankEntry) -> (DeltaDirection, String) {
    let signed = format_signed_delta(entry.delta);
    let direction = if signed.starts_with('+') {
        DeltaDirection::Positive
    } else if signed.starts_with('-') {
        DeltaDirection::Negative
    } else {
        DeltaDirection::Neutral
    };
    let text = match entry.relative_delta {
        Some(relative) => format!("{signed} ({})", format_relative_delta(relative)),
        None => signed,
    };
    (direction, text)
}
