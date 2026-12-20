//! What a window shows of agents: its session ID and build name in the title, and the last agent
//! change in its header until the next change. A user edit tells the sessions too. The header
//! layout tests check where the label goes.

use gpui::{TestAppContext, VisualTestContext};
use pob_session::edit::build_edits::BuildEdit;
use pob_session::{ChangeSource, SessionChange, Sessions};

use crate::agents::{AgentWindow, notify_agent_change, open_agent_window};
use crate::support::{init_app, new_fixture, write_both_games};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const STATUS_LINE: &str = "header-agent-activity";

#[gpui::test]
fn a_window_names_its_session_and_shows_the_last_agent_change(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("agent_activity") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), cx);
    let result = show_agent_activity(&sessions, cx);
    assert!(result.is_ok(), "{result:?}");
}

/// Whether the window draws the status line of agents.
fn shows_status_line(visual: &mut VisualTestContext) -> Result<bool, Box<dyn std::error::Error>> {
    visual.refresh()?;
    Ok(visual.debug_bounds(STATUS_LINE).is_some())
}

fn show_agent_activity(sessions: &Sessions, cx: &mut TestAppContext) -> TestResult {
    let AgentWindow {
        controller,
        visual,
        session,
    } = open_agent_window(sessions, cx)?;
    assert_eq!(
        visual.window_title().as_deref(),
        Some("New Marauder build · w1")
    );
    assert!(!shows_status_line(visual)?, "no agent changed the build");

    session.save_build("Agent Build")?;
    notify_agent_change(&session, "save_build");
    visual.run_until_parked();
    assert_eq!(visual.window_title().as_deref(), Some("Agent Build · w1"));
    let expected = session.revision()?;
    session.apply_edits(&[BuildEdit::SetLevel { level: 42 }], expected)?;
    notify_agent_change(&session, "Level 42");
    visual.run_until_parked();
    assert_eq!(visual.window_title().as_deref(), Some("• Agent Build · w1"));
    let activity = controller.read_with(visual, |controller, _| {
        controller.agent_activity().map(str::to_owned)
    });
    assert_eq!(activity.as_deref(), Some("Level 42"));
    assert!(shows_status_line(visual)?);

    let changes = sessions.changes();
    controller.update(visual, |controller, cx| {
        controller.run_edit(|session| session.update_notes("User notes".to_owned()), cx);
    });
    visual.run_until_parked();
    assert_eq!(
        changes.try_recv()?,
        SessionChange::Build {
            id: session.id(),
            source: ChangeSource::User,
        }
    );
    let activity = controller.read_with(visual, |controller, _| {
        controller.agent_activity().map(str::to_owned)
    });
    assert_eq!(activity, None, "a user edit ends the status line");
    assert!(!shows_status_line(visual)?);
    Ok(())
}
