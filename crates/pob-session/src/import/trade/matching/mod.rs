//! The trade stat of a mod line: the line matches the text of a trade stat of the trade data,
//! with `#` for each value, or another text that the game has for the stat
//! (`TradeHelpers.findTradeHash` and `findTradeIdOption`).

mod text;

use std::collections::HashMap;

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_core::item::timeless_seed;
use serde_json::{Value, json};

pub(super) use self::text::pattern;
use self::text::{Number, has_fixed_numbers, item_pattern, line_value, without_note};
use crate::views::items::clipboard::game_item::GameItemModKind;

/// The trade stats of a mod line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StatMatch {
    /// IDs of the trade stats. More than one when the text of the line is ambiguous.
    pub(super) ids: Vec<String>,
    /// The text that the trade site has for the first stat, in lower case and with `#` for each
    /// number.
    pub(super) pattern: String,
    /// The value of the line, or the middle of a `# to #` range. `None` when the trade stat has
    /// no value.
    pub(super) value: Option<f64>,
    /// The line shows the opposite value of the trade stat, such as `reduced` for `increased`.
    pub(super) invert: bool,
    /// The exact value of the trade stat, such as the seed of a timeless jewel.
    pub(super) option: Option<Value>,
}

impl StatMatch {
    fn add(&mut self, stat_type: &str, stat: &SiteStat) {
        let id = format!("{stat_type}.{}", stat.id);
        if !self.ids.contains(&id) {
            self.ids.push(id);
        }
    }
}

/// The trade stats of a game by the text of each stat.
#[derive(Debug)]
pub(crate) struct StatIndex {
    game: Game,
    /// The types of the stats of each group of the trade data.
    types: Vec<Vec<String>>,
    /// The stats with each text pattern of the trade site.
    by_pattern: HashMap<String, Vec<SiteStat>>,
    /// The stats with each other text pattern of the game.
    by_wording: HashMap<String, Vec<Wording>>,
    /// The ID of each pseudo stat by its text.
    pseudo: HashMap<String, String>,
}

/// A text of a trade stat.
#[derive(Debug)]
struct SiteStat {
    /// The index of its types.
    group: usize,
    /// The ID without the type, such as `stat_123`, or `stat_123|4` for a stat with options.
    id: String,
    /// The numbers of the text.
    numbers: Vec<Number>,
}

/// Another text that the game has for a trade stat.
#[derive(Debug)]
struct Wording {
    stat: SiteStat,
    /// The text pattern of the trade site.
    site_pattern: String,
    /// The value of the stat when the text does not have it.
    value: Option<f64>,
    /// The text shows the opposite value.
    negated: bool,
}

/// The types of the trade stats that a mod of `kind` can have, the best one first. The explicit
/// stats of the trade site also find fractured mods, and in `PoE` 2 the desecrated and the crafted
/// ones. In `PoE` 1 they do not find crafted mods.
pub(super) const fn stat_types(game: Game, kind: GameItemModKind) -> &'static [&'static str] {
    match (kind, game) {
        // The skill of an item is a type of its own in `PoE` 2.
        (GameItemModKind::Implicit, _) => &["implicit", "skill"],
        (GameItemModKind::Enchant, _) => &["enchant"],
        (GameItemModKind::Rune, _) => &["rune"],
        (GameItemModKind::Scourge, _) => &["scourge"],
        (GameItemModKind::Explicit, _) => &["explicit"],
        (GameItemModKind::Crafted, Game::Poe1) => &["crafted"],
        (GameItemModKind::Crafted, Game::Poe2) => &["explicit", "crafted"],
        (GameItemModKind::Fractured, _) => &["explicit", "fractured"],
        (GameItemModKind::Desecrated, _) => &["explicit", "desecrated"],
    }
}

