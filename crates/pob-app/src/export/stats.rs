//! The calculated results that a save writes in `<Build>` (`Build.lua` `buildMode:Save`).

use pob_core::Game;
use pob_core::build_xml::{
    CalculatedResults, SavedBuffs, SavedFullDpsSkill, SavedStat, lua_tostring,
};
use pob_data_gen::display::{DisplayData, DisplayLine, DisplayStat};

use crate::UnifiedCalcOutput;

/// Prefix of the outputs of the minion of the main skill.
const MINION: &str = "Minion.";

/// The results of `output` as upstream saves them. `calcs` is the calculation of the Calcs tab,
/// which has the buff lists of `PoE` 2.
pub(super) fn calculated_results(
    display: &DisplayData,
    output: &UnifiedCalcOutput,
    calcs: Option<&UnifiedCalcOutput>,
) -> CalculatedResults {
    let (mut player_stats, full_dps_skills) = sidebar_results(display, output);
    // Upstream writes these also when a sidebar stat has the same name.
    for stat in &display.extra_save_stats {
        if let Some(value) = value(output, stat) {
            player_stats.push(SavedStat {
                stat: stat.clone(),
                value,
            });
        }
    }
    let buffs = (output.game == Game::Poe2).then(|| {
        let list = |name: &str| calcs.and_then(|calcs| calcs.strings.get(name).cloned());
        SavedBuffs {
            buff_list: list("BuffList"),
            combat_list: list("CombatList"),
            curse_list: list("CurseList"),
        }
    });
    CalculatedResults {
        player_stats,
        full_dps_skills,
        minion_stats: minion_stats(display, output),
        buffs,
    }
}

/// The `<PlayerStat>` and the `<FullDPSSkill>` elements of the stats of the sidebar whose flags
/// the main skill has. A name is saved once.
fn sidebar_results(
    display: &DisplayData,
    output: &UnifiedCalcOutput,
) -> (Vec<SavedStat>, Vec<SavedFullDpsSkill>) {
    let mut player_stats = Vec::new();
    let mut full_dps = Vec::new();
    let mut added: Vec<String> = Vec::new();
    let stats = display.sidebar.iter().filter_map(line_stat);
    for stat in stats.filter(|stat| has_flags(output, stat)) {
        let name = format!(
            "{}{}",
            stat.stat,
            stat.child_stat.as_deref().unwrap_or_default()
        );
        if added.contains(&name) {
            continue;
        }
        if stat.stat == "SkillDPS" {
            full_dps = full_dps_skills(output);
        } else if let Some(value) = value(output, &output_name(stat)) {
            player_stats.push(SavedStat {
                stat: name.clone(),
                value,
            });
        } else {
            continue;
        }
        added.push(name);
    }
    (player_stats, full_dps)
}

/// The `<MinionStat>` elements, when the main skill has a minion.
fn minion_stats(display: &DisplayData, output: &UnifiedCalcOutput) -> Vec<SavedStat> {
    if !has_minion(output) {
        return Vec::new();
    }
    display
        .minion_sidebar
        .iter()
        .filter_map(line_stat)
        .filter_map(|stat| {
            let value = value(output, &format!("{MINION}{}", stat.stat))?;
            Some(SavedStat {
                stat: stat.stat.clone(),
                value,
            })
        })
        .collect()
}

/// The stat of a sidebar line. Upstream saves the stats that only comparisons show too.
fn line_stat(line: &DisplayLine) -> Option<&DisplayStat> {
    match line {
        DisplayLine::Stat(stat) | DisplayLine::Comparison(stat) => Some(stat),
        DisplayLine::Gap | DisplayLine::Note(_) => None,
    }
}

/// Whether the main skill has the flags of the stat. `PoE` 2 does not check `notFlag` here.
fn has_flags(output: &UnifiedCalcOutput, stat: &DisplayStat) -> bool {
    let set = |name: &String| output.skill.has_flag(name);
    let not_flag = output.game == Game::Poe1 && stat.not_flag.as_ref().is_some_and(set);
    stat.flag.as_ref().is_none_or(set) && !not_flag
}

/// The output name of a stat, such as `MainHand.Accuracy`.
fn output_name(stat: &DisplayStat) -> String {
    match &stat.child_stat {
        Some(child) => format!("{}.{child}", stat.stat),
        None => stat.stat.clone(),
    }
}

/// An output as Lua `tostring` writes it. `None` for an output that is `nil` or `false`, which
/// upstream does not save.
fn value(output: &UnifiedCalcOutput, name: &str) -> Option<String> {
    if let Some(&number) = output.stats.get(name) {
        return Some(lua_tostring(number));
    }
    if let Some(text) = output.strings.get(name) {
        return Some(text.clone());
    }
    (output.flags.get(name) == Some(&true)).then(|| "true".to_owned())
}

fn has_minion(output: &UnifiedCalcOutput) -> bool {
    output
        .stats
        .range(MINION.to_owned()..)
        .next()
        .is_some_and(|(name, _)| name.starts_with(MINION))
}

/// The parts of Full DPS in the order of the sidebar, which sorts them by DPS, strongest first.
fn full_dps_skills(output: &UnifiedCalcOutput) -> Vec<SavedFullDpsSkill> {
    let mut parts: Vec<_> = output.full_dps_parts.iter().collect();
    parts.sort_by(|a, b| b.dps.total_cmp(&a.dps));
    parts
        .into_iter()
        .map(|part| {
            // `PoE` 1 shows a count of 2 or more, and `PoE` 2 a count that is not 1.
            let counted = match output.game {
                Game::Poe1 => part.count >= 2.0,
                Game::Poe2 => (part.count - 1.0).abs() > f64::EPSILON,
            };
            let stat = if counted {
                format!("{}x {}", lua_tostring(part.count), part.name)
            } else {
                part.name.clone()
            };
            SavedFullDpsSkill {
                stat,
                value: lua_tostring(part.dps),
                skill_part: part.skill_part.clone().unwrap_or_default(),
                source: part
                    .source
                    .clone()
                    .or_else(|| part.trigger.clone())
                    .unwrap_or_default(),
            }
        })
        .collect()
}
