//! Validation and implicit/enchant replacement for Corrupt Item / Corrupted Item edits.

use std::collections::HashSet;

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use pob_poe2::item::{LineFlag, parse_mod_line};

use super::{SOURCE_CORRUPTED, SOURCE_GLIMPSE, SOURCE_SCOURGE};
use crate::BuildError;
use crate::build_state::items::craft::affix::matching::{affix_group_key, families_overlap};
use crate::build_state::items::craft::affix::pool::{EffectiveItemTags, affix_spawn_weight};
use crate::build_state::items::craft::invalid;
use crate::build_state::items::craft::special::{
    SCOURGE, format_mod_with_tags, is_anoint, is_corruption_target, is_enchant,
};
use crate::build_state::items::craft::text::CraftText;

fn expected_source_and_type(
    game: Game,
    source_name: &str,
    slot_idx: usize,
) -> Result<(AffixSource, AffixType, bool), BuildError> {
    match (game, source_name) {
        (Game::Poe1, SOURCE_SCOURGE) if slot_idx >= 2 => {
            Ok((AffixSource::Scourge, AffixType::ScourgeDownside, true))
        }
        (Game::Poe1, SOURCE_SCOURGE) => Ok((AffixSource::Scourge, AffixType::ScourgeUpside, false)),
        (_, SOURCE_GLIMPSE) => Ok((AffixSource::GlimpseOfChaos, AffixType::Corrupted, false)),
        (_, SOURCE_CORRUPTED) => Ok((AffixSource::Corrupted, AffixType::Corrupted, false)),
        _ => Err(invalid(format!(
            "unknown corruption source '{source_name}'"
        ))),
    }
}

pub(super) fn resolve_selected_corrupt_mods<'a>(
    game: Game,
    data: &'a GameDataBundle,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
    source_name: &str,
    slot_count: usize,
    affix_ids: &[String],
) -> Result<Vec<&'a ItemAffixDef>, BuildError> {
    if affix_ids.len() > slot_count {
        return Err(invalid(format!(
            "at most {slot_count} modifiers can be selected for {source_name}"
        )));
    }
    let mut selected: Vec<&ItemAffixDef> = Vec::new();
    let mut seen_groups: HashSet<&str> = HashSet::new();
    let mut seen_downside_groups: HashSet<&str> = HashSet::new();
    for (slot_idx, raw_id) in affix_ids.iter().enumerate() {
        let id = raw_id.trim();
        if id.is_empty() {
            continue;
        }
        let affix = data
            .affix_by_id(id)
            .ok_or_else(|| invalid(format!("unknown corruption modifier '{id}'")))?;
        let (expected_source, expected_type, is_downside) =
            expected_source_and_type(game, source_name, slot_idx)?;
        if affix.source != expected_source
            || affix.affix_type != expected_type
            || affix_spawn_weight(affix, Some(base), tags).is_none()
        {
            return Err(invalid(format!(
                "modifier '{id}' cannot be applied from source '{source_name}'"
            )));
        }
        let group = affix_group_key(affix);
        let group_set = if is_downside {
            &mut seen_downside_groups
        } else {
            &mut seen_groups
        };
        if !group_set.insert(group) {
            return Err(invalid(format!(
                "duplicate corruption modifier group '{group}'"
            )));
        }
        if source_name == SOURCE_CORRUPTED
            && selected
                .iter()
                .any(|other| families_overlap(&affix.families, &other.families))
        {
            return Err(invalid(format!(
                "another corruption modifier is of the same family as '{id}'"
            )));
        }
        selected.push(affix);
    }
    Ok(selected)
}

pub(super) fn apply_poe1_corrupt_implicits(
    editor: &mut CraftText,
    source_name: &str,
    selected: &[&ItemAffixDef],
    implicits_locked: bool,
) -> Result<(), BuildError> {
    if source_name == SOURCE_SCOURGE {
        if !selected.is_empty() {
            editor.remove_implicit_lines(|text, _| text.contains(SCOURGE));
            let after_enchants = editor
                .implicit_entries()
                .into_iter()
                .filter(|(_, _, text)| is_enchant(&parse_mod_line(text)))
                .map(|(idx, _, _)| idx + 1)
                .max()
                .unwrap_or_else(|| editor.first_implicit_position());
            let new_lines: Vec<String> = selected
                .iter()
                .flat_map(|affix| {
                    affix
                        .lines
                        .iter()
                        .map(|line| format_mod_with_tags(&affix.mod_tags, SCOURGE, line))
                })
                .collect();
            editor.insert_implicit_lines_at(after_enchants, new_lines);
        }
    } else if !selected.is_empty() {
        if implicits_locked {
            return Err(invalid("this item's implicits cannot be changed"));
        }
        editor.remove_implicit_lines(|text, line| is_corruption_target(Game::Poe1, text, line));
        for affix in selected {
            for line in &affix.lines {
                editor.insert_mod(format_mod_with_tags(&affix.mod_tags, "", line), true);
            }
        }
    }
    editor.refresh_implicit_header();
    Ok(())
}

pub(super) fn apply_poe2_corrupt_enchants(editor: &mut CraftText, selected: &[&ItemAffixDef]) {
    editor.remove_implicit_lines(|text, line| is_corruption_target(Game::Poe2, text, line));
    if !selected.is_empty() {
        let mut ordered_lines: Vec<(f64, usize, String)> = Vec::new();
        for affix in selected {
            for (line_idx, line) in affix.lines.iter().enumerate() {
                let order = affix.stat_order.get(line_idx).copied().unwrap_or(f64::MAX);
                ordered_lines.push((
                    order,
                    ordered_lines.len(),
                    format_mod_with_tags(&affix.mod_tags, "{enchant}", line),
                ));
            }
        }
        ordered_lines.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let insert_pos = editor
            .implicit_entries()
            .into_iter()
            .filter(|(_, _, text)| parse_mod_line(text).has(LineFlag::Rune))
            .map(|(idx, _, _)| idx + 1)
            .max()
            .or_else(|| {
                editor
                    .implicit_entries()
                    .into_iter()
                    .find(|(_, _, text)| is_anoint(&parse_mod_line(text)))
                    .map(|(idx, _, _)| idx)
            })
            .unwrap_or_else(|| editor.first_implicit_position());
        editor.insert_implicit_lines_at(
            insert_pos,
            ordered_lines.into_iter().map(|(_, _, line)| line),
        );
    }
    editor.refresh_implicit_header();
}
