//! `node_power`, `gem_ranking`, `anoint_ranking`, and `compare`, and how an analysis stops when
//! the build changes.

use std::time::{Duration, Instant};

use pob_build::{BuildError, CancelToken};
use pob_core::codec::encode_share_code;
use pob_session::edit::ConfigValue;
use pob_session::edit::build_edits::GroupRef;
use pob_session::{BuildSession, SessionError, SessionKind};

use super::{Fixture, POE1_XML, TestResult, no_tables};
use crate::tools::analysis::anoint_ranking::{AnointRankingParams, AnointStat};
use crate::tools::analysis::compare::{CompareParams, OtherBuild};
use crate::tools::analysis::gem_ranking::{GemRankingParams, GemStat};
use crate::tools::analysis::node_power::NodePowerParams;
use crate::tools::sessions::BuildSource;
use crate::tools::{ToolError, ToolResult};

/// [`POE1_XML`] without the Brute notable.
fn without_brute() -> String {
    POE1_XML.replace("nodes=\"1,2\"", "nodes=\"1\"")
}

/// A fixture with the game data and a window with [`POE1_XML`], and the ID of the window.
fn calculated_window(label: &str) -> Result<(Fixture, String), Box<dyn std::error::Error>> {
    let fixture = Fixture::new(label)?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    Ok((fixture, window))
}

fn session(fixture: &Fixture, id: &str) -> Result<BuildSession, Box<dyn std::error::Error>> {
    Ok(fixture.sessions.get(&id.parse()?).ok_or("no session")?)
}

/// Waits until `cancel` cancels, at most 5 seconds.
fn wait_for(cancel: &CancelToken) -> ToolResult<()> {
    let start = Instant::now();
    while !cancel.is_canceled() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    if cancel.is_canceled() {
        Err(SessionError::from(BuildError::Canceled).into())
    } else {
        Ok(())
    }
}

#[test]
fn node_power_lists_the_cost_of_each_allocated_node() -> TestResult {
    let (fixture, window) = calculated_window("mcp_node_power")?;
    let read = fixture.tools.get_summary(&window)?;
    let power = fixture.tools.node_power(&NodePowerParams {
        session: window.clone(),
        stat: "Life".to_owned(),
        top_n: None,
    })?;
    assert_eq!(
        (power.generation, power.revision),
        (read.generation, read.revision)
    );
    let brute = power
        .data
        .allocated
        .iter()
        .find(|row| row.name == "Brute")
        .ok_or("no Brute row")?;
    assert!(brute.power < 0.0, "removing Brute costs life");
    assert_ne!(brute.stats, Vec::<String>::new());
    assert!(power.data.unallocated.iter().all(|row| row.power > 0.0));

    let one = fixture.tools.node_power(&NodePowerParams {
        session: window,
        stat: "Offense/Defense".to_owned(),
        top_n: Some(1),
    })?;
    assert!(one.data.allocated.len() <= 1);
    assert!(one.data.allocated.iter().all(|row| row.defense.is_some()));
    Ok(())
}

#[test]
fn gem_ranking_needs_the_label_of_the_group_and_the_game_data() -> TestResult {
    let fixture = Fixture::new("mcp_gem_ranking")?;
    let window = fixture.open_window_build()?;
    let params = |label: &str| GemRankingParams {
        session: window.clone(),
        group: GroupRef {
            index: 1,
            label: label.to_owned(),
        },
        stat: None,
    };
    assert!(fixture.tools.gem_ranking(&params("Main")).is_err());

    fixture.load_poe1_data(no_tables())?;
    let ranking = fixture.tools.gem_ranking(&params("Main"))?;
    assert!(matches!(ranking.data.stat, GemStat::CombinedDps));
    let wrong = fixture.tools.gem_ranking(&params("Other"));
    assert!(wrong.is_err_and(|error| error.to_string().contains("is `Main`")));
    Ok(())
}

