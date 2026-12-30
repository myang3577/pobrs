//! The effects of shrine buffs and Rampage in the configuration of `PoE` 1.

use pob_build::GameData;
use pob_core::Game;
use pob_data_gen::game_data::ConfigOption;

use crate::database::DetailSection;

fn shrine(option: &ConfigOption, lines: &[&str]) -> Option<String> {
    let name = option.label.strip_prefix("Have ")?.strip_suffix('?')?;
    let tooltip = option.tooltip.as_deref()?;
    let (_, effects) = tooltip.split_once('\n')?;
    if !name.contains(" Shrine") || !option.name.starts_with("buff") {
        return None;
    }
    let named = lines.iter().any(|line| {
        let buff = line
            .strip_prefix("Players have ")
            .or_else(|| line.strip_prefix("You have "));
        buff.and_then(|buff| buff.split_once(" Buff"))
            .is_some_and(|(buff, _)| buff == name)
    });
    let random = lines.iter().any(|line| {
        line.contains("random Shrine ")
            || line.contains("random Blood Shrine ") && name.starts_with("Blood Shrine ")
            || line.contains("Create Lesser Shrine") && name.starts_with("Lesser ")
    });
    if !named && !random {
        return None;
    }
    let stats = effects
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!("{name}\n{stats}"))
}

pub(in crate::database) fn sections<'a>(
    game_data: &GameData,
    lines: impl Iterator<Item = &'a str>,
) -> Vec<DetailSection> {
    if game_data.game != Game::Poe1 {
        return Vec::new();
    }
    let lines: Vec<_> = lines.collect();
    let mut options = game_data
        .data
        .config_options
        .iter()
        .flat_map(|section| &section.options);
    let shrines = options
        .clone()
        .filter_map(|option| shrine(option, &lines))
        .collect();
    let title = if lines.iter().any(|line| line.contains("random Shrine ")) {
        "Shrine buffs in the game"
    } else {
        "Shrine buffs"
    };
    let mut sections: Vec<_> = DetailSection::lines(title, shrines).into_iter().collect();
    if lines
        .iter()
        .any(|line| line.split_whitespace().any(|word| word == "Rampage"))
        && let Some(option) = options.find(|option| option.name == "multiplierRampage")
        && let Some(tooltip) = &option.tooltip
    {
        let stats = tooltip.lines().map(|line| line.trim().to_owned()).collect();
        sections.extend(DetailSection::lines("Rampage", stats));
    }
    sections
}
