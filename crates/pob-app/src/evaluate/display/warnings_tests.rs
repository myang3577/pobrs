//! Tests for the warnings of the items, gems, Aspects, and ascendancy points of the sidebar.

use pob_core::calc_mode::{GemGroupCount, LineageLimit};
use pob_core::{CalcWarnings, Game};

use super::sidebar_view;
use crate::{AllocationCounts, UnifiedCalcOutput};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn warnings(
    game: Game,
    calc: CalcWarnings,
    points: &AllocationCounts,
) -> Result<Vec<String>, serde_json::Error> {
    let output = UnifiedCalcOutput {
        calc_warnings: calc,
        ..UnifiedCalcOutput::empty(game)
    };
    Ok(sidebar_view(&pob_fixtures::display(game)?, &output, points).warnings)
}

#[test]
fn item_warnings_use_the_texts_of_upstream() -> TestResult {
    let poe1 = CalcWarnings {
        jewel_limit: vec!["Historic".to_owned()],
        socket_limit: vec!["Helmet".to_owned()],
        missing_anoint: vec!["Amulet".to_owned(), "Belt (2 missing)".to_owned()],
        aspects: true,
        ..CalcWarnings::default()
    };
    // `PoE` 1 `Build.lua:2513-2549`: the Aspects come before the items.
    assert_eq!(
        warnings(Game::Poe1, poe1, &AllocationCounts::default())?,
        [
            "You have more than one Aspect skill active",
            "You are exceeding jewel limit with the jewel Historic",
            "You have too many gems in your Helmet slot",
            "You have eligible items missing an anoint: Amulet, Belt (2 missing)",
        ]
    );
    let poe2 = CalcWarnings {
        augment_limit: vec!["Ancient A, Ancient B".to_owned()],
        socket_limit: vec!["Bolt".to_owned()],
        lineage_limit: vec![LineageLimit {
            gem: "Aid".to_owned(),
            max: 1,
            groups: vec!["A".to_owned(), "B".to_owned()],
        }],
        gem_groups: Some(GemGroupCount { max: 9, used: 10 }),
        ..CalcWarnings::default()
    };
    // `PoE` 2 `Build.lua:2507-2533`.
    assert_eq!(
        warnings(Game::Poe2, poe2, &AllocationCounts::default())?,
        [
            "You are exceeding augment limit with: Ancient A, Ancient B",
            "You have too many gems in your Bolt socket group",
            "You have too many Aid lineage support gems allocated. Max allowed is 1. \
             Locations: A, B",
            "You have too many gem groups allocated. Max allowed is 9. You have 10 \
             non-item/non-granted gem groups allocated.",
        ]
    );
    Ok(())
}

#[test]
fn ascendancy_points_over_the_budget_warn() -> TestResult {
    let points = AllocationCounts {
        ascendancy: 9,
        secondary_ascendancy: 9,
        max_ascendancy: 8,
        ..AllocationCounts::default()
    };
    // `Build.lua:1092-1094`.
    assert_eq!(
        warnings(Game::Poe1, CalcWarnings::default(), &points)?,
        [
            "You have too many ascendancy points allocated",
            "You have too many secondary ascendancy points allocated",
        ]
    );
    let within = AllocationCounts {
        ascendancy: 8,
        max_ascendancy: 8,
        ..AllocationCounts::default()
    };
    assert_eq!(
        warnings(Game::Poe2, CalcWarnings::default(), &within)?,
        [] as [String; 0]
    );
    Ok(())
}
