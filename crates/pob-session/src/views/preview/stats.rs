//! The stat rows of the Preview tab. A stat shows only from a size that makes it notable for the
//! build, so that the rows stay short.

use pob_build::ConfigSectionView;
use pob_core::Game;

use super::offence::offence_stats;
use super::{
    PreviewStat, PreviewStatGroup, PreviewStatPart, Stats, format_int, format_percent, read_finite,
    read_first_finite,
};
use crate::views::BuildView;
use crate::views::config_tab::CharacterChoice;

const ES_MIN: f64 = 10.;
const WARD_MIN: f64 = 100.;
const EVADE_MIN: f64 = 20.;
const BLOCK_MIN: f64 = 30.;
const SPELL_BLOCK_MIN: f64 = 10.;
const SUPPRESSION_MIN: f64 = 30.;
const DEFENCE_RATING_MIN: f64 = 5000.;

/// How a stat formats its value.
#[derive(Clone, Copy)]
enum Format {
    Int,
    Percent,
}

/// A stat that shows from `min`, for the games that have it.
struct StatSpec {
    key: &'static str,
    /// The outputs to read, the first finite one wins.
    keys: &'static [&'static str],
    label: &'static str,
    title: Option<&'static str>,
    format: Format,
    min: f64,
    /// The game that has the stat. `None` for both games.
    game: Option<Game>,
    tone: Option<&'static str>,
}

