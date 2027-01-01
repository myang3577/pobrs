//! Monster library search, category filtering, and game-aware sorting.

use std::cmp::Ordering;

use pob_build::{MonsterLibrary, MonsterOption};
use pob_core::Game;
use pob_data_gen::game_data::MonsterCategory;
use pob_format::search::SearchQuery;

/// Monster categories shown as filter checkboxes for the Specter library.
pub const MONSTER_CATEGORIES: &[MonsterCategory] = &[
    MonsterCategory::Beast,
    MonsterCategory::Humanoid,
    MonsterCategory::Eldritch,
    MonsterCategory::Construct,
    MonsterCategory::Demon,
    MonsterCategory::Undead,
];

/// Display label of a [`MonsterCategory`].
#[must_use]
pub const fn monster_category_label(category: MonsterCategory) -> &'static str {
    match category {
        MonsterCategory::Beast => "Beast",
        MonsterCategory::Construct => "Construct",
        MonsterCategory::Demon => "Demon",
        MonsterCategory::Eldritch => "Eldritch",
        MonsterCategory::Humanoid => "Humanoid",
        MonsterCategory::Undead => "Undead",
    }
}

/// The key of the interface icon of a [`MonsterCategory`] of `game`.
#[must_use]
pub const fn monster_category_icon(game: Game, category: MonsterCategory) -> &'static str {
    match (game, category) {
        (Game::Poe1, MonsterCategory::Beast) => "monstercategory/categorybeasts",
        (Game::Poe1, MonsterCategory::Construct) => "monstercategory/categoryconstruct",
        (Game::Poe1, MonsterCategory::Demon) => "monstercategory/categorydemon",
        (Game::Poe1, MonsterCategory::Eldritch) => "monstercategory/categoryeldritch",
        (Game::Poe1, MonsterCategory::Humanoid) => "monstercategory/categoryhumanoid",
        (Game::Poe1, MonsterCategory::Undead) => "monstercategory/categoryundead",
        (Game::Poe2, MonsterCategory::Beast) => "monstercategory/beast",
        (Game::Poe2, MonsterCategory::Construct) => "monstercategory/construct",
        (Game::Poe2, MonsterCategory::Demon) => "monstercategory/demon",
        (Game::Poe2, MonsterCategory::Eldritch) => "monstercategory/eldritch",
        (Game::Poe2, MonsterCategory::Humanoid) => "monstercategory/humanoid",
        (Game::Poe2, MonsterCategory::Undead) => "monstercategory/undead",
    }
}

/// Search scope of the Monster Library search input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonsterSearchMode {
    /// Match monster names only.
    #[default]
    Names,
    /// Match monster skill names only.
    Skills,
    /// Match either monster name or skill names.
    Both,
}

impl MonsterSearchMode {
    /// Ordered dropdown choices.
    pub const ALL: &[(Self, &'static str)] = &[
        (Self::Names, "Names"),
        (Self::Skills, "Skills"),
        (Self::Both, "Both"),
    ];
}

/// Sort order of the Monster Library available list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonsterSortMode {
    /// Alphabetical by name.
    #[default]
    Name,
    /// Combined Life + Energy Shield (descending).
    TotalHp,
    /// Life (descending).
    Life,
    /// Energy Shield (descending).
    EnergyShield,
    /// Attack time (ascending, fastest first).
    AttackSpeed,
    /// Base damage multiplier (descending).
    Damage,
    /// Companion Spirit reservation (`PoE` 2, ascending).
    CompanionReservation,
    /// Specter Spirit reservation (`PoE` 2, ascending).
    SpecterReservation,
    /// Fire resistance (descending).
    FireResist,
    /// Cold resistance (descending).
    ColdResist,
    /// Lightning resistance (descending).
    LightningResist,
    /// Chaos resistance (descending).
    ChaosResist,
    /// Sum of all four resistances (descending).
    TotalResist,
    /// Base movement speed (descending).
    MovementSpeed,
}

