//! Tests for the app over the game.

mod database;

use std::path::PathBuf;

use gpui::{
    AnyWindowHandle, Bounds, Entity, KeyDownEvent, Keystroke, TestAppContext, VisualTestContext,
    point, size,
};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::edit::build_edits::BuildEdit;
use pob_session::{ChangeSource, SessionId};
use rubigo::Toasts;

use super::view::AppView;
use super::{KEYBOARD_LOOKS, place_in};
use crate::DesktopApp;
use crate::rail::Page;
use crate::session::{SessionController, StartupBuild};
use crate::tabs::TabId;
use crate::tabs::test_support::write_both_games;
use crate::windows::overlay::FOCUS_INTERVAL;
use crate::windows::overlay::tests::held::DELAY;
use crate::windows::overlay::tests::{
    GAME_LEFT, TestOverlay, click, close_by_the_system, overlay_key, turn_on, wait,
};
use crate::windows::overlay::tray::tests::{TestTray, close, start_app_with};
use crate::windows::prompts::quit::{self, QuitPurpose};
use crate::windows::test_window::AppWindow;
use crate::windows::{active_window_game, is_quitting, open_window, toast_window};

/// The app over the game.
struct OverGame {
    window: AnyWindowHandle,
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: VisualTestContext,
}

impl OverGame {
    fn page(&self) -> Option<Page> {
        self.app.read_with(&self.cx, |app, _| app.active_page())
    }

    fn show(&mut self, page: Page) {
        let app = self.app.clone();
        self.cx
            .update(|window, cx| app.update(cx, |app, cx| app.open_page(page, window, cx)));
        self.cx.run_until_parked();
    }

    fn click(&mut self, selector: &'static str) {
        click(selector, &mut self.cx);
    }

    fn session_id(&self) -> SessionId {
        self.session
            .read_with(&self.cx, |session, _| session.build_session().id())
    }
}

/// An overlay in a game, with one window of the app behind the game.
fn in_game(label: &str, cx: &mut TestAppContext) -> Option<(TestOverlay, AppWindow)> {
    in_game_with(label, write_both_games, cx)
}

/// [`in_game`] with the game data in the folder that `data_dir` gives for the fixture.
fn in_game_with(
    label: &str,
    data_dir: fn(&DesktopFixture) -> PathBuf,
    cx: &mut TestAppContext,
) -> Option<(TestOverlay, AppWindow)> {
    let (fixture, sessions, app) = start_app_with(label, data_dir, cx)?;
    app.cx.deactivate_window();
    let overlay = TestOverlay::start_on(fixture, sessions, cx);
    overlay.focus(Some(Game::Poe1), cx);
    Some((overlay, app))
}

/// An overlay in a game while pobrs is only in the tray.
fn in_tray(label: &str, cx: &mut TestAppContext) -> Option<(TestOverlay, TestTray)> {
    let (overlay, window) = in_game(label, cx)?;
    let tray = TestTray::start(&overlay.sessions, cx);
    close(window.cx);
    assert_eq!(cx.windows().len(), 0);
    Some((overlay, tray))
}

/// The app over the game, if its window exists.
fn over_game(cx: &TestAppContext) -> Option<OverGame> {
    let window = cx
        .windows()
        .into_iter()
        .find(|window| window.downcast::<AppView>().is_some())?;
    let mut cx = VisualTestContext::from_window(window, cx);
    let view = window.downcast::<AppView>()?.root(&mut cx).ok()?;
    let app = view.read_with(&cx, |view, _| view.app.clone());
    let session = app.read_with(&cx, |app, _| app.session().clone());
    Some(OverGame {
        window,
        app,
        session,
        cx,
    })
}

/// Opens the app over the game with its key.
fn open(overlay: &TestOverlay, cx: &mut TestAppContext) -> OverGame {
    overlay.press("Shift+Space", cx);
    over_game(cx).unwrap_or_else(|| unreachable!("the app over the game"))
}

/// The number of times that the overlay hid a window.
fn hides(overlay: &TestOverlay) -> usize {
    overlay.input.hidden.borrow().len()
}

/// The first window of the app that is not over the game.
fn app_window(cx: &TestAppContext) -> Option<AppWindow> {
    let mut windows = cx.windows().into_iter();
    windows.find_map(|window| AppWindow::of(window, cx))
}

fn app_windows(cx: &TestAppContext) -> usize {
    let windows = cx.windows().into_iter();
    windows
        .filter(|window| window.downcast::<DesktopApp>().is_some())
        .count()
}