#[test]
fn gem_ranking_ranks_aura_group_supports_against_the_main_skill() -> TestResult {
    let fixture = Fixture::new("mcp_gem_ranking_aura")?;
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    fixture.sessions.load_game_data(&Ok(data_dir));
    let (id, session) = fixture
        .sessions
        .open(SessionKind::Window, pob_core::Game::Poe1);
    session.import_build(
        r#"<PathOfBuilding>
            <Build level="90" className="Witch" mainSocketGroup="1"/>
            <Tree activeSpec="1"><Spec treeVersion="3_30" classId="3" nodes="54447"/></Tree>
            <Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true" includeInFullDPS="true" label="Main">
                    <Gem nameSpec="Arc" level="20" quality="0" enabled="true" count="1"/>
                </Skill>
                <Skill enabled="true" includeInFullDPS="false" label="Aura">
                    <Gem nameSpec="Wrath" level="20" quality="0" enabled="true" count="1"/>
                </Skill>
            </SkillSet></Skills>
        </PathOfBuilding>"#,
    )?;

    let ranking = fixture.tools.gem_ranking(&GemRankingParams {
        session: id.to_string(),
        group: GroupRef {
            index: 2,
            label: "Aura".to_owned(),
        },
        stat: None,
    })?;
    let empower = ranking
        .data
        .gems
        .iter()
        .find(|gem| gem.name == "Empower")
        .ok_or("Empower is not ranked for Wrath")?;
    assert!(
        empower.change.is_some_and(|change| change > 0.0),
        "expected positive Empower change on Wrath group, got {empower:?}"
    );
    Ok(())
}

#[test]
fn anoint_ranking_ranks_the_notables_that_the_build_does_not_allocate() -> TestResult {
    let (fixture, window) = calculated_window("mcp_anoint_ranking")?;
    session(&fixture, &window)?.toggle_passive_node(2, 0)?;
    let ranking = fixture.tools.anoint_ranking(&AnointRankingParams {
        session: window,
        stat: AnointStat::Life,
        top_n: Some(1),
    })?;
    let ranked: Vec<_> = ranking
        .data
        .notables
        .iter()
        .map(|notable| (notable.node_id, notable.name.as_str(), notable.change > 0.0))
        .collect();
    assert_eq!(ranked, [(2, "Brute", true)]);
    assert!(!ranking.data.truncated);
    assert!(ranking.data.value > 0.0);
    Ok(())
}

#[test]
fn compare_lists_the_stats_that_differ_from_a_session_or_a_code() -> TestResult {
    let (fixture, window) = calculated_window("mcp_compare")?;
    let other = fixture
        .tools
        .open_session(&BuildSource::Xml(without_brute()))?
        .session;
    let compare = |with| {
        fixture.tools.compare(&CompareParams {
            session: window.clone(),
            with,
        })
    };

    let by_session = compare(OtherBuild::Session(other))?;
    let life = by_session
        .data
        .stats
        .iter()
        .find(|stat| stat.stat == "Life")
        .ok_or("Life does not differ")?;
    assert!(
        life.change
            .as_deref()
            .is_some_and(|change| change.starts_with('-'))
    );
    assert_eq!(life.other_is_better, Some(false));

    let by_code = compare(OtherBuild::Code(encode_share_code(&without_brute())?))?;
    let stats = |read: &crate::tools::SessionRead<crate::tools::Comparison>| {
        read.data
            .stats
            .iter()
            .map(|stat| (stat.stat.clone(), stat.change.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(stats(&by_code), stats(&by_session));
    let compared = session(&fixture, &window)?.compare_view()?;
    assert_eq!(compared.rows, [] as [pob_build::ComparedBuildRow; 0]);

    let xml = compare(OtherBuild::Code(without_brute()));
    assert!(xml.is_err_and(|error| error.to_string().contains("not a valid share code")));
    let link = compare(OtherBuild::Code("https://pobb.in/abc".to_owned()));
    assert!(link.is_err_and(|error| error.to_string().contains("doesn't fetch links")));
    Ok(())
}

#[test]
fn an_analysis_starts_again_when_the_build_changes() -> TestResult {
    let (fixture, window) = calculated_window("mcp_analysis_restart")?;
    let build = session(&fixture, &window)?;
    let first = build.revision()?;
    let attempts = std::cell::Cell::new(0);
    let read = fixture.tools.analyze(&window, |session, cancel| {
        attempts.set(attempts.get() + 1);
        if attempts.get() == 1 {
            session.set_config_input(
                "usePowerCharges".to_owned(),
                ConfigValue::Bool { value: false },
            )?;
            wait_for(cancel)?;
        }
        Ok(())
    })?;
    assert_eq!(attempts.get(), 2);
    assert!(
        read.revision > first.revision,
        "the answer is of the new build"
    );
    Ok(())
}

#[test]
fn an_analysis_stops_when_its_session_closes() -> TestResult {
    let fixture = Fixture::new("mcp_analysis_close")?;
    let (id, _) = fixture
        .sessions
        .open(SessionKind::Windowless, pob_core::Game::Poe1);
    let result = fixture.tools.analyze(&id.to_string(), |_, cancel| {
        assert!(fixture.sessions.close(&id));
        wait_for(cancel)
    });
    assert!(matches!(result, Err(ToolError::UnknownSession(closed)) if closed == id));
    Ok(())
}