impl StatSpec {
    const fn new(key: &'static str, keys: &'static [&'static str], format: Format) -> Self {
        Self {
            key,
            keys,
            label: key,
            title: None,
            format,
            min: f64::MIN_POSITIVE,
            game: None,
            tone: None,
        }
    }
}

const CORE: [StatSpec; 5] = [
    StatSpec {
        tone: Some("life"),
        ..StatSpec::new("Life", &["Life"], Format::Int)
    },
    StatSpec {
        label: "ES",
        title: Some("Energy Shield"),
        min: ES_MIN,
        tone: Some("es"),
        ..StatSpec::new("EnergyShield", &["EnergyShield"], Format::Int)
    },
    StatSpec {
        min: WARD_MIN,
        game: Some(Game::Poe1),
        tone: Some("ward"),
        ..StatSpec::new("Ward", &["Ward"], Format::Int)
    },
    StatSpec {
        tone: Some("mana"),
        ..StatSpec::new("Mana", &["Mana"], Format::Int)
    },
    StatSpec {
        game: Some(Game::Poe2),
        tone: Some("spirit"),
        ..StatSpec::new("Spirit", &["Spirit"], Format::Int)
    },
];

const DEFENCE: [StatSpec; 6] = [
    StatSpec {
        label: "Evade",
        min: EVADE_MIN,
        ..StatSpec::new(
            "MeleeEvadeChance",
            &["MeleeEvadeChance", "EvadeChance"],
            Format::Percent,
        )
    },
    StatSpec {
        label: "Block",
        min: BLOCK_MIN,
        ..StatSpec::new("BlockChance", &["BlockChance"], Format::Percent)
    },
    StatSpec {
        label: "Spell Block",
        min: SPELL_BLOCK_MIN,
        ..StatSpec::new("SpellBlockChance", &["SpellBlockChance"], Format::Percent)
    },
    StatSpec {
        label: "Spell Suppression",
        min: SUPPRESSION_MIN,
        game: Some(Game::Poe1),
        ..StatSpec::new(
            "SpellSuppressionChance",
            &["SpellSuppressionChance"],
            Format::Percent,
        )
    },
    StatSpec {
        min: DEFENCE_RATING_MIN,
        ..StatSpec::new("Armour", &["Armour"], Format::Int)
    },
    StatSpec {
        min: DEFENCE_RATING_MIN,
        ..StatSpec::new("Evasion", &["Evasion"], Format::Int)
    },
];

/// The resistances of the Resistances stat: output, name, and color.
const RESISTANCES: [(&str, &str, &str); 4] = [
    ("FireResist", "Fire Resistance", "fire"),
    ("ColdResist", "Cold Resistance", "cold"),
    ("LightningResist", "Lightning Resistance", "lightning"),
    ("ChaosResist", "Chaos Resistance", "chaos"),
];

fn spec_stats(specs: &[StatSpec], game: Game, stats: &Stats) -> Vec<PreviewStat> {
    specs
        .iter()
        .filter(|spec| spec.game.is_none_or(|only| only == game))
        .filter_map(|spec| {
            let value = read_first_finite(stats, spec.keys).filter(|value| *value >= spec.min)?;
            let text = match spec.format {
                Format::Int => format_int(value),
                Format::Percent => format_percent(value),
            };
            Some(
                PreviewStat::single(spec.key, spec.label, text)
                    .titled(spec.title.map(str::to_owned))
                    .toned(spec.tone),
            )
        })
        .collect()
}

/// The effective hit pool. An infinite pool shows as `inf`.
fn ehp(stats: &Stats) -> Option<PreviewStat> {
    let value = stats.get("TotalEHP").copied()?;
    let text = if value.is_finite() && value > 0. {
        format_int(value)
    } else if value == f64::INFINITY {
        "inf".to_owned()
    } else {
        return None;
    };
    Some(PreviewStat::single("TotalEHP", "eHP", text).titled(Some("Effective Hit Pool".to_owned())))
}

fn resistances(stats: &Stats) -> Option<PreviewStat> {
    let parts: Vec<PreviewStatPart> = RESISTANCES
        .iter()
        .filter_map(|(key, label, tone)| {
            read_finite(stats, key).map(|value| PreviewStatPart {
                label: Some(label),
                text: format_percent(value),
                tone: Some(tone),
            })
        })
        .collect();
    (!parts.is_empty()).then_some(PreviewStat {
        key: "Resistances",
        label: "Resistances",
        parts,
        title: None,
        tone: None,
    })
}

/// Whether the build saves a pantheon god for `choice`. "None" is no god.
fn has_god(saved: Option<&String>) -> bool {
    saved.is_some_and(|god| god.trim() != "None")
}

/// The bandit and pantheon choices of a `PoE` 1 build, with the labels of the Configuration tab.
fn choices(build: &BuildView, sections: &[ConfigSectionView]) -> Vec<PreviewStat> {
    if build.game != Game::Poe1 {
        return Vec::new();
    }
    let mut items: Vec<PreviewStat> = CharacterChoice::Bandit
        .saved_label(sections, build)
        .map(|bandit| PreviewStat::single("Bandit", "Bandit", bandit))
        .into_iter()
        .collect();
    let gods: Vec<String> = [
        (CharacterChoice::PantheonMajor, &build.pantheon_major),
        (CharacterChoice::PantheonMinor, &build.pantheon_minor),
    ]
    .into_iter()
    .filter(|(_, saved)| has_god(saved.as_ref()))
    .filter_map(|(choice, _)| choice.saved_label(sections, build))
    .collect();
    if !gods.is_empty() {
        items.push(PreviewStat::single("Pantheon", "Pantheon", gods.join(", ")));
    }
    items
}

/// The stat rows of `build`. `sections` are the config options of the game, whose lists label the
/// bandit and pantheon choices. Rows without a stat are left out.
#[must_use]
pub fn preview_stat_groups(
    build: &BuildView,
    sections: &[ConfigSectionView],
) -> Vec<PreviewStatGroup> {
    let stats = &build.stats;
    let mut core = spec_stats(&CORE, build.game, stats);
    core.extend(ehp(stats));
    let mut defence: Vec<PreviewStat> = resistances(stats).into_iter().collect();
    defence.extend(spec_stats(&DEFENCE, build.game, stats));
    [
        ("Core", core),
        ("Defence", defence),
        ("Offence", offence_stats(build)),
        ("Choices", choices(build, sections)),
    ]
    .into_iter()
    .filter(|(_, stats)| !stats.is_empty())
    .map(|(label, stats)| PreviewStatGroup { label, stats })
    .collect()
}
