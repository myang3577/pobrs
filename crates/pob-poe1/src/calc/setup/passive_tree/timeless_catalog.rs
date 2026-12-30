//! Timeless jewel kinds: their unique items, conquerors, searchable Legion passives, and the
//! item text of a seed (`Data/Uniques/jewel.lua`, `timelessJewelTypes` in `Data.lua`).

use std::collections::BTreeMap;

use pob_data_gen::game_data::{
    GameDataBundle, LegionData, LegionNodeDef, LegionStat, TimelessConquerorDef, legion_seed_range,
};

use super::timeless::roll_line;

const fn conqueror(
    name: &'static str,
    jewel_type: &'static str,
    conqueror_index: u8,
    conqueror_version: u8,
    is_current: bool,
) -> TimelessConquerorDef {
    TimelessConquerorDef {
        name,
        jewel_type,
        keystone: (conqueror_index, conqueror_version),
        is_current,
    }
}

/// Conqueror names with their jewel type and keystone (`conquerorList` in `ModParser.lua`).
/// Current conquerors appear in `TreeTab.lua` order; legacy entries stay for item parsing.
pub(super) const CONQUERORS: [TimelessConquerorDef; 29] = [
    conqueror("doryani", "Vaal", 3, 0, true),
    conqueror("xibaqua", "Vaal", 1, 0, true),
    conqueror("mazcotl", "Vaal", 2, 1, true),
    conqueror("zerphi", "Vaal", 2, 0, false),
    conqueror("ahuana", "Vaal", 2, 1, false),
    conqueror("kaom", "Karui", 1, 0, true),
    conqueror("rakiata", "Karui", 2, 0, true),
    conqueror("akoya", "Karui", 3, 1, true),
    conqueror("kiloava", "Karui", 3, 0, false),
    conqueror("asenath", "Maraketh", 2, 0, true),
    conqueror("nasima", "Maraketh", 3, 0, true),
    conqueror("balbala", "Maraketh", 1, 1, true),
    conqueror("deshret", "Maraketh", 1, 0, false),
    conqueror("avarius", "Templar", 3, 0, true),
    conqueror("dominus", "Templar", 2, 0, true),
    conqueror("maxarius", "Templar", 1, 1, true),
    conqueror("venarius", "Templar", 1, 0, false),
    conqueror("cadiro", "Eternal", 1, 0, true),
    conqueror("victario", "Eternal", 2, 0, true),
    conqueror("caspiro", "Eternal", 3, 1, true),
    conqueror("chitus", "Eternal", 3, 0, false),
    conqueror("vorana", "Kalguuran", 1, 0, true),
    conqueror("uhtred", "Kalguuran", 2, 0, true),
    conqueror("medved", "Kalguuran", 3, 0, true),
    conqueror("tecrod", "AbyssMurderous", 0, 0, true),
    conqueror("ulaman", "AbyssSearching", 0, 0, true),
    conqueror("kurgal", "AbyssHypnotic", 0, 0, true),
    conqueror("amanamu", "AbyssGhastly", 0, 0, true),
    conqueror("zorath", "AbyssSpecial", 0, 0, true),
];

/// Lowest jewel type of the Abyss jewels, which have no radius.
const FIRST_ABYSS_TYPE: u8 = 7;

/// Item seed range of the Abyss jewels: `Subjugating (100-8000) souls`.
const ABYSS_ITEM_SEEDS: (u32, u32, u32) = (100, 8000, 1);

/// One kind of timeless jewel with its own lookup table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelessJewelKind {
    /// Lookup table number, 1 to 11 (`timelessJewelTypes`).
    pub id: u8,
    /// Display name of the kind, for example `Glorious Vanity` or `Abyss Tecrod`.
    pub name: &'static str,
    /// Name of the unique item.
    pub item_name: &'static str,
    /// Base type of the unique item.
    pub base: &'static str,
    /// The `AlternateTreeVersions` id of the jewel type, for example `Vaal`.
    pub(super) jewel_type: &'static str,
    /// Conqueror kind in the Legion passive ids, for example `vaal`.
    pub(super) kind: &'static str,
    /// Seed line text before the seed, and between the seed and the conqueror name.
    pub(super) seed_text: (&'static str, &'static str),
    /// Last mod line before `Historic`: the faction that conquers the passives.
    conquered_by: &'static str,
}

