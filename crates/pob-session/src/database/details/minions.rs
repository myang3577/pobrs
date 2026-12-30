//! The base stats of the minions at the selected gem level.

use pob_build::{GameData, GemMinion};

use super::gems::number;

/// A minion that a gem summons, at a level and a quality of the gem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinionStats {
    /// The name of the minion.
    pub name: String,
    /// The level of the minion.
    pub level: u32,
    /// The name and the value of each stat.
    pub rows: Vec<(&'static str, String)>,
}

pub(super) fn describe(data: &GameData, id: &str, level: u32, quality: u32) -> Vec<MinionStats> {
    let minions = data.gem_minions(id, level, quality);
    minions.into_iter().map(describe_minion).collect()
}

fn describe_minion(mut minion: GemMinion<'_>) -> MinionStats {
    let def = minion.def;
    let (min, max) = minion.damage;
    let damage = if def.damage == 0.0 {
        "That of its weapon".to_owned()
    } else {
        format!("{}–{}", number(min), number(max))
    };
    let resistances = [
        ("Fire", def.fire_resist),
        ("Cold", def.cold_resist),
        ("Lightning", def.lightning_resist),
        ("Chaos", def.chaos_resist),
    ]
    .map(|(kind, value)| format!("{kind} {}%", number(value)));
    minion.skills.dedup();
    let rows = [
        minion.life.map(|life| ("Life", number(life))),
        Some(("Base physical damage", damage)),
        (def.attack_time > 0.0).then(|| ("Attack time", format!("{} s", number(def.attack_time)))),
        Some(("Resistances", resistances.join(", "))),
        (!minion.skills.is_empty()).then(|| ("Skills", minion.skills.join(", "))),
    ];
    MinionStats {
        // The mark of a name that the game does not translate.
        name: def.name.trim_start_matches("[DNT] ").to_owned(),
        level: minion.level,
        rows: rows.into_iter().flatten().collect(),
    }
}
