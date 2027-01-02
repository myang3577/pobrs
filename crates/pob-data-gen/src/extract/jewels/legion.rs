//! Extracts Legion (timeless jewel) substitute and addition passives from `PoE` 1 and `PoE` 2 game
//! files, matching upstream `Export/Scripts/legionPassives.lua` and `export_upstream_jewels.lua`.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::notable_conquest::extract_notable_conquest;
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{
    FormatterLookups, StatRange, describe_stats, describe_stats_with_formatted,
};
use crate::extract::descriptions::mod_stats::load_item_class_names;
use crate::extract::descriptions::poe1_granted::Poe1ExtraLookups;
use crate::extract::tables::{col_interval, col_key_list, col_str, read_table};
use crate::game_data::{LegionNodeDef, LegionSource, LegionStat, NotableConquest};

struct ParsedLegionStats {
    stat_lines: Vec<String>,
    sorted_stats: Vec<String>,
    stats: Vec<LegionStat>,
}

const IMMORTAL_AMBITION_LINES: [&str; 5] = [
    "Energy Shield starts at zero",
    "Cannot Recharge or Regenerate Energy Shield",
    "Lose 5% of Energy Shield per second",
    "Life Leech effects are not removed when Unreserved Life is Filled",
    "Life Leech effects Recover Energy Shield instead while on Full Life",
];

impl ParsedLegionStats {
    fn into_node(self, id: String, name: String) -> LegionNodeDef {
        LegionNodeDef {
            id,
            name,
            stat_lines: self.stat_lines,
            sorted_stats: self.sorted_stats,
            stats: self.stats,
        }
    }
}

