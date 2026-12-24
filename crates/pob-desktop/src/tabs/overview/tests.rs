//! The facts of the Overview page, from build views with set numbers.

use gpui::px;
use pob_build::{SidebarRow, SidebarView, TreeVersionOption, TreeVersions};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{BuildView, SessionKind, Sessions};

use super::damage::Damage;
use super::defenses::Defenses;
use super::layout::column_count;
use super::main_skill::MainSkill;
use super::problems::{Problem, problems};
use super::survival::Survival;
use super::{OverviewEvent, listed};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::sidebar::test_row;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SKILLS_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Weapon 1" mainActiveSkill="1"><Gem nameSpec="Fireball" skillId="Fireball" level="21" quality="23" enabled="true"/><Gem nameSpec="Added Fire Damage" skillId="SupportAddedFireDamage" level="20" quality="0" enabled="true"/></Skill></SkillSet></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items></PathOfBuilding>"#;

/// The view of the build `xml`, or of a new build, with the fixture data of both games.
fn build(game: Game, xml: Option<&str>) -> Result<BuildView, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("overview_facts")?;
    let data = fixture.write_game_data(game, "data")?;
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data));
    let session = sessions.open(SessionKind::Window, game).1;
    let Some(xml) = xml else {
        return Ok(session.new_build(game)?);
    };
    let _ = session.import_build(xml)?;
    Ok(session.build_view()?.ok_or("no build")?)
}

/// A new build with only the stats `stats` and no warnings.
fn build_with(game: Game, stats: &[(&str, f64)]) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = build(game, None)?;
    build.stats = stats
        .iter()
        .map(|(key, value)| ((*key).to_owned(), *value))
        .collect();
    build.sidebar = SidebarView::default();
    build.allocation_counts = None;
    build.sets.tree_versions = None;
    Ok(build)
}

fn row(key: &str, label: &str, text: &str) -> SidebarRow {
    SidebarRow {
        label: label.to_owned(),
        text: text.to_owned(),
        ..test_row(key)
    }
}

fn texts(problems: &[Problem]) -> Vec<(&str, &str)> {
    problems
        .iter()
        .map(|problem| (problem.text.as_str(), problem.action.as_str()))
        .collect()
}

fn bars(damage: &Damage) -> Vec<(&str, f32)> {
    damage
        .parts
        .iter()
        .map(|part| (part.label.as_str(), part.share))
        .collect()
}

#[test]
fn the_combined_dps_has_a_bar_for_each_part_and_the_totals_of_parts_have_none() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    build.sidebar.player = vec![vec![
        row("AverageDamage", "Average Damage", "2,000"),
        row("Speed", "Attack Rate", "2"),
        row("HitChance", "Hit Chance", "100%"),
        row("TotalDPS", "Hit DPS", "4,000"),
        row("BleedDPS", "Bleed DPS", "1,000"),
        row("WithBleedDPS", "Total DPS inc. Bleed", "5,000"),
        row("CullingDPS", "Culling DPS", "500"),
        row("CombinedDPS", "Combined DPS", "5,500"),
    ]];
    let damage = Damage::of(&build).ok_or("no damage")?;
    assert_eq!(
        (damage.main.label.as_str(), damage.main.text.as_str()),
        ("Combined DPS", "5,500")
    );
    assert_eq!(
        bars(&damage),
        [("Hit DPS", 1.), ("Bleed DPS", 0.25), ("Culling DPS", 0.125)]
    );
    let figures: Vec<_> = damage.figures.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(figures, ["Average Damage", "Attack Rate"]);
    Ok(())
}

#[test]
fn full_dps_has_a_bar_for_each_skill_and_counts_the_skills_that_do_not_fit() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    let mut rows = vec![
        row("TotalDPS", "Hit DPS", "10"),
        row("FullDPS", "Full DPS", "80"),
    ];
    rows.extend((0..8).map(|n| row(&format!("SkillDPS:{n}"), &format!("Skill {n}"), "10")));
    build.sidebar.player = vec![rows];
    let damage = Damage::of(&build).ok_or("no damage")?;
    assert_eq!(damage.main.text, "80");
    assert_eq!((damage.parts.len(), damage.hidden_parts), (6, 2));
    assert_eq!(damage.parts[0].label, "Skill 0");
    Ok(())
}

#[test]
fn the_damage_of_a_minion_shows_before_the_damage_of_the_player() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    assert_eq!(Damage::of(&build), None, "a build without damage");
    build.sidebar.player = vec![vec![row("TotalDPS", "Hit DPS", "10")]];
    build.sidebar.minion = Some(vec![vec![row("Minion.TotalDPS", "Hit DPS", "900")]]);
    let damage = Damage::of(&build).ok_or("no damage")?;
    assert_eq!((damage.main.text.as_str(), damage.is_minion), ("900", true));
    assert_eq!(damage.parts, [], "one number has no parts");
    Ok(())
}

