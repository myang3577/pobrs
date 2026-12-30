//! Level-by-level numbers of a gem: its changing level fields and its varying stat descriptions.

use pob_build::{
    GameData, StatSetLevelStats, skill_cost, skill_level_stat_series, skill_reservation,
};
use pob_core::Game;
use pob_data_gen::game_data::{
    GameDataBundle, GemDef, SkillDef, SkillLevelDef, StatLevelDef, StatSetDef,
};
use pob_data_gen::stat_descriptions::StatSeries;

use super::gems::number;
use super::{DetailSection, SectionBody};

/// A group of consecutive columns of a [`LevelTable`] under a stat set label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnGroup {
    /// The label of the stat set, or `None` for the general columns of the skill.
    pub label: Option<String>,
    /// The number of consecutive columns in this group.
    pub columns: usize,
}

/// The level-by-level numbers of one skill of a gem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelTable {
    /// The name of the skill when a gem grants more than one skill with levels.
    pub title: Option<String>,
    /// Column groups when the skill has labeled stat sets; empty otherwise.
    pub groups: Vec<ColumnGroup>,
    /// The name of each column, starting with `"Level"`.
    pub columns: Vec<String>,
    /// The cells of each level row, in the order of [`Self::columns`].
    pub rows: Vec<Vec<String>>,
}

/// One candidate column before assembly into rows.
struct BuiltColumn {
    name: String,
    cells: Vec<Option<String>>,
}

/// The "Levels" section of a gem, or `None` when the gem does not level up.
pub(super) fn section(
    game_data: &GameData,
    gem: Option<&GemDef>,
    skill: &SkillDef,
) -> Option<DetailSection> {
    if skill.levels.len() < 2 {
        return None;
    }
    let tables = match game_data.game {
        Game::Poe1 => poe1_tables(game_data, gem, skill),
        Game::Poe2 => poe2_tables(game_data, gem, skill),
    };
    (!tables.is_empty()).then(|| DetailSection {
        title: "Levels".to_owned(),
        body: SectionBody::GemLevels(tables),
    })
}

fn poe1_tables(game_data: &GameData, gem: Option<&GemDef>, primary: &SkillDef) -> Vec<LevelTable> {
    let secondary = gem
        .and_then(|gem| gem.secondary_granted_effect_id.as_deref())
        .and_then(|id| game_data.data.skill_by_id(id));
    let secondary_name = gem.and_then(|gem| gem.secondary_effect_name.as_deref());
    let separate_secondary = secondary
        .filter(|sec| !sec.is_support || secondary_name.is_some())
        .filter(|sec| sec.levels.len() >= 2);
    let merge_support = secondary.filter(|sec| sec.is_support && secondary_name.is_none());

    let mut tables = Vec::new();
    if let Some(table) = build_skill_table(game_data, primary, merge_support, &[]) {
        tables.push(table);
    }
    if let Some(sec) = separate_secondary
        && let Some(mut table) = build_skill_table(game_data, sec, None, &[])
    {
        if let Some(first) = tables.first_mut() {
            first.title = Some(primary.name.clone());
        }
        table.title = Some(secondary_name.unwrap_or(&sec.name).to_owned());
        tables.push(table);
    }
    tables
}

fn poe2_tables(game_data: &GameData, gem: Option<&GemDef>, primary: &SkillDef) -> Vec<LevelTable> {
    let additional: Vec<&SkillDef> = gem
        .map_or(&[][..], |gem| gem.additional_granted_effect_ids.as_slice())
        .iter()
        .filter_map(|id| game_data.data.skill_by_id(id))
        .collect();
    let support_extras: Vec<&SkillDef> = additional
        .iter()
        .copied()
        .filter(|effect| effect.is_support)
        .collect();
    let active_extras: Vec<&SkillDef> = additional
        .iter()
        .copied()
        .filter(|effect| !effect.is_support && effect.levels.len() >= 2)
        .collect();

    let mut tables = Vec::new();
    if let Some(table) = build_skill_table(game_data, primary, None, &support_extras) {
        tables.push(table);
    }
    for extra in active_extras {
        if let Some(mut table) = build_skill_table(game_data, extra, None, &[]) {
            let name = extra.display_name();
            if !name.is_empty() && name != extra.id {
                table.title = Some(name);
            }
            tables.push(table);
        }
    }
    if tables.len() > 1
        && let Some(first) = tables.first_mut()
    {
        let name = primary.display_name();
        if !name.is_empty() && name != primary.id {
            first.title = Some(name);
        }
    }
    tables
}