const SORT_PREFIX: &[(MonsterSortMode, &str)] = &[
    (MonsterSortMode::Name, "Sort by Names"),
    (MonsterSortMode::TotalHp, "Sort by Life + ES"),
    (MonsterSortMode::Life, "Sort by Life"),
    (MonsterSortMode::EnergyShield, "Sort by Energy Shield"),
    (MonsterSortMode::AttackSpeed, "Sort by Attack Speed"),
    (MonsterSortMode::Damage, "Sort by Base Damage"),
];

const POE2_RESERVATION_SORTS: &[(MonsterSortMode, &str)] = &[
    (
        MonsterSortMode::CompanionReservation,
        "Sort by Companion Reservation",
    ),
    (
        MonsterSortMode::SpecterReservation,
        "Sort by Spectre Reservation",
    ),
];

const SORT_SUFFIX: &[(MonsterSortMode, &str)] = &[
    (MonsterSortMode::FireResist, "Sort by Fire Resistance"),
    (MonsterSortMode::ColdResist, "Sort by Cold Resistance"),
    (
        MonsterSortMode::LightningResist,
        "Sort by Lightning Resistance",
    ),
    (MonsterSortMode::ChaosResist, "Sort by Chaos Resistance"),
    (MonsterSortMode::TotalResist, "Sort by Total Resistance"),
    (MonsterSortMode::MovementSpeed, "Sort by Movement Speed"),
];

/// Sort dropdown choices for `game`.
#[must_use]
pub fn monster_sort_options(game: Game) -> Vec<(MonsterSortMode, &'static str)> {
    let mut out =
        Vec::with_capacity(SORT_PREFIX.len() + POE2_RESERVATION_SORTS.len() + SORT_SUFFIX.len());
    out.extend_from_slice(SORT_PREFIX);
    if game == Game::Poe2 {
        out.extend_from_slice(POE2_RESERVATION_SORTS);
    }
    out.extend_from_slice(SORT_SUFFIX);
    out
}

/// Active filter and sort state of the Monster Library modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterFilter {
    /// Search query.
    pub query: String,
    /// Search mode (Names / Skills / Both).
    pub search_mode: MonsterSearchMode,
    /// Sort mode.
    pub sort_mode: MonsterSortMode,
    /// Included categories in [`MONSTER_CATEGORIES`] order.
    pub categories: [bool; 6],
    /// Include non-recommended monsters.
    pub show_all: bool,
    /// Show only itemized corpses (`PoE` 1).
    pub corpses_only: bool,
}

impl Default for MonsterFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            search_mode: MonsterSearchMode::Names,
            sort_mode: MonsterSortMode::Name,
            categories: [true; 6],
            show_all: false,
            corpses_only: false,
        }
    }
}

impl MonsterFilter {
    /// Returns whether `category` is currently enabled.
    #[must_use]
    pub const fn category_enabled(&self, category: MonsterCategory) -> bool {
        self.categories[category_index(category)]
    }

    /// Sets whether `category` is included.
    pub const fn set_category(&mut self, category: MonsterCategory, enabled: bool) {
        self.categories[category_index(category)] = enabled;
    }
}

const fn category_index(category: MonsterCategory) -> usize {
    match category {
        MonsterCategory::Beast => 0,
        MonsterCategory::Humanoid => 1,
        MonsterCategory::Eldritch => 2,
        MonsterCategory::Construct => 3,
        MonsterCategory::Demon => 4,
        MonsterCategory::Undead => 5,
    }
}

/// Whether the lines of `monster` that `mode` searches match `query`.
fn matches_query(monster: &MonsterOption, query: &SearchQuery, mode: MonsterSearchMode) -> bool {
    let name = matches!(mode, MonsterSearchMode::Names | MonsterSearchMode::Both)
        .then_some(monster.name.as_str());
    let skills = matches!(mode, MonsterSearchMode::Skills | MonsterSearchMode::Both)
        .then_some(monster.skill_names.iter().map(String::as_str))
        .into_iter()
        .flatten();
    let lines: Vec<&str> = name.into_iter().chain(skills).collect();
    query.matches_text(&lines)
}