const fn legion(
    (id, jewel_type): (u8, &'static str),
    item_name: &'static str,
    kind: &'static str,
    seed_text: (&'static str, &'static str),
    faction: &'static str,
) -> TimelessJewelKind {
    TimelessJewelKind {
        id,
        jewel_type,
        name: item_name,
        item_name,
        base: "Timeless Jewel",
        kind,
        seed_text,
        conquered_by: faction,
    }
}

const fn abyss(
    (id, jewel_type): (u8, &'static str),
    name: &'static str,
    item_name: &'static str,
    base: &'static str,
    kind: &'static str,
) -> TimelessJewelKind {
    TimelessJewelKind {
        id,
        jewel_type,
        name,
        item_name,
        base,
        kind,
        seed_text: if id == 11 {
            ("Binding ", " souls to phylacteries to sustain ")
        } else {
            ("Subjugating ", " souls in the thrall of ")
        },
        conquered_by: "Abyssal",
    }
}

/// All timeless jewel kinds in lookup table order.
pub(super) const JEWEL_KINDS: [TimelessJewelKind; 11] = [
    legion(
        (1, "Vaal"),
        "Glorious Vanity",
        "vaal",
        ("Bathed in the blood of ", " sacrificed in the name of "),
        "Vaal",
    ),
    legion(
        (2, "Karui"),
        "Lethal Pride",
        "karui",
        ("Commanded leadership over ", " warriors under "),
        "Karui",
    ),
    legion(
        (3, "Maraketh"),
        "Brutal Restraint",
        "maraketh",
        ("Denoted service of ", " dekhara in the akhara of "),
        "Maraketh",
    ),
    legion(
        (4, "Templar"),
        "Militant Faith",
        "templar",
        (
            "Carved to glorify ",
            " new faithful converted by High Templar ",
        ),
        "Templars",
    ),
    legion(
        (5, "Eternal"),
        "Elegant Hubris",
        "eternal",
        ("Commissioned ", " coins to commemorate "),
        "Eternal Empire",
    ),
    legion(
        (6, "Kalguuran"),
        "Heroic Tragedy",
        "kalguur",
        ("Remembrancing ", " songworthy deeds by the line of "),
        "Kalguur",
    ),
    abyss(
        (7, "AbyssMurderous"),
        "Abyss Tecrod",
        "Festering Vengeance",
        "Murderous Eye Jewel",
        "abyss_murderous",
    ),
    abyss(
        (8, "AbyssSearching"),
        "Abyss Ulaman",
        "Extinguishing Grasp",
        "Searching Eye Jewel",
        "abyss_searching",
    ),
    abyss(
        (9, "AbyssHypnotic"),
        "Abyss Kurgal",
        "Baleful Dominion",
        "Hypnotic Eye Jewel",
        "abyss_hypnotic",
    ),
    abyss(
        (10, "AbyssGhastly"),
        "Abyss Amanamu",
        "Destructive Aspiration",
        "Ghastly Eye Jewel",
        "abyss_ghastly",
    ),
    abyss(
        (11, "AbyssSpecial"),
        "Abyss Zorath",
        "Reclaimed Malevolence",
        "Assembled Eye Jewel",
        "abyss_special",
    ),
];

/// The Legion passive that `conqueror` gives to keystones (`AlternatePassiveSkills`).
pub(super) fn conqueror_keystone<'a>(
    data: &'a GameDataBundle,
    conqueror: &TimelessConquerorDef,
) -> Option<&'a LegionNodeDef> {
    let (index, version) = conqueror.keystone;
    data.timeless_keystone(conqueror.jewel_type, index, version)
}