/// Builds one [`LevelTable`] for `skill`, omitting columns that stay constant across levels.
fn build_skill_table(
    game_data: &GameData,
    skill: &SkillDef,
    merge_support: Option<&SkillDef>,
    extra_supports: &[&SkillDef],
) -> Option<LevelTable> {
    let data = &game_data.data;
    let level_nums: Vec<u32> = skill.levels.iter().map(|row| row.level).collect();
    let multi_set = skill.stat_sets.len() > 1;
    let per_set_base = multi_set && any_set_has(skill, |row| row.base_multiplier.is_some());
    let per_set_crit = multi_set && any_set_has(skill, |row| row.crit_chance.is_some());

    let mut general = Vec::new();
    general.push(BuiltColumn {
        name: "Level".to_owned(),
        cells: level_nums
            .iter()
            .map(|level| Some(level.to_string()))
            .collect(),
    });
    general.extend(general_columns(data, skill, per_set_base, per_set_crit));

    let stat_sets = skill_level_stat_series(game_data, skill, &level_nums, merge_support);
    let extra_series: Vec<StatSeries> = extra_supports
        .iter()
        .flat_map(|support| skill_level_stat_series(game_data, support, &level_nums, None))
        .flat_map(|set| set.series)
        .collect();

    let (groups, all_columns) = assemble_columns(
        data.game,
        skill,
        general,
        stat_sets,
        extra_series,
        (per_set_base, per_set_crit),
    );
    if all_columns.len() <= 1 {
        return None;
    }
    let rows = (0..skill.levels.len())
        .map(|row_index| {
            all_columns
                .iter()
                .map(|col| col.cells[row_index].clone().unwrap_or_default())
                .collect()
        })
        .collect();
    Some(LevelTable {
        title: None,
        groups,
        columns: all_columns.into_iter().map(|col| col.name).collect(),
        rows,
    })
}

fn any_set_has(skill: &SkillDef, predicate: impl Fn(&StatLevelDef) -> bool) -> bool {
    skill
        .stat_sets
        .iter()
        .any(|set| set.levels.iter().any(&predicate))
}

fn assemble_columns(
    game: Game,
    skill: &SkillDef,
    mut general: Vec<BuiltColumn>,
    stat_sets: Vec<StatSetLevelStats>,
    extra_series: Vec<StatSeries>,
    per_set: (bool, bool),
) -> (Vec<ColumnGroup>, Vec<BuiltColumn>) {
    let set_buckets = collect_set_buckets(game, skill, stat_sets, per_set);
    let extra_cols: Vec<BuiltColumn> = extra_series.into_iter().map(series_column).collect();
    if skill.stat_sets.len() <= 1 {
        for (_, cols) in set_buckets {
            general.extend(cols);
        }
        general.extend(extra_cols);
        return (Vec::new(), general);
    }
    group_multi_set_columns(general, set_buckets, extra_cols)
}

fn collect_set_buckets(
    game: Game,
    skill: &SkillDef,
    stat_sets: Vec<StatSetLevelStats>,
    (per_set_base, per_set_crit): (bool, bool),
) -> Vec<(Option<String>, Vec<BuiltColumn>)> {
    skill
        .stat_sets
        .iter()
        .zip(stat_sets)
        .enumerate()
        .filter_map(|(index, (set_def, set_stats))| {
            let mut cols = Vec::new();
            if per_set_base && let Some(col) = set_base_damage_column(skill, set_def, index == 0) {
                cols.push(col);
            }
            if per_set_crit && let Some(col) = set_crit_column(game, skill, set_def, index == 0) {
                cols.push(col);
            }
            cols.extend(set_stats.series.into_iter().map(series_column));
            (!cols.is_empty()).then_some((set_stats.label, cols))
        })
        .collect()
}