#[test]
fn the_weakest_damage_types_come_first_in_a_sentence() -> TestResult {
    let hits = |physical: f64, fire: f64, chaos: f64| {
        let build = build_with(
            Game::Poe2,
            &[
                ("PhysicalMaximumHitTaken", physical),
                ("FireMaximumHitTaken", fire),
                ("ColdMaximumHitTaken", 3000.),
                ("LightningMaximumHitTaken", 3000.),
                ("ChaosMaximumHitTaken", chaos),
                ("Life", 1500.),
                ("Ward", 200.),
                ("Mana", 700.),
            ],
        )?;
        Survival::of(&build).ok_or("no survival".into())
    };
    let sentence = |survival: Result<Survival, Box<dyn std::error::Error>>| {
        survival.map(|s| (s.weakest, s.meaning.unwrap_or_default()))
    };
    assert_eq!(
        sentence(hits(1200., 3000., f64::INFINITY))?,
        (
            "Physical is the weak point.".to_owned(),
            "A physical hit of more than 1,200 kills you.".to_owned()
        )
    );
    assert_eq!(
        sentence(hits(1200., 1200.2, 5000.))?.0,
        "Physical and fire are the weak points."
    );
    assert_eq!(
        sentence(hits(3000., 3000., 3000.))?.0,
        "No damage type is weaker than the others."
    );
    let survival = hits(1200., 3000., f64::INFINITY)?;
    let chaos = survival.hits.last().ok_or("no chaos")?;
    assert_eq!(chaos.text, "No limit");
    let pools: Vec<_> = survival.pools.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(pools, ["Life", "Runic Ward"], "mana takes no damage");
    Ok(())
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
                "Open gear"
            ),
            (
                "Spirit is 100 over the limit: 149 used, 49 available",
                "Open skills"
            ),
            (
                "You have too many gem groups allocated. Max allowed is 9.",
                "Open skills"
            ),
            (
                "You are exceeding jewel limit with the jewel Historic",
                "Open gear"
            ),
            ("DPS exceeds in game limit", "Open calcs"),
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
        [("Chaos resistance is -60%, and the cap is 75%", "Open gear")]
    );
    let mut low = resistances(10., -60.)?;
    assert_eq!(
        texts(&problems(&low)),
        [(
            "2 resistances are below the cap: fire 10% of 75%, chaos -60% of 75%",
            "Open gear"
        )]
    );
    assert!(Defenses::of(&low).resistances.iter().any(|r| r.is_low));
    // Chaos Inoculation makes the character immune, whatever the resistance is.
    low.sidebar.player = vec![vec![row("ChaosResist:Immune", "Chaos Resistance", "-60%")]];
    assert_eq!(
        texts(&problems(&low)),
        [("Fire resistance is 10%, and the cap is 75%", "Open gear")]
    );
    let chaos = Defenses::of(&low).resistances.pop().ok_or("no chaos")?;
    assert_eq!((chaos.text.as_str(), chaos.is_low), ("Immune", false));
    assert_eq!(chaos.detail, "");
    Ok(())
}

#[test]
fn the_passive_points_must_fit_the_level() -> TestResult {
    let mut build = build(Game::Poe1, None)?;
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
        [("2 ascendancy points are not used", "Open tree")]
    );
    Ok(())
}

#[test]
fn an_old_tree_offers_the_conversion() -> TestResult {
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
            "Convert to 3.30"
        )]
    );
    assert!(matches!(problems[0].fix, OverviewEvent::ConvertTree));
    Ok(())
}

#[test]
fn the_main_skill_has_its_gem_and_supports() -> TestResult {
    let mut build = build(Game::Poe1, Some(SKILLS_XML))?;
    // The fixture data has no gems, so it does not know the support.
    build.skills[0].gems[1].is_support = true;
    let skill = MainSkill::of(&build).ok_or("no skill")?;
    assert_eq!(skill.name, "Fireball");
    assert_eq!(skill.detail(), "Level 21, quality 23, in Weapon 1");
    let supports: Vec<_> = skill.supports.iter().map(|gem| gem.name.as_str()).collect();
    assert_eq!(supports, ["Added Fire Damage"]);
    Ok(())
}

#[test]
fn a_problem_button_goes_to_a_page() -> TestResult {
    let mut build = build_with(Game::Poe1, &[])?;
    build.sidebar.warnings = vec!["You have too many ascendancy points allocated".to_owned()];
    let problems = problems(&build);
    assert!(matches!(
        &problems[0].fix,
        OverviewEvent::Open(SwitcherTarget::Page(page)) if page.label() == "Tree"
    ));
    Ok(())
}

#[test]
fn the_page_has_two_columns_at_the_usual_width() {
    for (width, columns) in [(500., 1), (860., 2), (1020., 2), (1700., 3)] {
        assert_eq!(column_count(px(width)), columns, "{width}");
    }
}

#[test]
fn a_list_reads_as_a_sentence() {
    assert_eq!(listed(&["fire"]), "fire");
    assert_eq!(listed(&["fire", "cold", "chaos"]), "fire, cold and chaos");
}