#[gpui::test]
fn the_app_opens_over_the_game_and_takes_the_keyboard(cx: &mut TestAppContext) {
    let Some((overlay, window)) = in_game("overlay_app_open", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    assert!(app.cx.update(|window, _| window.is_window_active()));
    let place = overlay.input.window_place.get();
    let place = place.map(|place| {
        [
            place.origin.x - GAME_LEFT,
            place.origin.y,
            place.size.width,
            place.size.height,
        ]
        .map(f64::round)
    });
    assert_eq!(place, Some([64., 36., 1472., 828.]));
    assert_eq!(app.session, window.session, "the same documents");

    // macOS still names the game.
    assert_eq!(overlay.keys(), [""; 0]);
    overlay.press("F5", cx);
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(overlay.sent(), [[]; 0]);
    assert_eq!(hides(&overlay), 0);
}

#[test]
fn the_window_leaves_the_sides_of_a_wide_game_free_and_fills_a_small_one() {
    let place = |width, height, scale| {
        let place = place_in(Bounds::new(point(0., 0.), size(width, height)), scale);
        [place.origin.x, place.origin.y, place.size.width].map(f64::round)
    };
    assert_eq!(place(3440., 1440., 1.), [542., 58., 2355.]);
    assert_eq!(place(1280., 720., 1.), [51., 29., 1178.]);
    assert_eq!(place(1024., 768., 1.), [0., 0., 1024.]);
    assert_eq!(place(1920., 1080., 1.75), [0., 0., 1920.]);
}

#[gpui::test]
fn the_key_escape_and_the_button_hide_the_app(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_close", cx) else {
        return;
    };
    let closes: [fn(&mut OverGame); 4] = [
        |app| app.cx.simulate_keystrokes("shift-space"),
        |app| app.cx.simulate_keystrokes("escape"),
        |app| app.click("overlay-app-close"),
        |app| close_by_the_system(&mut app.cx),
    ];
    for (close, times) in closes.into_iter().zip(1..) {
        let mut app = open(&overlay, cx);
        close(&mut app);
        cx.run_until_parked();
        assert_eq!(hides(&overlay), times, "close {times}");
        assert_eq!(
            overlay.input.focused_again.get(),
            u32::try_from(times).unwrap_or(0)
        );
        app.cx.deactivate_window();
        wait(FOCUS_INTERVAL, cx);
        assert!(overlay.keys().contains(&"F5".to_owned()));
    }
}

#[gpui::test]
fn the_app_opens_on_the_settings_and_then_as_the_user_left_it(cx: &mut TestAppContext) {
    let Some((overlay, mut window)) = in_game("overlay_app_again", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    assert_eq!(app.page(), Some(Page::Overlay));
    app.show(Page::Database);
    app.cx.simulate_keystrokes("shift-space");
    window.make_dirty("A change in the window");

    let app_again = open(&overlay, cx);
    assert_eq!(app_again.window, app.window);
    assert_eq!(app_again.page(), Some(Page::Database));
    assert!(
        app.session
            .read_with(&app.cx, |session, _| session.is_dirty())
    );
}

#[gpui::test]
fn the_app_shows_the_game_that_the_user_plays(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_game", cx) else {
        return;
    };
    for game in [Game::Poe2, Game::Poe1] {
        overlay.focus(Some(game), cx);
        let mut app = open(&overlay, cx);
        app.cx.run_until_parked();
        let shown = app.session.read_with(&app.cx, |session, _| {
            session.build().map(|build| build.game)
        });
        assert_eq!(shown, Some(game));
        app.cx.simulate_keystrokes("shift-space");
        app.cx.deactivate_window();
    }
}

#[gpui::test]
fn escape_closes_what_is_open_in_the_app_first(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_escape", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.show(Page::Tab(TabId::Tree));
    app.cx.dispatch_action(crate::actions::ToggleAbout);
    app.cx.run_until_parked();
    app.cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 0, "the dialog closes");
    app.cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 1);
}

#[gpui::test]
fn escape_in_a_field_only_leaves_the_field(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_field", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    for page in [Page::Tab(TabId::Configuration), Page::Database] {
        app.show(page);
        app.cx.simulate_keystrokes("secondary-f");
        app.cx.simulate_input("life");
        app.cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(hides(&overlay), 0, "{page:?}");
    }
    app.cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 1);
}