fn group_multi_set_columns(
    general: Vec<BuiltColumn>,
    set_buckets: Vec<(Option<String>, Vec<BuiltColumn>)>,
    extra_cols: Vec<BuiltColumn>,
) -> (Vec<ColumnGroup>, Vec<BuiltColumn>) {
    let has_labels = set_buckets
        .iter()
        .any(|(label, _)| label.as_deref().is_some_and(|text| !text.is_empty()));
    let mut groups = Vec::new();
    let mut all = Vec::new();
    let mut append = |label: Option<String>, cols: Vec<BuiltColumn>| {
        if cols.is_empty() {
            return;
        }
        if has_labels {
            groups.push(ColumnGroup {
                label: label.filter(|text| !text.is_empty()),
                columns: cols.len(),
            });
        }
        all.extend(cols);
    };
    append(None, general);
    for (label, cols) in set_buckets {
        append(label, cols);
    }
    append(None, extra_cols);
    (groups, all)
}

fn series_column(series: StatSeries) -> BuiltColumn {
    BuiltColumn {
        name: series.header,
        cells: series.values,
    }
}

/// Varying general columns from `SkillLevelDef` (plus first stat set overrides for single-set
/// skills).
fn general_columns(
    data: &GameDataBundle,
    skill: &SkillDef,
    per_set_base: bool,
    per_set_crit: bool,
) -> Vec<BuiltColumn> {
    let first_set = skill.stat_sets.first();
    let set_row =
        |level: u32| first_set.and_then(|set| set.levels.iter().find(|row| row.level == level));
    let mut cols = Vec::new();
    push_column(&mut cols, "Required level", None, skill, |row| {
        (row.level_requirement > 0).then(|| row.level_requirement.to_string())
    });
    push_column(&mut cols, "Cost", None, skill, |row| skill_cost(data, row));
    push_column(&mut cols, "Reservation", None, skill, |row| {
        skill_reservation(data, row)
    });
    push_multiplier_columns(&mut cols, data.game, skill);
    if !per_set_base {
        push_column(&mut cols, "Base damage", Some("100%"), skill, |row| {
            let of_set = set_row(row.level).and_then(|set| set.base_multiplier);
            percent(of_set.or(row.base_multiplier).map(|v| v * 100.0))
        });
    }
    push_column(&mut cols, "Added damage", Some("100%"), skill, |row| {
        percent(row.damage_effectiveness.map(|v| v * 100.0))
    });
    if !per_set_crit {
        push_column(&mut cols, crit_label(data.game), None, skill, |row| {
            let of_set = set_row(row.level).and_then(|set| set.crit_chance);
            percent(of_set.or(row.crit_chance))
        });
    }
    push_column(&mut cols, "Attack speed", None, skill, |row| {
        row.attack_speed_multiplier
            .map(|more| format!("{}% of base", number(more + 100.0)))
    });
    push_column(&mut cols, "Attack time", None, skill, |row| {
        row.attack_time
            .map(|ms| format!("{} s", number(ms / 1000.0)))
    });
    push_column(&mut cols, "Additional attack time", None, skill, |row| {
        row.additional_attack_time.map(|seconds| {
            let sign = if seconds > 0.0 { "+" } else { "" };
            format!("{sign}{} s", number(seconds))
        })
    });
    push_column(&mut cols, "Cooldown", None, skill, |row| {
        row.cooldown.map(|seconds| format!("{} s", number(seconds)))
    });
    push_column(&mut cols, "Stored uses", None, skill, |row| {
        row.stored_uses.map(|uses| uses.to_string())
    });
    push_column(&mut cols, "Vaal stored uses", None, skill, vaal_stored_uses);
    push_column(&mut cols, "Soul gain prevention", None, skill, |row| {
        row.soul_prevention_duration
            .map(|seconds| format!("{} s", number(seconds)))
    });
    cols
}

