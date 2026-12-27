//! When the prices ask poe.ninja, and what they keep.

use super::*;
use crate::import::transport::Answer;

const OVERVIEW: &str = "?league=Covens&type=UniqueAccessory";
const LEAGUES_URL: &str = "https://poe.ninja/poe1/api/economy/leagues";
const OVERVIEW_URL: &str = "https://poe.ninja/poe1/api/economy/stash/current/item/overview\
                            ?league=Covens&type=UniqueAccessory";
const POE1: &str = include_str!("../fixtures/poe1-accessories.json");
const POE2: &str = include_str!("../fixtures/poe2-accessories.json");

fn ninja() -> Arc<FakeNinja> {
    FakeNinja::new(&[
        ("/economy/leagues", LEAGUES),
        (OVERVIEW, POE1),
        ("?league=Covens&type=UniqueAccessories", POE2),
    ])
}

/// The chaos or divine amount of a Headhunter in `league`.
fn headhunter(
    prices: &PoeNinjaPrices,
    game: Game,
    league: &str,
) -> Result<Option<f64>, NinjaPriceError> {
    let item = NinjaItem::Unique {
        item_class: "Belts",
        name: "Headhunter",
        base_type: match game {
            Game::Poe1 => "Leather Belt",
            Game::Poe2 => "Heavy Belt",
        },
        links: 0,
        corrupted: false,
    };
    let found = prices.price(game, league, &item)?;
    Ok(found.map(|found| found.price.amount))
}

fn request(url: &str, etag: Option<&str>) -> (String, Option<String>) {
    (url.to_owned(), etag.map(str::to_owned))
}

#[test]
fn new_prices_are_used_without_a_request() -> TestResult {
    for (game, minutes, amount) in [(Game::Poe1, 30, 62.0), (Game::Poe2, 60, 296.9)] {
        let (ninja, folder) = (ninja(), Folder::new());
        let prices = folder.prices(&ninja);
        assert_eq!(headhunter(&prices, game, "Covens")?, Some(amount));
        assert_eq!(ninja.requests().len(), 2);
        ninja.wait(minutes - 1);
        assert_eq!(headhunter(&prices, game, "Covens")?, Some(amount));
        // The next start of the app reads the files.
        assert_eq!(
            headhunter(&folder.prices(&ninja), game, "Covens")?,
            Some(amount)
        );
        assert_eq!(ninja.requests(), []);
        ninja.wait(1);
        assert_eq!(headhunter(&prices, game, "Covens")?, Some(amount));
        assert_eq!(ninja.requests().len(), 2);
    }
    Ok(())
}

#[test]
fn old_prices_are_requested_with_their_version() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    headhunter(&folder.prices(&ninja), Game::Poe1, "Covens")?;
    assert_eq!(
        ninja.requests(),
        [request(LEAGUES_URL, None), request(OVERVIEW_URL, None)]
    );

    // The version is the same, so the kept prices are current for the next 30 minutes.
    ninja.wait(30);
    let prices = folder.prices(&ninja);
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    let conditional = [
        request(LEAGUES_URL, Some("W/one")),
        request(OVERVIEW_URL, Some("W/one")),
    ];
    assert_eq!(ninja.requests(), conditional);
    ninja.wait(29);
    headhunter(&folder.prices(&ninja), Game::Poe1, "Covens")?;
    assert_eq!(ninja.requests(), []);

    ninja.wait(1);
    ninja.set(OVERVIEW, &POE1.replace("62.0", "70.0"));
    ninja.set_etag("W/two");
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(70.0));
    assert_eq!(ninja.requests(), conditional);
    Ok(())
}

#[test]
fn an_error_stops_all_requests_for_30_minutes() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    let prices = folder.prices(&ninja);
    ninja.remove(OVERVIEW);
    let failed = headhunter(&prices, Game::Poe1, "Covens");
    assert!(matches!(
        failed,
        Err(NinjaPriceError::Transfer(TransferError::Status(404)))
    ));
    ninja.requests();

    ninja.set(OVERVIEW, POE1);
    ninja.wait(29);
    for game in [Game::Poe1, Game::Poe2] {
        let paused = headhunter(&prices, game, "Covens");
        assert!(matches!(paused, Err(NinjaPriceError::Paused)), "{game}");
    }
    assert_eq!(ninja.requests(), []);

    ninja.wait(1);
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    Ok(())
}