#[gpui::test]
fn the_key_keeps_a_number_that_the_user_typed(cx: &mut TestAppContext) {
    let Some((overlay, window)) = in_game("overlay_app_number", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.show(Page::Tab(TabId::Tree));
    app.click("header-build-name");
    app.click("header-level-field");
    app.cx.simulate_keystrokes("secondary-a");
    app.cx.simulate_input("42");
    app.cx.simulate_keystrokes("shift-space");
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 1);
    let level = window.session.read_with(window.cx, |session, _| {
        session.build().map(|build| build.level)
    });
    assert_eq!(level, Some(42));
}

#[gpui::test]
fn the_app_hides_when_the_system_gives_it_no_keyboard(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_refused", cx) else {
        return;
    };
    overlay.input.refuses_focus.set(true);
    open(&overlay, cx);
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(hides(&overlay), 0);
    assert!(
        overlay.keys().contains(&"Shift+Space".to_owned()),
        "the key still closes the app"
    );
    for _ in 0..KEYBOARD_LOOKS + 2 {
        wait(FOCUS_INTERVAL, cx);
    }
    assert_eq!(hides(&overlay), 1);

    overlay.input.refuses_focus.set(false);
    let mut app = open(&overlay, cx);
    assert!(app.cx.update(|window, _| window.is_window_active()));
}

#[gpui::test]
fn an_agent_change_and_a_new_window_follow_the_app_over_the_game(cx: &mut TestAppContext) {
    let Some((overlay, mut window)) = in_game("overlay_app_agent", cx) else {
        return;
    };
    overlay.focus(Some(Game::Poe2), cx);
    let app = open(&overlay, cx);
    let session = app
        .session
        .read_with(&app.cx, |session, _| session.build_session().clone());
    session.notify_change(ChangeSource::Agent {
        label: "Agent edit".to_owned(),
        changes: Vec::new(),
    });
    cx.run_until_parked();
    let (shown, hidden) = (app.window.window_id(), window.handle().window_id());
    cx.update(|cx| {
        assert_eq!(Toasts::messages(shown, cx).len(), 1);
        assert_eq!(Toasts::messages(hidden, cx).len(), 0);
        assert_eq!(toast_window(cx), Some(shown));
        assert_eq!(active_window_game(cx), Game::Poe2);
    });
}

#[gpui::test]
fn the_overlay_page_keeps_its_keys_and_its_texts(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_page", cx) else {
        return;
    };
    let settings = overlay.sessions.overlay();
    let mut app = open(&overlay, cx);
    app.show(Page::Overlay);
    for key in ["escape", "shift-space"] {
        app.click("overlay-key-wiki");
        app.cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert_eq!(hides(&overlay), 0, "{key}");
    }
    let refusal = "Shift+Space opens pobrs in game. Pick another key.";
    assert!(app.cx.debug_bounds(refusal).is_some());
    assert_eq!(overlay.sessions.overlay(), settings);

    app.click("overlay-text-1");
    app.cx.simulate_keystrokes("secondary-a");
    app.cx.simulate_input("hi");
    app.cx.simulate_keystrokes("shift-space");
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 1);
    let keys = overlay.sessions.overlay().chat_keys();
    assert_eq!(keys[1].text.as_str(), "hi");
}

#[gpui::test]
fn the_key_that_the_user_still_holds_does_not_close_the_app(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_held", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("shift-space").unwrap_or_default(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 0);
}

#[gpui::test]
fn the_app_ignores_the_held_key_and_releases_the_key_that_closes_it(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_release", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    overlay.input.released.take();
    wait(DELAY, cx);
    app.cx.simulate_keystrokes("shift-space");
    assert_eq!(hides(&overlay), 0);
    assert_eq!(overlay.input.released.take(), []);
    wait(DELAY, cx);
    app.cx.simulate_keystrokes("shift-space");
    assert_eq!(hides(&overlay), 1);
    assert_eq!(overlay.input.released.take(), [overlay_key("Shift+Space")]);
}

#[gpui::test]
fn the_app_hides_when_the_user_goes_to_another_window(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_left", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.cx.deactivate_window();
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(
        hides(&overlay),
        0,
        "the keyboard can be between two windows"
    );
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(hides(&overlay), 1);
    assert_eq!(overlay.input.focused_again.get(), 0);
}