fn hit_point_key(monster: &MonsterOption, mode: MonsterSortMode, game: Game, es_ratio: f64) -> f64 {
    match game {
        Game::Poe1 => {
            let es = monster.energy_shield.unwrap_or(0.0) * (es_ratio / 100.0) * monster.life;
            match mode {
                MonsterSortMode::Life => monster.life,
                MonsterSortMode::EnergyShield => es,
                _ => monster.life + es,
            }
        }
        Game::Poe2 => {
            let es = monster.energy_shield.unwrap_or(0.0);
            match mode {
                MonsterSortMode::Life => monster.life * (1.0 - es),
                MonsterSortMode::EnergyShield => es * monster.life,
                _ => monster.life,
            }
        }
    }
}

fn numeric_sort_key(
    monster: &MonsterOption,
    mode: MonsterSortMode,
    game: Game,
    es_ratio: f64,
) -> f64 {
    match mode {
        MonsterSortMode::Name => 0.0,
        MonsterSortMode::TotalHp | MonsterSortMode::Life | MonsterSortMode::EnergyShield => {
            hit_point_key(monster, mode, game, es_ratio)
        }
        MonsterSortMode::AttackSpeed => monster.attack_time,
        MonsterSortMode::Damage => monster.damage,
        MonsterSortMode::CompanionReservation => {
            monster.companion_reservation.unwrap_or(f64::INFINITY)
        }
        MonsterSortMode::SpecterReservation => monster.specter_reservation.unwrap_or(f64::INFINITY),
        MonsterSortMode::FireResist => monster.fire_resist,
        MonsterSortMode::ColdResist => monster.cold_resist,
        MonsterSortMode::LightningResist => monster.lightning_resist,
        MonsterSortMode::ChaosResist => monster.chaos_resist,
        MonsterSortMode::TotalResist => {
            monster.fire_resist
                + monster.cold_resist
                + monster.lightning_resist
                + monster.chaos_resist
        }
        MonsterSortMode::MovementSpeed => monster.base_movement_speed.unwrap_or(0.0),
    }
}

const fn is_ascending_sort(mode: MonsterSortMode) -> bool {
    matches!(
        mode,
        MonsterSortMode::Name
            | MonsterSortMode::AttackSpeed
            | MonsterSortMode::CompanionReservation
            | MonsterSortMode::SpecterReservation
    )
}

fn compare_names_case_insensitive(left: &str, right: &str) -> Ordering {
    left.to_ascii_lowercase()
        .cmp(&right.to_ascii_lowercase())
        .then_with(|| left.cmp(right))
}

/// Filters and sorts monsters according to upstream `MinionSearchListControl`.
#[must_use]
pub fn filter_monsters<'a>(
    monsters: &'a [MonsterOption],
    filter: &MonsterFilter,
    game: Game,
    library: MonsterLibrary,
    es_ratio: f64,
) -> Vec<&'a MonsterOption> {
    let query = SearchQuery::parse(&filter.query);
    let mut filtered: Vec<&MonsterOption> = monsters
        .iter()
        .filter(|monster| {
            (filter.show_all || monster.recommended)
                && (!filter.corpses_only || monster.itemized_corpse)
                && (library == MonsterLibrary::Beasts || filter.category_enabled(monster.category))
                && matches_query(monster, &query, filter.search_mode)
        })
        .collect();
    let ascending = is_ascending_sort(filter.sort_mode);
    filtered.sort_by(|left, right| {
        if filter.sort_mode == MonsterSortMode::Name {
            return compare_names_case_insensitive(&left.name, &right.name);
        }
        let l_val = numeric_sort_key(left, filter.sort_mode, game, es_ratio);
        let r_val = numeric_sort_key(right, filter.sort_mode, game, es_ratio);
        let ord = if ascending {
            l_val.total_cmp(&r_val)
        } else {
            r_val.total_cmp(&l_val)
        };
        ord.then_with(|| compare_names_case_insensitive(&left.name, &right.name))
    });
    filtered
}