#[test]
fn new_prices_are_used_while_requests_are_stopped() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    let prices = folder.prices(&ninja);
    headhunter(&prices, Game::Poe1, "Covens")?;
    ninja.remove("/economy/leagues");
    assert!(headhunter(&prices, Game::Poe2, "Covens").is_err());
    ninja.wait(29);
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    Ok(())
}

#[test]
fn an_answer_that_is_not_an_overview_is_an_error_and_is_not_kept() {
    let (ninja, folder) = (ninja(), Folder::new());
    ninja.set(OVERVIEW, "<html>");
    let prices = folder.prices(&ninja);
    let failed = headhunter(&prices, Game::Poe1, "Covens");
    assert!(matches!(failed, Err(NinjaPriceError::Format(_))));
    let again = headhunter(&prices, Game::Poe1, "Covens");
    assert!(matches!(again, Err(NinjaPriceError::Paused)));
}

#[test]
fn a_league_that_poe_ninja_does_not_have_has_no_price() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    let prices = folder.prices(&ninja);
    assert_eq!(headhunter(&prices, Game::Poe1, "My League (PL1)")?, None);
    assert_eq!(ninja.requests(), [request(LEAGUES_URL, None)]);
    // The answer was no error, so the next request is allowed.
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    Ok(())
}

#[test]
fn a_league_name_is_encoded_in_the_request() -> TestResult {
    let url = "?league=Hardcore%20Covens&type=UniqueAccessory";
    let ninja = FakeNinja::new(&[("/economy/leagues", LEAGUES), (url, POE1)]);
    let folder = Folder::new();
    let amount = headhunter(&folder.prices(&ninja), Game::Poe1, "Hardcore Covens")?;
    assert_eq!(amount, Some(62.0));
    Ok(())
}

#[test]
fn a_damaged_file_is_requested_again() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    headhunter(&folder.prices(&ninja), Game::Poe1, "Covens")?;
    let file = folder.0.join("poe-ninja/poe1/Covens/UniqueAccessory.json");
    assert!(file.is_file());
    std::fs::write(&file, "{")?;
    ninja.requests();
    assert_eq!(
        headhunter(&folder.prices(&ninja), Game::Poe1, "Covens")?,
        Some(62.0)
    );
    assert_eq!(ninja.requests(), [request(OVERVIEW_URL, None)]);
    Ok(())
}

#[test]
fn a_folder_that_cannot_be_written_causes_no_more_requests() -> TestResult {
    let (ninja, folder) = (ninja(), Folder::new());
    std::fs::write(&folder.0, "a file, not a folder")?;
    let prices = folder.prices(&ninja);
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    assert_eq!(headhunter(&prices, Game::Poe1, "Covens")?, Some(62.0));
    assert_eq!(ninja.requests().len(), 2);
    std::fs::remove_file(&folder.0)?;
    Ok(())
}

#[test]
fn the_page_of_a_league_has_the_name_that_poe_ninja_uses() {
    // The pairs are from the index state of poe.ninja.
    for (name, page) in [
        ("Covens", "covens"),
        ("Hardcore Covens", "covenshc"),
        ("Conquerors of Wraeclast", "conquerorsofwraeclast"),
        ("HC Conquerors of Wraeclast", "conquerorsofwraeclasthc"),
        ("Standard", "standard"),
        ("Hardcore", "hardcore"),
    ] {
        let league = League {
            id: name.to_owned(),
            name: name.to_owned(),
        };
        assert_eq!(league.page_name(), page);
    }
}

#[test]
fn an_answer_without_new_data_has_no_body() -> TestResult {
    let answer = |status, body: &'static str| {
        source::ninja_answer(Answer {
            status,
            headers: vec![("ETag".to_owned(), "W/one".to_owned())],
            body: Box::new(body.as_bytes()),
        })
    };
    let current = answer(304, "")?;
    assert_eq!((current.status, current.body.as_str()), (304, ""));
    assert_eq!(current.etag.as_deref(), Some("W/one"));
    assert_eq!(answer(200, "[]")?.body, "[]");
    assert!(answer(200, "").is_err());
    Ok(())
}