fn push_multiplier_columns(cols: &mut Vec<BuiltColumn>, game: Game, skill: &SkillDef) {
    let has_res = game == Game::Poe2
        && skill
            .levels
            .iter()
            .any(|row| row.reservation.contains_key("reservationMultiplier"));
    let same = has_res
        && skill.levels.iter().all(|row| {
            match (
                row.mana_multiplier,
                row.reservation.get("reservationMultiplier").copied(),
            ) {
                (Some(a), Some(b)) => a.total_cmp(&b).is_eq(),
                (None, None) => true,
                _ => false,
            }
        });
    if same {
        push_column(
            cols,
            "Cost & reservation multiplier",
            Some("100%"),
            skill,
            |row| percent(row.mana_multiplier.map(|more| more + 100.0)),
        );
        return;
    }
    push_column(cols, "Cost multiplier", Some("100%"), skill, |row| {
        percent(row.mana_multiplier.map(|more| more + 100.0))
    });
    if has_res {
        push_column(cols, "Reservation multiplier", Some("100%"), skill, |row| {
            let mult = row.reservation.get("reservationMultiplier").copied();
            percent(mult.map(|more| more + 100.0))
        });
    }
}

fn vaal_stored_uses(row: &SkillLevelDef) -> Option<String> {
    let uses = row.vaal_stored_uses?;
    if let Some(soul_cost) = row.cost.get("Soul").copied() {
        let total = f64::from(uses) * soul_cost;
        Some(format!("{uses} ({} Souls)", number(total)))
    } else {
        Some(uses.to_string())
    }
}

fn set_base_damage_column(
    skill: &SkillDef,
    set: &StatSetDef,
    fallback_to_skill: bool,
) -> Option<BuiltColumn> {
    let cells = set_override_cells(
        skill,
        set,
        fallback_to_skill,
        |s| s.base_multiplier.map(|v| v * 100.0),
        |r| r.base_multiplier.map(|v| v * 100.0),
    );
    varying_multiplier_column("Base damage", "100%", cells)
}

fn set_crit_column(
    game: Game,
    skill: &SkillDef,
    set: &StatSetDef,
    fallback_to_skill: bool,
) -> Option<BuiltColumn> {
    let cells = set_override_cells(
        skill,
        set,
        fallback_to_skill,
        |s| s.crit_chance,
        |r| r.crit_chance,
    );
    varying_column(crit_label(game), cells)
}

fn set_override_cells(
    skill: &SkillDef,
    set: &StatSetDef,
    fallback_to_skill: bool,
    from_set: impl Fn(&StatLevelDef) -> Option<f64>,
    from_skill: impl Fn(&SkillLevelDef) -> Option<f64>,
) -> Vec<Option<String>> {
    skill
        .levels
        .iter()
        .map(|row| {
            let own = set
                .levels
                .iter()
                .find(|s| s.level == row.level)
                .and_then(&from_set);
            let value = if fallback_to_skill {
                own.or_else(|| from_skill(row))
            } else {
                own
            };
            percent(value)
        })
        .collect()
}

const fn crit_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Critical strike chance",
        Game::Poe2 => "Critical hit chance",
    }
}

fn percent(value: Option<f64>) -> Option<String> {
    value.map(|value| format!("{}%", number(value)))
}

/// Appends a column when its values vary across levels. When `default` is `Some`, omitted levels
/// (such as 100% multipliers that upstream omits as `None`) use that default value.
fn push_column(
    cols: &mut Vec<BuiltColumn>,
    name: &str,
    default: Option<&str>,
    skill: &SkillDef,
    cell: impl Fn(&SkillLevelDef) -> Option<String>,
) {
    let cells: Vec<Option<String>> = skill.levels.iter().map(cell).collect();
    let column = match default {
        Some(default) => varying_multiplier_column(name, default, cells),
        None => varying_column(name, cells),
    };
    cols.extend(column);
}

fn varying_multiplier_column(
    name: &str,
    default: &str,
    mut cells: Vec<Option<String>>,
) -> Option<BuiltColumn> {
    if !cells.iter().any(Option::is_some) {
        return None;
    }
    for cell in &mut cells {
        if cell.is_none() {
            *cell = Some(default.to_owned());
        }
    }
    varying_column(name, cells)
}

/// Returns a column only when it has at least one value and at least two distinct entries across
/// levels.
fn varying_column(name: &str, cells: Vec<Option<String>>) -> Option<BuiltColumn> {
    let has_value = cells.iter().any(Option::is_some);
    let first = cells.first();
    let varies = cells.iter().any(|cell| Some(cell) != first);
    (has_value && varies).then(|| BuiltColumn {
        name: name.to_owned(),
        cells,
    })
}
