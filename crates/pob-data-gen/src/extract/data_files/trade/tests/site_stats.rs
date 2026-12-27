//! The list of the trade stats and the other texts that the game has for them.

use pob_core::Game;
use pob_core::item::stat_hash::hash_stats;

use super::super::api::TradeSiteCategory;
use super::super::site_stats::{TradeStatGroup, group_stats};
use super::super::wordings::{TradeStatWording, find_wordings};
use super::stat;
use crate::extract::descriptions::csd::Descriptor;
use crate::extract::descriptions::csd_line;

fn category(id: &str, entries: &[(&str, &str)]) -> TradeSiteCategory {
    TradeSiteCategory {
        id: id.to_owned(),
        entries: entries.iter().map(|(id, text)| stat(id, text)).collect(),
    }
}

fn group(types: &[&str], stats: &[(&str, &str)]) -> TradeStatGroup {
    TradeStatGroup {
        types: types.iter().copied().map(str::to_owned).collect(),
        stats: stats
            .iter()
            .map(|(id, text)| ((*id).to_owned(), (*text).to_owned()))
            .collect(),
    }
}

#[test]
fn a_stat_has_one_entry_with_all_its_types() -> Result<(), String> {
    let categories = [
        category("pseudo", &[("pseudo.total_life", "+# total Life")]),
        category(
            "explicit",
            &[
                ("explicit.stat_1", "+# to Life"),
                ("explicit.stat_2|7", "Allocates Shuriken"),
            ],
        ),
        category("fractured", &[("fractured.stat_1", "+# to Life")]),
        category("veiled", &[("veiled.mod_1", "Veiled")]),
    ];
    assert_eq!(
        group_stats(&categories)?,
        [
            group(&["explicit"], &[("stat_2|7", "Allocates Shuriken")]),
            group(&["explicit", "fractured"], &[("stat_1", "+# to Life")]),
        ]
    );
    let wrong = [category("explicit", &[("implicit.stat_1", "+# to Life")])];
    assert!(group_stats(&wrong).is_err());
    Ok(())
}

/// The description of `stats` with the lines `variants` of a `.csd` file.
fn descriptor(game: Game, stats: &[&str], variants: &[&str]) -> Result<Descriptor, String> {
    let variants = variants.iter().map(|line| {
        csd_line::variant(line, game)?.ok_or_else(|| format!("{line} is not a variant"))
    });
    Ok(Descriptor {
        order: 1,
        stats: stats.iter().copied().map(str::to_owned).collect(),
        variants: variants.collect::<Result<_, _>>()?,
    })
}

fn wording(stat: &str, text: &str, value: Option<i32>, negated: bool) -> TradeStatWording {
    TradeStatWording {
        stat: stat.to_owned(),
        text: text.to_owned(),
        value,
        negated,
    }
}

/// The wordings of the stat `stats` with the site text `site`.
fn wordings(
    game: Game,
    stats: &[&str],
    site: &str,
    variants: &[&str],
) -> Result<Vec<TradeStatWording>, String> {
    let id = trade_stat(stats);
    let groups = [group(&["explicit"], &[(id.as_str(), site)])];
    let descriptors = [
        descriptor(game, stats, variants)?,
        descriptor(game, &["not_on_the_site"], &["\t1|# \"{0} Other\""])?,
    ];
    Ok(find_wordings(game, &descriptors, &groups))
}

fn trade_stat(stats: &[&str]) -> String {
    format!("stat_{}", hash_stats(stats))
}

#[test]
fn a_wording_has_the_value_that_its_text_does_not_show() -> Result<(), String> {
    let id = trade_stat(&["arrows"]);
    let found = wordings(
        Game::Poe1,
        &["arrows"],
        "Fire # additional Arrows (Local)",
        &[
            "\t1 \"Fire an additional Arrow\"",
            "\t2|# \"Fire {0} additional Arrows\"",
        ],
    )?;
    assert_eq!(
        found,
        [wording(&id, "Fire an additional Arrow", Some(1), false)]
    );
    // The limits have milliseconds, and the trade stat has seconds.
    let found = wordings(
        Game::Poe1,
        &["arrows"],
        "Fire every # seconds",
        &[
            "\t1000 \"Fire every second\"",
            "\t# \"Fire every {0} seconds\" milliseconds_to_seconds 1 canonical_line",
        ],
    )?;
    assert_eq!(found, [wording(&id, "Fire every second", None, false)]);
    Ok(())
}

#[test]
fn a_wording_with_the_opposite_word_is_negated() -> Result<(), String> {
    let found = wordings(
        Game::Poe1,
        &["armour"],
        "#% increased Armour",
        &[
            "\t1|# \"{0}% increased Armour\"",
            "\t#|-1 \"{0}% reduced Armour\" negate 1",
            "\t5 \"{{0}% wrong Armour}\"",
        ],
    )?;
    let id = trade_stat(&["armour"]);
    assert_eq!(found, [wording(&id, "#% reduced Armour", None, true)]);
    Ok(())
}

#[test]
fn a_time_lost_jewel_has_its_own_stats_in_poe2() -> Result<(), String> {
    let notable = trade_stat(&["armour", "local_jewel_mod_stats_added_to_notable_passives"]);
    let groups = [group(&["explicit"], &[(notable.as_str(), "Site text")])];
    let armour = |game| descriptor(game, &["armour"], &["\t1|# \"{0} Armour\""]);
    assert_eq!(
        find_wordings(Game::Poe2, &[armour(Game::Poe2)?], &groups),
        [wording(
            &notable,
            "Notable Passive Skills in Radius also grant # Armour",
            None,
            false
        )]
    );
    assert_eq!(
        find_wordings(Game::Poe1, &[armour(Game::Poe1)?], &groups),
        []
    );
    Ok(())
}