/// The seed and the conqueror of the seed line `line` of a timeless jewel.
pub(super) fn read_seed_line(line: &str) -> Option<(String, &'static TimelessConquerorDef)> {
    let lower = line.to_lowercase();
    JEWEL_KINDS.iter().find_map(|jewel| {
        let (before, between) = jewel.seed_text;
        let rest = lower.strip_prefix(&before.to_lowercase())?;
        let (seed, name) = rest.split_once(&between.to_lowercase())?;
        let conqueror = CONQUERORS.iter().find(|entry| entry.name == name.trim())?;
        Some((seed.to_owned(), conqueror))
    })
}

/// The conqueror that the seed line `line` of a timeless jewel names. The seed can be a range.
#[must_use]
pub fn timeless_conqueror(line: &str) -> Option<&'static TimelessConquerorDef> {
    read_seed_line(line).map(|(_, conqueror)| conqueror)
}

/// Returns all timeless jewel kinds in lookup table order (jewel types 1 to 11).
#[must_use]
pub fn timeless_jewel_kinds() -> &'static [TimelessJewelKind] {
    &JEWEL_KINDS
}

/// Returns the timeless jewel kind of a jewel type (1 to 11).
#[must_use]
pub fn timeless_jewel_kind(jewel_type: u8) -> Option<&'static TimelessJewelKind> {
    JEWEL_KINDS.iter().find(|kind| kind.id == jewel_type)
}

/// One conqueror of a timeless jewel kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessConqueror {
    /// Conqueror name as the item shows it, for example `Doryani`.
    pub name: String,
    /// Name of the keystone that the conqueror gives, if any.
    pub keystone: Option<String>,
}

/// A Legion passive that a timeless jewel can give to a tree passive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelessModRef<'a> {
    /// The Legion passive.
    pub def: &'a LegionNodeDef,
    /// True when the passive replaces the tree passive, false when it adds stats.
    pub replaces: bool,
    /// Rolls of the first and second stat that the tree search weighs: Glorious Vanity weighs
    /// its `sortedStats`, Abyss jewels the stats with index 1 and 2. `None` for the first stat
    /// counts as a roll of 1, and `None` for the second as no second stat. Other jewels have
    /// fixed values and no rolls.
    pub rolls: [Option<f64>; 2],
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

impl TimelessJewelKind {
    /// True for the Legion jewels, which conquer the passives in a Large radius. The Abyss
    /// jewels conquer the passives of their lookup table instead.
    #[must_use]
    pub fn has_radius(&self) -> bool {
        self.id < FIRST_ABYSS_TYPE
    }

    /// Item seed range as `(min, max, step)`. The Legion jewels read it from their lookup
    /// table layout. The Abyss jewels use the item range, because their table header, which
    /// holds the exact range, loads only with the table.
    #[must_use]
    pub fn item_seed_range(&self) -> (u32, u32, u32) {
        legion_seed_range(self.id).unwrap_or(ABYSS_ITEM_SEEDS)
    }

    /// The current conquerors of the kind for the seed finder (`TreeTab.lua`). Legacy pre-3.11
    /// conquerors and renamed aliases stay recognized by [`Self::has_conqueror`].
    #[must_use]
    pub fn conquerors(&self, data: &GameDataBundle) -> Vec<TimelessConqueror> {
        CONQUERORS
            .iter()
            .filter(|entry| entry.jewel_type == self.jewel_type && entry.is_current)
            .map(|entry| TimelessConqueror {
                name: capitalized(entry.name),
                keystone: conqueror_keystone(data, entry).map(|def| def.name.clone()),
            })
            .collect()
    }

    /// Returns whether `name` is a conqueror of the kind. Case does not matter.
    #[must_use]
    pub fn has_conqueror(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase();
        CONQUERORS
            .iter()
            .any(|entry| entry.jewel_type == self.jewel_type && entry.name == name)
    }

