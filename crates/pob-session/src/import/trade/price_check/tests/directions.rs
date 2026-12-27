//! The lines of the unique items that get a maximum in a price check.

use std::collections::BTreeSet;
use std::fs;

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::{shipped_bundle, workspace_data_dir};

use super::super::lower_is_better::lower_is_better;
use super::{StatIndex, TestResult, fixtures};

/// `line` of the game data with the first end of each range such as `(20-30)`, and without tags.
fn lowest(line: &str) -> String {
    let (_, mut rest) = line.rsplit_once('}').unwrap_or(("", line));
    let mut text = String::new();
    while let Some((before, after)) = rest.split_once('(') {
        text.push_str(before);
        let range = after
            .split_once(')')
            .filter(|(range, _)| !range.contains(char::is_alphabetic));
        let Some((range, after)) = range else {
            text.push('(');
            rest = after;
            continue;
        };
        let end = range.get(1..).and_then(|range| range.find('-'));
        text.push_str(end.map_or(range, |end| &range[..=end]));
        rest = after;
    }
    text + rest
}

/// `line` with `#` for each number: a new roll in the game does not change the list.
fn without_numbers(line: &str) -> String {
    let mut text = String::new();
    for part in line.split_inclusive(|letter: char| !letter.is_ascii_digit() && letter != '.') {
        let number = part.trim_start_matches(|letter: char| letter.is_ascii_digit());
        if number.len() == part.len() {
            text.push_str(part);
        } else {
            text.push('#');
            text.extend(part.chars().last().filter(|end| !end.is_ascii_digit()));
        }
    }
    text
}

#[test]
fn the_unique_items_have_a_maximum_for_each_bad_line() -> TestResult {
    let mut found = BTreeSet::new();
    for game in [Game::Poe1, Game::Poe2] {
        let index = StatIndex::new(&TradeData::load_from_dir(game, &workspace_data_dir())?);
        let uniques = &shipped_bundle(game)?.uniques;
        for line in uniques.iter().flat_map(|unique| unique.raw.lines()) {
            let line = lowest(line);
            let stat = index.find(&["explicit", "implicit", "enchant"], &line);
            if stat.is_some_and(|stat| stat.value.is_some() && lower_is_better(&stat)) {
                found.insert(format!("{game}: {}", without_numbers(&line)));
            }
        }
    }
    let list = fs::read_to_string(fixtures().join("lines_with_a_maximum.txt"))?;
    let expected: BTreeSet<String> = list.lines().map(str::to_owned).collect();
    let added: Vec<&String> = found.difference(&expected).collect();
    let removed: Vec<&String> = expected.difference(&found).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "check the direction of these lines, then change the list\nadded: {added:#?}\nremoved: \
         {removed:#?}"
    );
    Ok(())
}
