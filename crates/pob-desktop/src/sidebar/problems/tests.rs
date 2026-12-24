//! The problems of a build, from build views with set numbers.

use pob_build::{SidebarView, TreeVersionOption, TreeVersions};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{BuildView, SessionKind, Sessions};

use super::{Problem, ProblemFix, problems};
use crate::rail::Page;
use crate::sidebar::baseline::tests::row;
use crate::tabs::TabId;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A new build with the fixture data of both games.
fn new_build(game: Game) -> Result<BuildView, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("problems")?;
    let data = fixture.write_game_data(game, "data")?;
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data));
    let session = sessions.open(SessionKind::Window, game).1;
    Ok(session.new_build(game)?)
}

/// A new build with only the stats `stats` and no warnings.
fn build_with(game: Game, stats: &[(&str, f64)]) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = new_build(game)?;
    build.stats = stats
        .iter()
        .map(|(key, value)| ((*key).to_owned(), *value))
        .collect();
    build.sidebar = SidebarView::default();
    build.allocation_counts = None;
    build.sets.tree_versions = None;
    Ok(build)
}

fn texts(problems: &[Problem]) -> Vec<(&str, &str)> {
    problems
        .iter()
        .map(|problem| (problem.text.as_str(), problem.action.as_str()))
        .collect()
}

#[test]
fn a_problem_with_numbers_replaces_its_warning() -> TestResult {
    let mut build = build_with(
        Game::Poe2,
        &[
            ("Str", 22.),
            ("ReqStr", 54.),
            ("Dex", 100.),
            ("ReqDex", 90.),
            ("Spirit", 49.),
            ("SpiritUnreserved", -100.),
        ],
    )?;
    build.sidebar.warnings = [
        "You do not meet the Strength requirement of Gloom Corona, Saintly Crown",
        "Your unreserved Spirit is negative",
        "You have too many gem groups allocated. Max allowed is 9.",
        "You are exceeding jewel limit with the jewel Historic",
        "DPS exceeds in game limit",
    ]
    .map(str::to_owned)
    .to_vec();
    assert_eq!(
        texts(&problems(&build)),
        [
            (
                "Strength is 22, and you need 54 for Gloom Corona, Saintly Crown",
                "Open Gear"
            ),
            (
                "Spirit is 100 over the limit: 149 used, 49 available",
                "Open Skills"
            ),
            (
                "You have too many gem groups allocated. Max allowed is 9.",
                "Open Skills"
            ),
            (
                "You are exceeding jewel limit with the jewel Historic",
                "Open Gear"
            ),
            ("DPS exceeds in game limit", "Open Calcs"),
        ]
    );
    Ok(())
}

#[test]
fn the_resistances_below_the_cap_are_one_problem() -> TestResult {
    let resistances = |fire: f64, chaos: f64| {
        build_with(
            Game::Poe1,
            &[
                ("FireResist", fire),
                ("FireResistMax", 75.),
                ("ColdResist", 75.),
                ("ColdResistMax", 75.),
                ("ChaosResist", chaos),
                ("ChaosResistMax", 75.),
            ],
        )
    };
    assert_eq!(texts(&problems(&resistances(75., 75.)?)), []);
    assert_eq!(
        texts(&problems(&resistances(75., -60.)?)),
        [("Chaos resistance is -60%, and the cap is 75%", "Open Gear")]
    );
    let mut low = resistances(10., -60.)?;
    assert_eq!(
        texts(&problems(&low)),
        [(
            "2 resistances are below the cap: fire 10% of 75%, chaos -60% of 75%",
            "Open Gear"
        )]
    );
    // Chaos Inoculation makes the character immune, whatever the resistance is.
    low.sidebar.player = vec![vec![row("ChaosResist:Immune")]];
    assert_eq!(
        texts(&problems(&low)),
        [("Fire resistance is 10%, and the cap is 75%", "Open Gear")]
    );
    Ok(())
}

#[test]
fn the_passive_points_must_fit_the_level() -> TestResult {
    let mut build = new_build(Game::Poe1)?;
    build.stats.clear();
    build.sidebar = SidebarView::default();
    let mut counts = build.allocation_counts.ok_or("no counts")?;
    counts.max_points = 123;
    counts.max_ascendancy = 8;
    counts.ascendancy = 8;
    let mut shown = |used: usize, needed: u32, act: Option<u32>, level: u32| {
        counts.budget_points = used;
        counts.progress.required_level = needed;
        counts.progress.act = act;
        build.level = level;
        build.allocation_counts = Some(counts);
        problems(&build)
            .into_iter()
            .map(|problem| problem.text)
            .collect::<Vec<_>>()
    };
    assert!(shown(121, 98, None, 98).is_empty(), "each point is used");
    assert_eq!(shown(119, 96, None, 98), ["2 passive points are not used"]);
    assert_eq!(
        shown(121, 98, None, 97),
        ["The passive points need level 98, and the character is level 97"]
    );
    assert_eq!(
        shown(124, 100, None, 98),
        ["1 passive point is too many: 124 used, 123 available"]
    );
    assert_eq!(
        shown(10, 11, Some(1), 12),
        ["At least 1 passive point is not used"]
    );
    counts.ascendancy = 6;
    counts.budget_points = 121;
    counts.progress.required_level = 98;
    counts.progress.act = None;
    build.level = 98;
    build.allocation_counts = Some(counts);
    assert_eq!(
        texts(&problems(&build)),
        [("2 ascendancy points are not used", "Open Tree")]
    );
    Ok(())
}

#[test]
fn an_old_tree_offers_the_update() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    let option = |version: &str, label: &str| TreeVersionOption {
        version: version.to_owned(),
        label: label.to_owned(),
    };
    build.sets.tree_versions = Some(TreeVersions {
        options: vec![option("3_30", "3.30"), option("3_29", "3.29")],
        active: "3_29".to_owned(),
        target: "3_30".to_owned(),
        convert_target: "3_30".to_owned(),
    });
    let problems = problems(&build);
    assert_eq!(
        texts(&problems),
        [(
            "The tree is version 3.29, and the game is at 3.30",
            "Update to 3.30"
        )]
    );
    assert!(matches!(problems[0].fix, ProblemFix::UpdateTree));
    Ok(())
}

#[test]
fn a_problem_button_goes_to_a_page() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    build.sidebar.warnings = vec!["You have too many ascendancy points allocated".to_owned()];
    let problems = problems(&build);
    assert_eq!(problems[0].fix, ProblemFix::Open(Page::Tab(TabId::Tree)));
    Ok(())
}
