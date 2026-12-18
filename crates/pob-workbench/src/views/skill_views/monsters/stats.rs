//! Per-gem-level monster stat formulas and row tooltip line formatting.

use pob_app::{MonsterLevelBase, MonsterLibraryCatalog, MonsterOption};
use pob_core::Game;

use super::filter::monster_category_label;

/// Default gem level displayed in the Monster Library stats panel.
pub const DEFAULT_MONSTER_GEM_LEVEL: u32 = 20;

/// Computed stats shown in the Monster Library stats panel for one inspected monster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedMonsterStats {
    /// Life at the selected gem level.
    pub life: i64,
    /// Energy Shield at the selected gem level.
    pub energy_shield: i64,
    /// Armour at the selected gem level.
    pub armour: i64,
    /// Evasion at the selected gem level.
    pub evasion: i64,
    /// Formatted block chance (`"X% / Y%"` in `PoE` 1, `"X"` in `PoE` 2).
    pub block: String,
    /// Formatted movement speed (`"X m/s"` or `"—"`).
    pub movement_speed: String,
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Monster stats are finite display integers well within i64 range."
)]
fn to_i64(value: f64) -> i64 {
    if value.is_finite() { value as i64 } else { 0 }
}

fn format_trim_f64(value: f64) -> String {
    if value.fract().abs() < 1e-9 {
        format!("{}", to_i64(value.round()))
    } else {
        let formatted = format!("{value:.4}");
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn movement_speed_text(base_speed: Option<f64>) -> String {
    base_speed.map_or_else(
        || "—".to_owned(),
        |speed| format!("{} m/s", format_trim_f64(speed / 10.0)),
    )
}

/// Computes displayed minion stats for `monster` at `gem_level`.
#[must_use]
pub fn compute_monster_stats(
    monster: &MonsterOption,
    game: Game,
    catalog: &MonsterLibraryCatalog,
    gem_level: u32,
) -> ComputedMonsterStats {
    let max_level = u32::try_from(catalog.level_tables.len().max(1)).unwrap_or(1);
    let clamped = gem_level.clamp(1, max_level);
    let base = catalog
        .level_tables
        .get(usize::try_from(clamped - 1).unwrap_or(0))
        .copied()
        .unwrap_or(MonsterLevelBase {
            life: 0.0,
            armour: 0.0,
            evasion: 0.0,
        });
    match game {
        Game::Poe1 => {
            let total_life = base.life * monster.life;
            let total_es = monster
                .energy_shield
                .map_or(0.0, |es| total_life * (es * (catalog.es_ratio / 100.0)));
            ComputedMonsterStats {
                life: to_i64(total_life.floor()),
                energy_shield: to_i64(total_es.floor()),
                armour: to_i64((monster.armour.unwrap_or(1.0) * base.armour).round()),
                evasion: to_i64((monster.evasion.unwrap_or(1.0) * base.evasion).round()),
                block: format!(
                    "{}% / {}%",
                    format_trim_f64(monster.block_chance),
                    format_trim_f64(monster.spell_block_chance)
                ),
                movement_speed: movement_speed_text(monster.base_movement_speed),
            }
        }
        Game::Poe2 => {
            let raw_life = base.life * monster.life;
            let total_es = raw_life * monster.energy_shield.unwrap_or(0.0);
            ComputedMonsterStats {
                life: to_i64((raw_life - total_es).round()),
                energy_shield: to_i64(total_es.round()),
                armour: to_i64(((1.0 + monster.armour.unwrap_or(0.0)) * base.armour).round()),
                evasion: to_i64(((1.0 + monster.evasion.unwrap_or(0.0)) * base.evasion).round()),
                block: format_trim_f64(monster.block_chance),
                movement_speed: movement_speed_text(monster.base_movement_speed),
            }
        }
    }
}

/// Style of one line in a Monster Library row hover tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonsterTooltipLine {
    /// Centered bold monster name.
    Title(String),
    /// Horizontal hairline separator.
    Separator,
    /// Standard stat or metadata line.
    Text(String),
    /// Indented continuation line under `Spawn:`.
    Indent(String),
}

fn push_poe2_lines(monster: &MonsterOption, lines: &mut Vec<MonsterTooltipLine>) {
    if let Some(res) = monster.spectre_reservation {
        lines.push(MonsterTooltipLine::Text(format!(
            "Spectre Reservation: {}",
            to_i64(res.trunc())
        )));
    }
    if let Some(res) = monster.companion_reservation {
        lines.push(MonsterTooltipLine::Text(format!(
            "Companion Reservation: {}%",
            format_trim_f64(res)
        )));
    }
    lines.push(MonsterTooltipLine::Text(format!(
        "Category: {}",
        monster_category_label(monster.category)
    )));
}

fn push_defence_lines(monster: &MonsterOption, lines: &mut Vec<MonsterTooltipLine>) {
    lines.push(MonsterTooltipLine::Text(format!(
        "Life Multiplier: x{:.2}",
        monster.life
    )));
    if let Some(es) = monster.energy_shield {
        lines.push(MonsterTooltipLine::Text(format!(
            "Energy Shield: {}% of base Life",
            to_i64((es * 100.0).trunc())
        )));
    }
    if let Some(armour) = monster.armour {
        lines.push(MonsterTooltipLine::Text(format!(
            "Armour Multiplier: x{:.2}",
            1.0 + armour
        )));
    }
    if let Some(evasion) = monster.evasion {
        lines.push(MonsterTooltipLine::Text(format!(
            "Evasion Multiplier: x{:.2}",
            1.0 + evasion
        )));
    }
    lines.push(MonsterTooltipLine::Text(format!(
        "Resistances: {} / {} / {} / {}",
        format_trim_f64(monster.fire_resist),
        format_trim_f64(monster.cold_resist),
        format_trim_f64(monster.lightning_resist),
        format_trim_f64(monster.chaos_resist)
    )));
}

fn push_offence_lines(monster: &MonsterOption, lines: &mut Vec<MonsterTooltipLine>) {
    lines.push(MonsterTooltipLine::Text(format!(
        "Base Damage: x{:.2}",
        monster.damage
    )));
    let attack_speed = if monster.attack_time > 0.0 {
        1.0 / monster.attack_time
    } else {
        0.0
    };
    lines.push(MonsterTooltipLine::Text(format!(
        "Base Attack Speed: {attack_speed:.2}"
    )));
    if let Some(speed) = monster.base_movement_speed {
        lines.push(MonsterTooltipLine::Text(format!(
            "Base Movement Speed: {:.2}",
            speed / 10.0
        )));
    }
}

/// Builds the tooltip lines for `monster` in `game`.
#[must_use]
pub fn monster_tooltip_lines(monster: &MonsterOption, game: Game) -> Vec<MonsterTooltipLine> {
    let mut lines = vec![
        MonsterTooltipLine::Title(monster.name.clone()),
        MonsterTooltipLine::Separator,
    ];
    if game == Game::Poe2 {
        push_poe2_lines(monster, &mut lines);
    }
    push_defence_lines(monster, &mut lines);
    push_offence_lines(monster, &mut lines);
    if !monster.skill_names.is_empty() {
        lines.push(MonsterTooltipLine::Separator);
        for skill in &monster.skill_names {
            lines.push(MonsterTooltipLine::Text(format!("Skill: {skill}")));
        }
    }
    lines.push(MonsterTooltipLine::Separator);
    for (idx, location) in monster.spawn_locations.iter().enumerate() {
        if idx == 0 {
            lines.push(MonsterTooltipLine::Text(format!("Spawn: {location}")));
        } else {
            lines.push(MonsterTooltipLine::Indent(location.clone()));
        }
    }
    lines
}