#[gpui::test]
fn a_notice_shows_only_where_the_user_looks(cx: &mut TestAppContext) {
    let Some((overlay, window)) = in_game("overlay_app_notice", cx) else {
        return;
    };
    let tells = |app: &Entity<DesktopApp>, cx: &VisualTestContext| {
        app.read_with(cx, DesktopApp::tells_messages)
    };
    let mut app = open(&overlay, cx);
    assert!(tells(&app.app, &app.cx) && !tells(&window.app, window.cx));
    app.cx.simulate_keystrokes("shift-space");
    assert!(!tells(&app.app, &app.cx) && tells(&window.app, window.cx));
}

#[gpui::test]
fn the_app_closes_with_the_window_of_its_documents(cx: &mut TestAppContext) {
    let Some((overlay, window)) = in_game("overlay_app_window_closes", cx) else {
        return;
    };
    let _tray = TestTray::start(&overlay.sessions, cx);
    let mut app = open(&overlay, cx);
    let first = app.session_id();
    app.cx.simulate_keystrokes("shift-space");
    close(window.cx);
    cx.run_until_parked();
    assert!(over_game(cx).is_none());
    assert_eq!(overlay.sessions.list().len(), 0);

    wait(FOCUS_INTERVAL, cx);
    let app = open(&overlay, cx);
    assert_ne!(app.session_id(), first);
}

#[gpui::test]
fn the_next_window_takes_the_documents_of_the_tray(cx: &mut TestAppContext) {
    let Some((overlay, tray)) = in_tray("overlay_app_tray", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    let session = app.session.clone();
    session.update(&mut app.cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    app.cx.simulate_keystrokes("shift-space");
    tray.open(cx);
    assert_eq!(app_windows(cx), 1);
    assert_eq!(overlay.sessions.list().len(), 1, "no second session");
    let window = app_window(cx);
    assert!(window.is_some_and(|window| window.session == session));
    let again = open(&overlay, cx);
    assert_eq!(again.window, app.window, "the overlay keeps its window");
}

#[gpui::test]
fn the_documents_of_the_tray_follow_the_edits_of_an_agent(cx: &mut TestAppContext) {
    let Some((overlay, _tray)) = in_tray("overlay_app_tray_agent", cx) else {
        return;
    };
    for level in [42, 43] {
        let mut app = open(&overlay, cx);
        if level == 43 {
            app.cx.simulate_keystrokes("shift-space");
        }
        let session = app
            .session
            .read_with(&app.cx, |session, _| session.build_session().clone());
        let applied = session
            .revision()
            .and_then(|expected| session.apply_edits(&[BuildEdit::SetLevel { level }], expected));
        assert!(applied.is_ok());
        session.notify_change(ChangeSource::Agent {
            label: "Agent edit".to_owned(),
            changes: Vec::new(),
        });
        cx.run_until_parked();
        let shown = app.session.read_with(&app.cx, |session, _| {
            session.build().map(|build| build.level)
        });
        assert_eq!(shown, Some(level));
        app.cx.simulate_keystrokes("shift-space");
    }
}

#[gpui::test]
fn another_build_does_not_replace_the_documents_of_the_tray(cx: &mut TestAppContext) {
    let Some((overlay, _tray)) = in_tray("overlay_app_tray_new", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.cx.simulate_keystrokes("shift-space");
    cx.update(|cx| open_window(Game::Poe1, StartupBuild::New, cx).detach());
    cx.run_until_parked();
    assert_eq!(app_windows(cx), 2);
    assert_eq!(overlay.sessions.list().len(), 2);
}

#[gpui::test]
fn a_quit_asks_about_the_work_that_only_the_overlay_shows(cx: &mut TestAppContext) {
    let Some((overlay, _tray)) = in_tray("overlay_app_quit", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.session.update(&mut app.cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    app.cx.run_until_parked();
    cx.update(|cx| quit::request(QuitPurpose::Quit, cx));
    cx.run_until_parked();
    assert_eq!(hides(&overlay), 1);
    assert!(!cx.update(|cx| is_quitting(cx)));
    let window = app_window(cx);
    assert!(window.is_some_and(|mut window| window.prompt_open()));
}

#[gpui::test]
fn the_hidden_window_goes_when_the_overlay_goes_off(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_off", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    app.show(Page::Database);
    app.cx.simulate_keystrokes("shift-space");
    let mut settings = overlay.sessions.overlay();
    settings.set_enabled(false);
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert!(over_game(cx).is_none());

    turn_on(&overlay.sessions);
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(open(&overlay, cx).page(), Some(Page::Database));
}
