//! The reads of a session: summary, stats, breakdown, tree, items, skills, config, and export.

use pob_core::Game;
use pob_session::SessionKind;

use super::{Fixture, TestResult, no_tables};
use crate::tools::ToolError;
use crate::tools::build::StatValue;

#[test]
fn each_read_returns_the_version_of_the_build() -> TestResult {
    let fixture = Fixture::new("mcp_read_version")?;
    let window = fixture.open_window_build()?;
    let session = fixture.sessions.get(&window.parse()?).ok_or("missing")?;
    let version = session.revision()?;

    let summary = fixture.tools.get_summary(&window)?;
    assert_eq!(summary.session, window);
    assert_eq!(
        (summary.generation, summary.revision),
        (version.generation, version.revision)
    );
    let items = fixture.tools.get_items(&window)?;
    assert_eq!(
        (items.generation, items.revision),
        (summary.generation, summary.revision)
    );

    session.set_config_input(
        "usePowerCharges".to_owned(),
        pob_session::edit::ConfigValue::Bool { value: false },
    )?;
    let config = fixture.tools.get_config(&window)?;
    assert!(
        config.revision > summary.revision,
        "an edit changes the revision"
    );
    Ok(())
}

#[test]
fn the_summary_and_stats_need_the_game_data_to_calculate() -> TestResult {
    let fixture = Fixture::new("mcp_summary_without_data")?;
    let window = fixture.open_window_build()?;
    let summary = fixture.tools.get_summary(&window)?.data;
    assert!(!summary.calculated);
    assert_eq!(summary.main_skill.as_deref(), Some("Main"));
    assert!(matches!(
        fixture.tools.get_stats(&window, None),
        Err(ToolError::NoGameData(Game::Poe1))
    ));
    assert!(matches!(
        fixture.tools.get_tree(&window),
        Err(ToolError::NoGameData(Game::Poe1))
    ));
    Ok(())
}

#[test]
fn the_summary_shows_the_sidebar_and_the_stats_filter_by_name() -> TestResult {
    let fixture = Fixture::new("mcp_stats")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;

    let summary = fixture.tools.get_summary(&window)?.data;
    assert!(summary.calculated);
    assert_eq!(summary.class.as_deref(), Some("Marauder"));
    assert_eq!(summary.level, 30);
    let life = summary
        .stats
        .iter()
        .find(|stat| stat.key == "Life")
        .ok_or("no Life row")?;
    assert_eq!(life.breakdown.as_deref(), Some("Life"));

    let stats = fixture.tools.get_stats(&window, Some("LIFE"))?.data;
    assert!(stats.stats.contains_key("Life"));
    assert!(
        stats
            .stats
            .keys()
            .all(|name| name.to_lowercase().contains("life"))
    );
    let all = fixture.tools.get_stats(&window, None)?.data;
    assert!(all.stats.len() > stats.stats.len());
    assert_eq!(
        StatValue::from(f64::INFINITY),
        StatValue::NotFinite("Infinity".to_owned())
    );
    Ok(())
}

#[test]
fn a_breakdown_lists_the_parts_of_a_stat() -> TestResult {
    let fixture = Fixture::new("mcp_breakdown")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;

    let breakdown = fixture.tools.get_breakdown(&window, "Life")?.data;
    assert_eq!(breakdown.stat, "Life");
    assert!(!breakdown.parts.is_empty());
    let error = fixture
        .tools
        .get_breakdown(&window, "NoSuchStat")
        .err()
        .ok_or("a breakdown of an unknown stat")?;
    assert!(
        error
            .to_string()
            .contains("no breakdown is available for `NoSuchStat`"),
        "{error}"
    );
    Ok(())
}

#[test]
fn the_tree_names_the_allocated_nodes() -> TestResult {
    let fixture = Fixture::new("mcp_tree")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;

    let tree = fixture.tools.get_tree(&window)?.data;
    assert_eq!(tree.active_spec, 1);
    let names: Vec<_> = tree.nodes.iter().map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["Start", "Brute"]);
    let brute = &tree.nodes[1];
    assert_eq!((brute.id, brute.kind.as_str()), (2, "notable"));
    assert_eq!(brute.stats, ["+10 to Strength"]);
    Ok(())
}

#[test]
fn items_skills_and_config_come_from_the_build() -> TestResult {
    let fixture = Fixture::new("mcp_items")?;
    let window = fixture.open_window_build()?;

    let items = fixture.tools.get_items(&window)?.data;
    let ring = items.items.first().ok_or("no item")?;
    assert_eq!(ring.slot.as_deref(), Some("Ring 1"));
    assert!(ring.text.contains("Steel Ring") && ring.text.contains("+10 to Strength"));
    assert_eq!(items.equipped.len(), 1);
    assert_eq!(items.equipped[0].item_id, ring.id);

    let skills = fixture.tools.get_skills(&window)?.data;
    assert_eq!(skills.main_group, 1);
    let group = skills.groups.first().ok_or("no group")?;
    assert_eq!((group.index, group.label.as_str()), (1, "Main"));
    let gem = group.gems.first().ok_or("no gem")?;
    assert_eq!(
        (gem.name.as_str(), gem.level, gem.quality),
        ("Cleave", Some(20), Some(5))
    );

    let config = fixture.tools.get_config(&window)?.data;
    let boss = config
        .options
        .iter()
        .find(|option| option.name == "enemyIsBoss")
        .ok_or("no enemyIsBoss")?;
    assert_eq!(boss.value, "Pinnacle");
    Ok(())
}

#[test]
fn an_export_opens_as_the_same_build() -> TestResult {
    let fixture = Fixture::new("mcp_export")?;
    let window = fixture.open_window_build()?;
    let exported = fixture.tools.export_build(&window)?.data;
    assert!(exported.xml.contains("Marauder"));

    let (_, copy) = fixture.sessions.open(SessionKind::Windowless, Game::Poe2);
    copy.import_build(&exported.share_code)?;
    let view = copy.build_view()?.ok_or("no view")?;
    assert_eq!((view.game, view.level), (Game::Poe1, 30));
    Ok(())
}

#[test]
fn a_read_of_an_unknown_session_is_an_error() -> TestResult {
    let fixture = Fixture::new("mcp_unknown_session")?;
    let error = fixture.tools.get_summary("w7").err().ok_or("read")?;
    assert!(matches!(error, ToolError::UnknownSession(_)));
    assert!(error.to_string().contains("list_sessions"), "{error}");
    assert!(matches!(
        fixture.tools.get_items("seven"),
        Err(ToolError::SessionId(_))
    ));
    Ok(())
}