impl StatIndex {
    /// The index of the trade stats of `trade`.
    pub(crate) fn new(trade: &TradeData) -> Self {
        let mut by_pattern: HashMap<String, Vec<SiteStat>> = HashMap::new();
        let mut by_id: HashMap<&str, Vec<(usize, &str)>> = HashMap::new();
        for (group, stats) in trade.stats.iter().enumerate() {
            for (id, text) in &stats.stats {
                by_id.entry(id).or_default().push((group, text));
                let (key, numbers) = pattern(without_note(text));
                if let Some(item_key) = item_pattern(&key) {
                    by_pattern.entry(item_key).or_default().push(SiteStat {
                        group,
                        id: id.clone(),
                        numbers: numbers.clone(),
                    });
                }
                by_pattern.entry(key).or_default().push(SiteStat {
                    group,
                    id: id.clone(),
                    numbers,
                });
            }
        }
        let mut by_wording: HashMap<String, Vec<Wording>> = HashMap::new();
        for wording in &trade.wordings {
            let (key, numbers) = pattern(&wording.text);
            let stats = by_id.get(wording.stat.as_str()).into_iter().flatten();
            let entry = by_wording.entry(key).or_default();
            entry.extend(stats.map(|(group, text)| Wording {
                stat: SiteStat {
                    group: *group,
                    id: wording.stat.clone(),
                    numbers: numbers.clone(),
                },
                site_pattern: pattern(without_note(text)).0,
                value: wording.value.map(f64::from),
                negated: wording.negated,
            }));
        }
        Self {
            game: trade.game,
            types: trade
                .stats
                .iter()
                .map(|stats| stats.types.clone())
                .collect(),
            by_pattern,
            by_wording,
            pseudo: trade
                .pseudo_stats
                .iter()
                .map(|stat| (stat.text.clone(), stat.id.clone()))
                .collect(),
        }
    }

    /// The ID of the pseudo stat with `text`, such as `Has Room: Apex of Atzoatl`.
    pub(super) fn pseudo(&self, text: &str) -> Option<&str> {
        self.pseudo.get(text).map(String::as_str)
    }

    fn has_type(&self, stat: &SiteStat, stat_type: &str) -> bool {
        self.types[stat.group]
            .iter()
            .any(|known| known == stat_type)
    }

    /// The trade stats of `stat_type`, such as `explicit`, whose text on the trade site is `key`.
    fn by_site_text(&self, stat_type: &str, key: &str, values: &[Number]) -> Option<StatMatch> {
        let mut stats = self.by_pattern.get(key)?.iter().filter(|stat| {
            self.has_type(stat, stat_type) && has_fixed_numbers(&stat.numbers, values)
        });
        let first = stats.next()?;
        let mut found = StatMatch {
            ids: vec![format!("{stat_type}.{}", first.id)],
            pattern: key.to_owned(),
            value: line_value(key, &first.numbers, values),
            invert: false,
            option: None,
        };
        for stat in stats {
            found.add(stat_type, stat);
        }
        Some(found)
    }

    /// The trade stats of `stat_type` for which the game has the other text `key`.
    fn by_game_text(&self, stat_type: &str, key: &str, values: &[Number]) -> Option<StatMatch> {
        let mut wordings = self.by_wording.get(key)?.iter().filter(|wording| {
            self.has_type(&wording.stat, stat_type)
                && has_fixed_numbers(&wording.stat.numbers, values)
        });
        let first = wordings.next()?;
        let mut found = StatMatch {
            ids: vec![format!("{stat_type}.{}", first.stat.id)],
            pattern: first.site_pattern.clone(),
            value: first
                .value
                .or_else(|| line_value(key, &first.stat.numbers, values)),
            invert: first.negated,
            option: None,
        };
        // One search value cannot serve stats with values that differ in the sign.
        for wording in wordings.filter(|wording| wording.negated == first.negated) {
            found.add(stat_type, &wording.stat);
        }
        Some(found)
    }

