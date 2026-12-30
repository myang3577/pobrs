//! The base stats of the minions at the selected gem level.

use pob_build::{GameData, GemMinion};

use super::TextBlock;
use super::gems::number;

pub(super) fn describe(data: &GameData, id: &str, level: u32, quality: u32) -> Vec<TextBlock> {
    data.gem_minions(id, level, quality)
        .into_iter()
        .map(|minion| describe_minion(minion, level))
        .collect()
}

fn describe_minion(mut minion: GemMinion<'_>, gem_level: u32) -> TextBlock {
    let def = minion.def;
    let heading = format!("{} · Level {}", def.name, minion.level);
    let (min, max) = minion.damage;
    let damage = if def.damage == 0.0 {
        "Weapon damage depends on the equipped item".to_owned()
    } else {
        format!("Base physical damage: {}–{}", number(min), number(max))
    };
    let mut lines = vec![
        format!("Gem level {gem_level} · Life: {}", number(minion.life)),
        damage,
    ];
    if def.attack_time > 0.0 {
        lines.push(format!("Attack time: {} s", number(def.attack_time)));
    }
    lines.extend([
        format!(
            "Fire resistance: {}% · Cold: {}%",
            number(def.fire_resist),
            number(def.cold_resist)
        ),
        format!(
            "Lightning resistance: {}% · Chaos: {}%",
            number(def.lightning_resist),
            number(def.chaos_resist)
        ),
    ]);
    minion.skills.dedup();
    if !minion.skills.is_empty() {
        lines.push(format!("Skills: {}", minion.skills.join(", ")));
    }
    TextBlock {
        heading: Some(heading),
        lines,
    }
}