    /// The seed line of the item, for example
    /// `Bathed in the blood of 1234 sacrificed in the name of Doryani`.
    #[must_use]
    pub fn seed_line(&self, seed: u32, conqueror: &str) -> String {
        let (before, between) = self.seed_text;
        format!("{before}{seed}{between}{}", capitalized(conqueror.trim()))
    }

    /// Unique item text of the jewel with a seed and a conqueror.
    #[must_use]
    pub fn item_text(&self, seed: u32, conqueror: &str) -> String {
        let (radius, area) = if self.has_radius() {
            ("Radius: Large\n", "in radius")
        } else {
            ("", "affected")
        };
        format!(
            "Rarity: UNIQUE\n{}\n{}\nLimited to: 1 Historic\n{radius}Implicits: 0\n{}\n\
             Passives {area} are Conquered by the {}\nHistoric",
            self.item_name,
            self.base,
            self.seed_line(seed, conqueror),
            self.conquered_by,
        )
    }

    /// The Legion passives that the lookup table of the kind can give, sorted by name and id.
    /// A passive that both replaces and adds is listed once, as a replacement. The keystones of
    /// the Legion jewels, which depend on the conqueror and not on the seed, are left out. So are
    /// the fixed small passives of the Legion jewels other than Glorious Vanity.
    #[must_use]
    pub fn searchable_mods<'a>(&self, legion: &'a LegionData) -> Vec<TimelessModRef<'a>> {
        let prefix = if self.has_radius() && self.id != 1 {
            format!("{}_notable", self.kind)
        } else {
            format!("{}_", self.kind)
        };
        let searchable = |def: &&LegionNodeDef| {
            def.id.starts_with(&prefix) && !(self.has_radius() && def.id.contains("_keystone"))
        };
        let mut by_id: BTreeMap<&str, TimelessModRef<'a>> = BTreeMap::new();
        for def in legion.additions.iter().filter(searchable) {
            by_id.insert(
                &def.id,
                TimelessModRef {
                    def,
                    rolls: [None, None],
                    replaces: false,
                },
            );
        }
        for def in legion.nodes.iter().filter(searchable) {
            by_id.insert(
                &def.id,
                TimelessModRef {
                    def,
                    rolls: [None, None],
                    replaces: true,
                },
            );
        }
        let mut mods: Vec<_> = by_id.into_values().collect();
        mods.sort_by(|a, b| (&a.def.name, &a.def.id).cmp(&(&b.def.name, &b.def.id)));
        mods
    }
}

/// The stat lines of a Legion passive with the roll of each stat that `roll` gives
/// (`replaceHelperFunc`). The tree search measures a passive with a roll of 100 for one stat.
///
/// With one line for each stat, a line takes only the roll of its stat (`sortedStats` follows the
/// line order), as two stats can have the same range. Lines that share stats take each roll.
#[must_use]
pub fn rolled_legion_lines(def: &LegionNodeDef, roll: impl Fn(&LegionStat) -> f64) -> Vec<String> {
    let own_stats = def.stat_lines.len() == def.sorted_stats.len();
    def.stat_lines
        .iter()
        .enumerate()
        .map(|(position, line)| {
            def.stats
                .iter()
                .filter(|stat| !own_stats || def.sorted_stats[position] == stat.key)
                .fold(line.clone(), |text, stat| {
                    roll_line(&text, &stat.key, stat, roll(stat))
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_data_gen::game_data::TimelessJewelTypeDef;

    use super::JEWEL_KINDS;

    #[test]
    fn every_kind_has_the_number_of_its_client_row() -> Result<(), serde_json::Error> {
        let client: Vec<TimelessJewelTypeDef> =
            serde_json::from_value(pob_fixtures::timeless_jewel_types(Game::Poe1))?;
        for kind in &JEWEL_KINDS {
            let row = client
                .iter()
                .find(|client| client.id == kind.jewel_type)
                .map(|client| client.row);
            assert_eq!(row, Some(kind.id), "{}", kind.name);
        }
        Ok(())
    }
}
