//! Tests for the URL of a poe.ninja builds search.

use pob_core::Game;

use super::{LinkedSupports, PoeNinjaSearch, PoeNinjaUrlError};

fn search(league: &str) -> PoeNinjaSearch {
    PoeNinjaSearch {
        game: Game::Poe1,
        league: league.to_owned(),
        classes: Vec::new(),
        skills: Vec::new(),
        spirit_gems: Vec::new(),
        any_gems: Vec::new(),
        linked_supports: Vec::new(),
        keystones: Vec::new(),
        items: Vec::new(),
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[test]
fn links_the_poe2_builds_page() {
    let search = PoeNinjaSearch {
        game: Game::Poe2,
        classes: names(&["Abyssal Lich"]),
        ..search("vaal")
    };
    assert_eq!(
        search.url(),
        Ok("https://poe.ninja/poe2/builds/vaal?class=Abyssal%20Lich".to_owned())
    );
}

#[test]
fn encodes_each_value_joins_values_with_commas_and_keeps_the_parameter_order() {
    let search = PoeNinjaSearch {
        classes: names(&["Necromancer"]),
        skills: names(&["Summon Raging Spirit"]),
        any_gems: names(&["Hatred", "Flesh Offering"]),
        keystones: names(&["Elemental Overload"]),
        items: names(&["The Covenant", "Ventor's Gamble"]),
        ..search("settlers")
    };
    assert_eq!(
        search.url(),
        Ok(concat!(
            "https://poe.ninja/poe1/builds/settlers?class=Necromancer",
            "&skills=Summon%20Raging%20Spirit&allskills=Hatred,Flesh%20Offering",
            "&items=The%20Covenant,Ventor's%20Gamble&keypassives=Elemental%20Overload",
        )
        .to_owned())
    );
}

#[test]
fn links_the_supports_of_each_skill_in_a_parameter_of_the_skill() {
    let linked = |skill: &str, is_spirit, supports: &[&str]| LinkedSupports {
        skill: skill.to_owned(),
        is_spirit,
        supports: names(supports),
    };
    let search = PoeNinjaSearch {
        game: Game::Poe2,
        skills: names(&["Essence Drain"]),
        spirit_gems: names(&["Virtuous Barrier"]),
        linked_supports: vec![
            linked(
                "Essence Drain",
                false,
                &["Swift Affliction I", "Pierce III"],
            ),
            linked("Virtuous Barrier", true, &["Armour Demolisher II"]),
        ],
        ..search("vaal")
    };
    assert_eq!(
        search.url(),
        Ok(concat!(
            "https://poe.ninja/poe2/builds/vaal?skills=Essence%20Drain",
            "&spiritgems=Virtuous%20Barrier",
            "&linkedgems-Essence%20Drain=Swift%20Affliction%20I,Pierce%20III",
            "&spiritlinkedgems-Virtuous%20Barrier=Armour%20Demolisher%20II",
        )
        .to_owned())
    );
}

#[test]
fn encodes_the_commas_and_ampersands_of_a_value_so_that_they_do_not_split_it() {
    let search = PoeNinjaSearch {
        items: names(&["Rise, & Fall"]),
        ..search("settlers")
    };
    assert_eq!(
        search.url(),
        Ok("https://poe.ninja/poe1/builds/settlers?items=Rise%2C%20%26%20Fall".to_owned())
    );
}

#[test]
fn trims_and_encodes_the_league() {
    assert_eq!(
        search("  standard ").url(),
        Ok("https://poe.ninja/poe1/builds/standard".to_owned())
    );
    assert_eq!(
        search("Hardcore Settlers").url(),
        Ok("https://poe.ninja/poe1/builds/Hardcore%20Settlers".to_owned())
    );
}

#[test]
fn refuses_an_empty_league() {
    assert_eq!(search("   ").url(), Err(PoeNinjaUrlError::EmptyLeague));
}
