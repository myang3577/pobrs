//! The header controls: the game select switches games (with keyboard access and the unsaved-work
//! guard), and the Level field has no +/- step buttons while arrow keys and the mouse wheel step
//! the level.

use gpui::{Focusable, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, point};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_desktop::DesktopApp;

use crate::shell::{open_shell, write_both_games};
use crate::support::app::new_fixture;
use crate::support::keys::press;

const IMPORTED_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

#[gpui::test]
fn game_select_switches_games_by_keyboard_and_guards_unsaved_import(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_game_select") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let game_select = app.read_with(visual, |app, cx| {
        app.header().read(cx).game_select().clone()
    });
    let focus = game_select.read_with(visual, Focusable::focus_handle);
    visual.update(|window, cx| window.focus(&focus, cx));
    visual.run_until_parked();

    // Open with Space, move to PoE 2, confirm with Enter.
    press(visual, "space");
    press(visual, "down");
    press(visual, "enter");
    assert_eq!(
        session.read_with(visual, |session, _| session.active_game()),
        Game::Poe2
    );

    // Import an unsaved build, then try switching back via the game select: guard prompts and
    // cancelling keeps both the session and the select on PoE 1 (after the import).
    session.update(visual, |s, cx| {
        s.import_build(IMPORTED_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |session, _| session.active_game()),
        Game::Poe1
    );

    visual.update(|window, cx| window.focus(&focus, cx));
    visual.run_until_parked();
    press(visual, "space");
    press(visual, "down");
    press(visual, "enter");
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(
        game_select.read_with(visual, |select, _| select.selected_index()),
        Some(0),
        "select stays on PoE 1 while the guard prompt is open"
    );

    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |session, _| session.active_game()),
        Game::Poe1
    );
    assert_eq!(
        game_select.read_with(visual, |select, _| select.selected_index()),
        Some(0)
    );
}

#[gpui::test]
fn level_field_steps_with_arrows_and_wheel_without_step_buttons(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_level_wheel") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, session, visual) = open_shell(&fixture, data_dir, cx);
    let level = |visual: &mut gpui::VisualTestContext| {
        session.read_with(visual, |session, _| {
            session.build().map(|build| build.level)
        })
    };

    assert!(
        visual.debug_bounds("increase").is_none(),
        "Level field has no + step button"
    );
    assert!(
        visual.debug_bounds("decrease").is_none(),
        "Level field has no - step button"
    );

    let field = visual.debug_bounds("header-level-field");
    assert!(field.is_some(), "Level field shows");
    let center = field.unwrap_or_default().center();

    // Mouse wheel steps the level even without clicking to focus first.
    visual.simulate_event(ScrollEvent {
        position: center,
        delta: ScrollDelta::Lines(point(0., 1.)),
        ..ScrollEvent::default()
    });
    visual.run_until_parked();
    assert_eq!(level(visual), Some(2));

    // Focus the field (re-read bounds since Auto -> Manual widens the mode button) and step with
    // arrow keys.
    assert!(visual.refresh().is_ok());
    let updated_field = visual.debug_bounds("header-level-field");
    assert!(updated_field.is_some(), "Level field still shows");
    visual.simulate_click(
        updated_field.unwrap_or_default().center(),
        Modifiers::default(),
    );
    visual.run_until_parked();
    press(visual, "up");
    assert_eq!(level(visual), Some(3));
    press(visual, "down");
    assert_eq!(level(visual), Some(2));
}
