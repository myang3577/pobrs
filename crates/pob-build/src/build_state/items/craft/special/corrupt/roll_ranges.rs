//! Corrupted roll range computation (`0.78..=1.22`) and `{corruptedRange:...}` rewriting.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_core::mod_scalability::Roll;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ParsedItem;
use pob_poe2::item::{CATALYSTS, Item as Poe2Item, LineFlag, ModLine, apply_corrupted_range};

use super::{CorruptRollRangeEdit, CorruptRollRangeLine};
use crate::BuildError;
use crate::build_state::items::controls::poe1_parse_options;
use crate::build_state::items::craft::invalid;
use crate::build_state::items::craft::text::CraftText;

const ROLL_MIN_INT: u32 = 78;
const ROLL_MAX_INT: u32 = 122;

pub(super) fn poe1_roll_ranges(
    raw: &RawItem,
    data: &GameDataBundle,
    parser: &pob_poe1::mod_parser::ModParser,
) -> Vec<CorruptRollRangeLine> {
    let parsed = ParsedItem::from_raw_item(raw, &poe1_parse_options(Some(data)), parser);
    parsed
        .explicit_mods
        .iter()
        .enumerate()
        .filter_map(|(explicit_index, line)| {
            line.source?;
            if parsed.mod_line_variant_count(&line.tags) == 0 {
                return None;
            }
            let at_one = parsed.mod_line_value_with_corrupted_range(line, 1.0);
            let at_two = parsed.mod_line_value_with_corrupted_range(line, 2.0);
            if at_one == at_two {
                return None;
            }
            let labels = (ROLL_MIN_INT..=ROLL_MAX_INT)
                .map(|step| {
                    parsed.mod_line_value_with_corrupted_range(line, f64::from(step) / 100.0)
                })
                .collect();
            Some(CorruptRollRangeLine {
                explicit_index,
                current: line.tags.corrupted_range.unwrap_or(1.0).clamp(0.78, 1.22),
                labels,
            })
        })
        .collect()
}

fn poe2_catalyst_scalar(item: &Poe2Item, line: &ModLine) -> f64 {
    if line.has(LineFlag::Unscalable) {
        return 1.0;
    }
    let catalyst_tags = item.catalyst.map_or(&[][..], |id| CATALYSTS[id].tags);
    let matches = catalyst_tags
        .iter()
        .any(|tag| line.tags.iter().any(|t| t == tag));
    if matches {
        1.0 + item.catalyst_quality.unwrap_or(20.0) / 100.0
    } else {
        1.0
    }
}

fn poe2_line_with_corrupted_range(
    item: &Poe2Item,
    line: &ModLine,
    data: &GameDataBundle,
    factor: f64,
) -> String {
    let roll = line.effective_range();
    let scalar = poe2_catalyst_scalar(item, line);
    data.mod_scalability
        .apply_range(&line.line, Roll::One(roll), scalar, factor)
        .unwrap_or_else(|| apply_corrupted_range(&line.line, roll, scalar, factor))
}

pub(super) fn poe2_roll_ranges(
    raw: &RawItem,
    data: &GameDataBundle,
    parser: &pob_poe2::mod_parser::ModParser,
) -> Vec<CorruptRollRangeLine> {
    let mut parsed = Poe2Item::from_raw_item(raw, Some(data), parser);
    parsed.apply_mod_ranges(&raw.mod_ranges, parser);
    parsed
        .explicit_lines
        .iter()
        .enumerate()
        .filter_map(|(explicit_index, line)| {
            if !parsed.is_line_active(line) {
                return None;
            }
            let at_one = poe2_line_with_corrupted_range(&parsed, line, data, 1.0);
            let at_two = poe2_line_with_corrupted_range(&parsed, line, data, 2.0);
            if at_one == at_two {
                return None;
            }
            let labels = (ROLL_MIN_INT..=ROLL_MAX_INT)
                .map(|step| {
                    poe2_line_with_corrupted_range(&parsed, line, data, f64::from(step) / 100.0)
                })
                .collect();
            Some(CorruptRollRangeLine {
                explicit_index,
                current: line.corrupted_range.unwrap_or(1.0).clamp(0.78, 1.22),
                labels,
            })
        })
        .collect()
}

fn format_corrupted_range(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Replaces or strips `{corruptedRange:...}` on one modifier line.
pub(super) fn rewrite_corrupted_range_tag(line: &str, value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let stripped = if let Some(start) = line.find("{corruptedRange:")
        && let Some(rel_end) = line[start..].find('}')
    {
        format!("{}{}", &line[..start], &line[start + rel_end + 1..])
    } else {
        line.to_owned()
    };
    if (rounded - 1.0).abs() < 1e-6 {
        return stripped;
    }
    let tag = format!("{{corruptedRange:{}}}", format_corrupted_range(rounded));
    let indent_len = stripped.len() - stripped.trim_start().len();
    let mut insert_at = indent_len;
    while stripped[insert_at..].starts_with('{') {
        let Some(rel_close) = stripped[insert_at..].find('}') else {
            break;
        };
        insert_at += rel_close + 1;
    }
    format!("{}{tag}{}", &stripped[..insert_at], &stripped[insert_at..])
}

pub(super) fn apply_roll_range_edits(
    game: Game,
    game_data: &crate::GameData,
    raw: &RawItem,
    editor: &mut CraftText,
    edits: &[CorruptRollRangeEdit],
) -> Result<(), BuildError> {
    let data = &game_data.data;
    let raw_lines: Vec<&str> = raw.text.lines().collect();
    let explicit_raw_indices: Vec<Option<usize>> = match game {
        Game::Poe1 => {
            let parsed = ParsedItem::from_raw_item(
                raw,
                &poe1_parse_options(Some(data)),
                game_data.poe1_parser()?,
            );
            parsed
                .explicit_mods
                .iter()
                .map(|line| line.source)
                .collect()
        }
        Game::Poe2 => {
            let (_, sources) = Poe2Item::craft_sources(raw, Some(data), game_data.poe2_parser()?);
            sources
                .into_iter()
                .filter(|source| !source.implicit)
                .map(|source| Some(source.lines.start))
                .collect()
        }
    };
    for edit in edits {
        if !edit.value.is_finite() || !(0.78..=1.22).contains(&edit.value) {
            return Err(invalid(format!(
                "corrupted roll range {} must be between 0.78 and 1.22",
                edit.value
            )));
        }
        let Some(Some(orig_idx)) = explicit_raw_indices.get(edit.explicit_index) else {
            return Err(invalid(format!(
                "explicit modifier index {} is out of range",
                edit.explicit_index
            )));
        };
        let Some(&orig_text) = raw_lines.get(*orig_idx) else {
            continue;
        };
        let rewritten = rewrite_corrupted_range_tag(orig_text, edit.value);
        editor.replace_original_line(*orig_idx, rewritten);
    }
    Ok(())
}
