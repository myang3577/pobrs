//! Agent activity in a window: window title names the session, each agent change shows a short
//! per-window toast whose View button opens the agent popover, which lists agent edits
//! newest-first with their label, time, and sidebar stat changes.

use gpui::{Modifiers, TestAppContext};
use pob_desktop::header::{AgentPanel, HeaderPopover};
use pob_session::edit::build_edits::BuildEdit;
use pob_session::{ChangeSource, SessionChange, Sessions};
use rubigo::Toasts;

use super::agents::{AgentWindow, notify_agent_change, open_agent_window};
use crate::support::app::{init_app, new_fixture, offline, write_both_games};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[gpui::test]
fn agent_changes_show_a_toast_and_appear_in_the_agent_popover(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("agent_activity") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let result = check_agent_activity(&sessions, cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_agent_activity(sessions: &Sessions, cx: &mut TestAppContext) -> TestResult {
    let AgentWindow {
        app,
        controller,
        visual,
        session,
    } = open_agent_window(sessions, cx)?;
    assert_eq!(
        visual.window_title().as_deref(),
        Some("New Marauder build · w1")
    );
    assert!(controller.read_with(visual, |c, _| c.agent_activity().is_empty()));

    session.save_build("Agent Build")?;
    notify_agent_change(&session, "save_build", Vec::new());
    visual.run_until_parked();
    assert_eq!(visual.window_title().as_deref(), Some("Agent Build · w1"));

    let expected = session.revision()?;
    let applied = session.apply_edits(&[BuildEdit::SetLevel { level: 42 }], expected)?;
    assert!(
        !applied.changes.is_empty(),
        "level edit produces sidebar stat changes"
    );
    notify_agent_change(&session, "Level 42", applied.changes);
    visual.run_until_parked();
    assert_eq!(visual.window_title().as_deref(), Some("• Agent Build · w1"));

    // Toast shows the latest agent change and replaces the earlier one.
    let window_id = visual.update(|window, _| window.window_handle().window_id());
    let messages = visual.update(|_, cx| Toasts::messages(window_id, cx));
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].as_ref(), "Agent: Level 42");

    // Clicking View on the toast opens the agent popover and dismisses the toast.
    visual.refresh()?;
    let view_btn = visual
        .debug_bounds("toast-action-2")
        .ok_or("toast View button should be rendered")?;
    visual.simulate_click(view_btn.center(), Modifiers::none());
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, cx| app.header().read(cx).popover()),
        Some(HeaderPopover::Agent)
    );
    assert!(
        visual
            .update(|_, cx| Toasts::messages(window_id, cx))
            .is_empty(),
        "View dismisses the toast"
    );

    // The popover lists newest first with label, time, and stat changes.
    let entries = controller.read_with(visual, |c, _| c.agent_activity().to_vec());
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].label, "Level 42");
    assert_ne!(entries[0].time, "");
    assert_ne!(entries[0].changes, [] as [pob_build::PreviewStatDelta; 0]);
    assert_eq!(entries[1].label, "save_build");
    assert_eq!(entries[1].changes, [] as [pob_build::PreviewStatDelta; 0]);

    visual.refresh()?;
    assert!(visual.debug_bounds("agent-session-id").is_some());
    assert!(visual.debug_bounds("agent-activity-0").is_some());
    assert!(visual.debug_bounds("agent-activity-deltas-0").is_some());
    assert!(visual.debug_bounds("agent-activity-1").is_some());

    // Copy buttons put Claude Code and Cursor setup lines on the clipboard.
    let claude_copy = visual
        .debug_bounds("agent-copy-claude")
        .ok_or("Claude Code copy button")?;
    visual.simulate_click(claude_copy.center(), Modifiers::none());
    visual.run_until_parked();
    assert_eq!(
        visual
            .read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some(AgentPanel::claude_code_command("http://127.0.0.1:7627/mcp").as_str())
    );

    let cursor_copy = visual
        .debug_bounds("agent-copy-cursor")
        .ok_or("Cursor copy button")?;
    visual.simulate_click(cursor_copy.center(), Modifiers::none());
    visual.run_until_parked();
    assert_eq!(
        visual
            .read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some(AgentPanel::cursor_config("http://127.0.0.1:7627/mcp").as_str())
    );

    // A user edit emits ChangeSource::User and keeps the in-memory activity log intact.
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
    assert_eq!(
        controller.read_with(visual, |c, _| c.agent_activity().len()),
        2,
        "user edits keep the window's agent activity log"
    );
    Ok(())
}