/// Extracts `AlternatePassiveSkills` (`nodes`) and `AlternatePassiveAdditions` (`additions`) for
/// `game` in `.datc64` row order, and the conquest input of `PoE` 2.
///
/// # Errors
///
/// Returns an error if any required `.datc64` or `.csd` file is missing or malformed.
pub(crate) fn extract_legion(
    game: Game,
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<LegionSource, String> {
    let stats_table = read_table(files, schema, game, "Stats")?;
    let skills_table = read_table(files, schema, game, "AlternatePassiveSkills")?;
    let additions_table = read_table(files, schema, game, "AlternatePassiveAdditions")?;

    let (csd_path, formatters) = match game {
        Game::Poe1 => {
            let base_items = read_table(files, schema, game, "BaseItemTypes")?;
            let lookups = Poe1ExtraLookups::load(files, schema, &base_items)?;
            (
                "Metadata/StatDescriptions/passive_skill_stat_descriptions.csd",
                lookups.formatters,
            )
        }
        Game::Poe2 => (
            "Data/StatDescriptions/passive_skill_stat_descriptions.csd",
            FormatterLookups {
                item_classes: load_item_class_names(files, schema, game)?,
                ..FormatterLookups::default()
            },
        ),
    };
    let descriptors = StatDescriptorTable::load_files(files, game, &[csd_path])?;

    let mut nodes = Vec::with_capacity(skills_table.row_count());
    for row in skills_table.rows() {
        let name = col_str(row, "Name")?;
        let id = fix_dat_errors(&col_str(row, "Id")?, Some(&name));
        let mut parsed = parse_stats(game, row, &stats_table, &descriptors, &formatters)?;
        if id == "vaal_keystone_2_v2" {
            parsed.stat_lines = IMMORTAL_AMBITION_LINES
                .into_iter()
                .map(str::to_owned)
                .collect();
        }
        nodes.push(parsed.into_node(id, name));
    }

    let mut additions = Vec::with_capacity(additions_table.row_count());
    for row in additions_table.rows() {
        let id = fix_dat_errors(&col_str(row, "Id")?, None);
        let name = addition_display_name(&id);
        let parsed = parse_stats(game, row, &stats_table, &descriptors, &formatters)?;
        additions.push(parsed.into_node(id, name));
    }

    let conquest = match game {
        Game::Poe1 => NotableConquest::default(),
        Game::Poe2 => extract_notable_conquest(
            files,
            schema,
            [&skills_table, &stats_table],
            |id, name, stats| {
                parse_stats_poe2(stats, &descriptors, &formatters).into_node(id, name)
            },
        )?,
    };
    Ok(LegionSource {
        nodes,
        additions,
        conquest,
    })
}

/// Returns the id that upstream gives a Legion passive (`name` is `Some`) or addition (`None`).
/// The game tables swap or misname some ids, and upstream renames them.
pub(crate) fn fix_dat_errors(id: &str, name: Option<&str>) -> String {
    match (id, name) {
        ("templar_notable_minimum_frenzy_charge", Some("Powerful Faith")) => {
            "templar_notable_minimum_power_charge"
        }
        ("templar_notable_minimum_power_charge", Some("Frenzied Faith")) => {
            "templar_notable_minimum_frenzy_charge"
        }
        ("karui_notable_add_physical_taken_as_fire", _) => "karui_notable_add_rage_on_melee_hit",
        ("karui_notable_add_faster_burn", _) => "karui_notable_add_faster_ignite",
        ("maraketh_notable_add_ailment_avoid", _) => "maraketh_notable_add_stun_avoid",
        ("maraketh_notable_add_flask_effect", _) => "maraketh_notable_add_alchemists_genius",
        _ => id,
    }
    .to_owned()
}

/// Ports upstream Lua:
/// ```lua
/// dn = id:gsub("_", " "):gsub("^%w* ", ""):gsub("^%w* ", "")
/// dn = dn:gsub("(%l)(%w*)", function(a, b) return string.upper(a) .. b end)
/// ```
fn addition_display_name(id: &str) -> String {
    let spaced = id.replace('_', " ");
    let trimmed = strip_leading_word(strip_leading_word(&spaced));
    let bytes = trimmed.as_bytes();
    let mut out = String::with_capacity(trimmed.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_lowercase() {
            out.push(bytes[i].to_ascii_uppercase() as char);
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                out.push(bytes[i] as char);
                i += 1;
            }
        } else {
            let ch = trimmed[i..].chars().next().unwrap_or_default();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn strip_leading_word(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
        i += 1;
    }
    if bytes.get(i) == Some(&b' ') {
        &text[i + 1..]
    } else {
        text
    }
}

fn read_row_stat_ranges(
    row: DatRow<'_>,
    stats_table: &DatTable,
) -> Result<Vec<(String, u32, StatRange)>, String> {
    let mut out = Vec::new();
    for (idx, stat_key) in col_key_list(row, "StatsKeys")?.into_iter().enumerate() {
        let Some(stat_row) = stats_table.row(stat_key) else {
            continue;
        };
        let stat_id = col_str(stat_row, "Id")?;
        let one_based = u32::try_from(idx + 1).map_err(|err| err.to_string())?;
        let (min_i, max_i) = col_interval(row, &format!("Stat{one_based}"))?;
        out.push((
            stat_id,
            one_based,
            StatRange {
                min: f64::from(min_i),
                max: f64::from(max_i),
            },
        ));
    }
    Ok(out)
}

fn parse_stats(
    game: Game,
    row: DatRow<'_>,
    stats_table: &DatTable,
    descriptors: &StatDescriptorTable,
    formatters: &FormatterLookups,
) -> Result<ParsedLegionStats, String> {
    let rows = read_row_stat_ranges(row, stats_table)?;
    match game {
        Game::Poe1 => Ok(parse_stats_poe1(rows, descriptors, formatters)),
        Game::Poe2 => Ok(parse_stats_poe2(rows, descriptors, formatters)),
    }
}

fn parse_stats_poe1(
    rows: Vec<(String, u32, StatRange)>,
    descriptors: &StatDescriptorTable,
    formatters: &FormatterLookups,
) -> ParsedLegionStats {
    let mut raw_stats: BTreeMap<String, (u32, f64, f64, Option<f64>)> = BTreeMap::new();
    let mut range_map: HashMap<String, StatRange> = HashMap::new();
    for (stat_id, one_based, range) in rows {
        let one = HashMap::from([(stat_id.clone(), range)]);
        let order = describe_stats(descriptors, &one, formatters)
            .orders
            .first()
            .copied();
        range_map.insert(stat_id.clone(), range);
        raw_stats.insert(stat_id, (one_based, range.min, range.max, order));
    }

    let (described, formatted) = describe_stats_with_formatted(descriptors, &range_map, formatters);

    let mut sorted_entries: Vec<(&String, u32, f64)> = raw_stats
        .iter()
        .map(|(key, &(index, _, _, order))| (key, index, order.unwrap_or(f64::INFINITY)))
        .collect();
    sorted_entries.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
    let sorted_stats = sorted_entries
        .into_iter()
        .map(|(key, _, _)| key.clone())
        .collect();

    let stats = raw_stats
        .into_iter()
        .map(|(key, (index, raw_min, raw_max, _))| {
            let (min, max, fmt) = formatted
                .get(&key)
                .map_or((raw_min, raw_max, "d"), |f| (f.min, f.max, f.fmt));
            LegionStat {
                key,
                index,
                min,
                max,
                fmt: fmt.to_owned(),
            }
        })
        .collect();

    ParsedLegionStats {
        stat_lines: described.lines,
        sorted_stats,
        stats,
    }
}

fn parse_stats_poe2(
    rows: Vec<(String, u32, StatRange)>,
    descriptors: &StatDescriptorTable,
    formatters: &FormatterLookups,
) -> ParsedLegionStats {
    let mut stat_entries: BTreeMap<String, (LegionStat, f64)> = BTreeMap::new();
    let mut lines_with_order: Vec<(String, f64)> = Vec::new();
    for (stat_id, one_based, range) in rows {
        let one = HashMap::from([(stat_id.clone(), range)]);
        let (described, formatted) = describe_stats_with_formatted(descriptors, &one, formatters);
        let order = described.orders.first().copied().unwrap_or(99_999.0);
        lines_with_order.extend(described.lines.into_iter().zip(described.orders));
        let (min, max, fmt) = formatted
            .get(&stat_id)
            .map_or((range.min, range.max, "d"), |f| (f.min, f.max, f.fmt));
        stat_entries.insert(
            stat_id.clone(),
            (
                LegionStat {
                    key: stat_id,
                    index: one_based,
                    min,
                    max,
                    fmt: fmt.to_owned(),
                },
                order,
            ),
        );
    }

    lines_with_order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let stat_lines = lines_with_order.into_iter().map(|(line, _)| line).collect();

    let mut sorted_entries: Vec<(&String, f64)> = stat_entries
        .iter()
        .map(|(key, (_, order))| (key, *order))
        .collect();
    sorted_entries.sort_by(|a, b| a.1.total_cmp(&b.1));
    let sorted_stats = sorted_entries
        .into_iter()
        .map(|(key, _)| key.clone())
        .collect();

    let stats = stat_entries.into_values().map(|(stat, _)| stat).collect();

    ParsedLegionStats {
        stat_lines,
        sorted_stats,
        stats,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_addition_display_names_like_upstream_lua() {
        assert_eq!(
            addition_display_name("vaal_small_fire_damage"),
            "Fire Damage"
        );
        assert_eq!(
            addition_display_name("abyss_physical_notable_12"),
            "Notable 12"
        );
        assert_eq!(
            addition_display_name("karui_notable_add_2handed_damage"),
            "Add 2Handed Damage"
        );
    }
}