    /// The trade stats of the mod line `line` with the first of `types` that has one, or `None`
    /// when the trade site has no stat for it.
    pub(super) fn find(&self, types: &[&str], line: &str) -> Option<StatMatch> {
        let (key, values) = pattern(line);
        let mut found = types.iter().find_map(|stat_type| {
            self.by_site_text(stat_type, &key, &values)
                .or_else(|| self.by_game_text(stat_type, &key, &values))
        })?;
        // Each seed of a timeless jewel makes another jewel.
        if let Some((seed, _)) = timeless_seed(self.game, line.to_lowercase().trim()) {
            found.option = Some(json!({ "min": seed, "max": seed }));
        }
        Some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The index of the stats `[types, ID, text]` of `game`.
    fn index_of(
        game: Game,
        stats: &[(&[&str], &str, &str)],
    ) -> Result<StatIndex, serde_json::Error> {
        index_with(game, stats, &json!([]))
    }

    fn index_with(
        game: Game,
        stats: &[(&[&str], &str, &str)],
        wordings: &Value,
    ) -> Result<StatIndex, serde_json::Error> {
        let stats: Vec<Value> = stats
            .iter()
            .map(|(types, id, text)| json!({ "types": types, "stats": [[id, text]] }))
            .collect();
        let trade: TradeData = serde_json::from_value(json!({
            "game": game,
            "upstream_commit": "test",
            "query_mods": {},
            "pseudo_stats": [],
            "stats": stats,
            "wordings": wordings,
            "currency_names": {},
        }))?;
        Ok(StatIndex::new(&trade))
    }

    #[test]
    fn a_line_has_the_value_and_the_fixed_numbers_of_its_stat() -> Result<(), serde_json::Error> {
        const EXPLICIT: &[&str] = &["explicit"];
        let index = index_of(
            Game::Poe1,
            &[
                (EXPLICIT, "stat_1", "Adds # to # Fire Damage"),
                (EXPLICIT, "stat_2", "#% increased Damage per 15 Strength"),
                (EXPLICIT, "stat_3", "#% increased Damage per 100 Strength"),
                (EXPLICIT, "stat_4", "1% less Damage taken per # Strength"),
                (EXPLICIT, "stat_5", "You gain its Modifiers for 60 seconds"),
                (EXPLICIT, "stat_6|2", "Radius can be Allocated Passage"),
                (EXPLICIT, "stat_7", "Grants Level # Envy"),
            ],
        )?;
        for (line, id, value) in [
            ("Adds 5 to 10 Fire Damage", "stat_1", Some(7.5)),
            ("3% increased Damage per 15 Strength", "stat_2", Some(3.0)),
            ("4% increased Damage per 100 Strength", "stat_3", Some(4.0)),
            (
                "1% less Damage taken per 200 Strength",
                "stat_4",
                Some(200.0),
            ),
            ("You gain its Modifiers for 60 seconds", "stat_5", None),
            ("Radius can be Allocated Passage", "stat_6|2", None),
            ("Radius can be Allocated", "stat_6|2", None),
            ("Grants Level 15 Envy Skill", "stat_7", Some(15.0)),
        ] {
            let found = index
                .find(EXPLICIT, line)
                .map(|found| (found.ids, found.value));
            assert_eq!(
                found,
                Some((vec![format!("explicit.{id}")], value)),
                "{line}"
            );
        }
        assert_eq!(
            index.find(EXPLICIT, "3% increased Damage per 20 Strength"),
            None
        );
        Ok(())
    }

    #[test]
    fn other_texts_of_the_game_find_the_stat() -> Result<(), serde_json::Error> {
        let types: &[&str] = &["explicit"];
        let index = index_with(
            Game::Poe1,
            &[
                (types, "stat_1", "Fire # additional Arrows"),
                (types, "stat_2", "#% increased Armour (Local)"),
                (types, "stat_3", "#% increased Armour"),
                (types, "stat_4", "Always Poison"),
                (types, "stat_5", "#% chance to Poison"),
            ],
            &json!([
                { "stat": "stat_1", "text": "Fire an additional Arrow", "value": 1 },
                { "stat": "stat_2", "text": "#% reduced Armour", "negated": true },
                { "stat": "stat_3", "text": "#% reduced Armour", "negated": true },
                { "stat": "stat_5", "text": "Always Poison", "value": 100 },
            ]),
        )?;
        for (line, ids, pattern, value, invert) in [
            (
                "Fire an additional Arrow",
                vec!["explicit.stat_1"],
                "fire # additional arrows",
                Some(1.0),
                false,
            ),
            (
                "8% reduced Armour",
                vec!["explicit.stat_2", "explicit.stat_3"],
                "#% increased armour",
                Some(8.0),
                true,
            ),
            // The text of the trade site is better than another text of the game.
            (
                "Always Poison",
                vec!["explicit.stat_4"],
                "always poison",
                None,
                false,
            ),
        ] {
            assert_eq!(
                index.find(types, line),
                Some(StatMatch {
                    ids: ids.into_iter().map(str::to_owned).collect(),
                    pattern: pattern.to_owned(),
                    value,
                    invert,
                    option: None,
                }),
                "{line}"
            );
        }
        Ok(())
    }

    #[test]
    fn each_kind_of_mod_finds_the_type_that_the_site_has() -> Result<(), serde_json::Error> {
        let stats: &[(&[&str], &str, &str)] = &[
            (
                &["crafted", "desecrated", "explicit", "fractured"],
                "stat_1",
                "# to Life",
            ),
            (&["crafted"], "stat_2", "# to Craft"),
            (&["desecrated"], "stat_3", "# to Well"),
            (&["fractured"], "stat_4", "# to Fracture"),
            (&["skill"], "blink", "Grants Skill: Level # Blink"),
        ];
        for (game, kind, line, id) in [
            (
                Game::Poe1,
                GameItemModKind::Explicit,
                "5 to Life",
                "explicit.stat_1",
            ),
            (
                Game::Poe1,
                GameItemModKind::Crafted,
                "5 to Life",
                "crafted.stat_1",
            ),
            (
                Game::Poe1,
                GameItemModKind::Fractured,
                "5 to Life",
                "explicit.stat_1",
            ),
            (
                Game::Poe1,
                GameItemModKind::Fractured,
                "5 to Fracture",
                "fractured.stat_4",
            ),
            (
                Game::Poe2,
                GameItemModKind::Crafted,
                "5 to Life",
                "explicit.stat_1",
            ),
            (
                Game::Poe2,
                GameItemModKind::Crafted,
                "5 to Craft",
                "crafted.stat_2",
            ),
            (
                Game::Poe2,
                GameItemModKind::Desecrated,
                "5 to Life",
                "explicit.stat_1",
            ),
            (
                Game::Poe2,
                GameItemModKind::Desecrated,
                "5 to Well",
                "desecrated.stat_3",
            ),
            (
                Game::Poe2,
                GameItemModKind::Implicit,
                "Grants Skill: Level 9 Blink",
                "skill.blink",
            ),
        ] {
            let found = index_of(game, stats)?.find(stat_types(game, kind), line);
            assert_eq!(
                found.map(|found| found.ids),
                Some(vec![id.to_owned()]),
                "{game} {kind:?} {line}"
            );
        }
        let explicit = stat_types(Game::Poe1, GameItemModKind::Explicit);
        assert_eq!(
            index_of(Game::Poe1, stats)?.find(explicit, "5 to Craft"),
            None
        );
        Ok(())
    }

    #[test]
    fn timeless_lines_have_the_exact_seed() -> Result<(), serde_json::Error> {
        let types: &[&str] = &["explicit"];
        for (game, id, text, line) in [
            (
                Game::Poe1,
                "pseudo_timeless_jewel_ahuana",
                "Bathed in the blood of # sacrificed in the name of Mazcotl",
                "Bathed in the blood of 2000 sacrificed in the name of Mazcotl",
            ),
            (
                Game::Poe2,
                "stat_3418580811|23",
                "Remembrancing # songworthy deeds by the line of Olroth Passives are Conquered",
                "Remembrancing 2000 songworthy deeds by the line of Olroth Passives are Conquered",
            ),
        ] {
            let found = index_of(game, &[(types, id, text)])?.find(types, line);
            assert_eq!(
                found.map(|found| (found.ids, found.option)),
                Some((
                    vec![format!("explicit.{id}")],
                    Some(json!({ "min": 2000, "max": 2000 }))
                ))
            );
        }
        Ok(())
    }
}
