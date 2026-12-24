//! GPUI interaction tests of the Notes tab: live notes, color codes, the notes history, and
//! zoom.

mod colors;
mod layout;

use gpui::{
    Entity, Focusable, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    point, px,
};
use pob_build::ImportTarget;
use pob_desktop::session::ImportRequest;
use pob_desktop::tabs::notes::NotesTab;
use pob_desktop::{DesktopApp, SessionController, TabId};
use pob_fixtures::DesktopFixture;
use rubigo::TextArea;

use crate::support::app::{new_fixture, open_shell, write_both_games};

const NOTES_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Notes>Leveling notes</Notes></PathOfBuilding>"#;

struct Notes<'a> {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    tab: Entity<NotesTab>,
    area: Entity<TextArea>,
    cx: &'a mut VisualTestContext,
}

impl Notes<'_> {
    /// Replaces the text of the text area in one change: select all, then paste or delete.
    fn type_text(&mut self, text: &str) {
        let handle = self.area.read_with(self.cx, Focusable::focus_handle);
        self.cx.update(|window, cx| window.focus(&handle, cx));
        crate::support::text::replace_text(self.cx, text);
    }

    fn shown(&mut self) -> String {
        self.area
            .read_with(self.cx, |area, _| area.text().to_string())
    }

    fn saved(&mut self) -> String {
        self.session.read_with(self.cx, |session, _| {
            session.build().map_or_default(|b| b.notes.clone())
        })
    }

    fn click(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is drawn");
        if let Some(bounds) = bounds {
            self.cx
                .simulate_click(bounds.center(), Modifiers::default());
        }
        self.cx.run_until_parked();
    }

    fn size(&mut self) -> f32 {
        self.tab.read_with(self.cx, |tab, _| tab.text_size())
    }
}

/// A shell with a build with notes, on the Notes tab.
fn open_notes<'a>(fixture: &DesktopFixture, cx: &'a mut TestAppContext) -> Notes<'a> {
    let data_dir = write_both_games(fixture);
    let (app, session, visual) = open_shell(fixture, data_dir, cx);
    session.update(visual, |session, cx| {
        session.import_build(NOTES_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Notes, cx));
    visual.run_until_parked();
    let tab = app.read_with(visual, |app, _| app.notes_tab().clone());
    let area = tab.read_with(visual, |tab, _| tab.area().clone());
    Notes {
        app,
        session,
        tab,
        area,
        cx: visual,
    }
}

#[gpui::test]
fn notes_have_the_focus_when_the_tab_opens(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_focus") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    assert_eq!(notes.shown(), "Leveling notes");
    let area = notes.area.clone();
    let focused = notes
        .cx
        .update(|window, cx| area.read(cx).focus_handle(cx).is_focused(window));
    assert!(focused);
}

#[gpui::test]
fn notes_become_part_of_the_build_while_the_user_types(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_live") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.type_text("Plan");
    assert_eq!(notes.saved(), "Plan");
    assert!(
        notes
            .session
            .read_with(notes.cx, |session, _| session.is_dirty())
    );
    notes.type_text("");
    assert_eq!(notes.saved(), "");
    assert_eq!(notes.shown(), "");
}

#[gpui::test]
fn an_import_asks_while_the_build_does_not_have_the_text_yet(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_pending_import") else {
        return;
    };
    let notes = open_notes(&fixture, cx);
    let saved = notes.session.read_with(notes.cx, |session, _| {
        session.build_session().save_active_build()
    });
    assert!(saved.is_ok());
    notes.area.update_in(notes.cx, |area, window, cx| {
        use gpui::EntityInputHandler as _;
        area.replace_text_in_range(None, "Slow", window, cx);
    });
    notes.app.update(notes.cx, |app, cx| {
        app.request_import(
            ImportRequest {
                code: NOTES_XML.to_owned(),
                target: ImportTarget::New,
                import_link: None,
            },
            cx,
        );
    });
    assert!(
        notes
            .app
            .read_with(notes.cx, |app, _| app.is_unsaved_prompt_open())
    );
    notes.app.update(notes.cx, DesktopApp::cancel_pending_guard);
    notes.cx.run_until_parked();
    let saved = notes.session.read_with(notes.cx, |session, _| {
        session.build().map_or_default(|b| b.notes.clone())
    });
    assert!(saved.ends_with("Slow"), "{saved}");
}

#[gpui::test]
fn text_typed_during_a_replacement_does_not_go_to_the_new_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_replacement") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.session.update(notes.cx, |session, cx| {
        session.new_build(pob_core::Game::Poe1, cx);
    });
    notes.area.update_in(notes.cx, |area, window, cx| {
        use gpui::EntityInputHandler as _;
        area.replace_text_in_range(None, "Typed during the load", window, cx);
    });
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "");
    assert_eq!(notes.shown(), "");
    assert!(
        !notes
            .session
            .read_with(notes.cx, |session, _| session.is_dirty())
    );

    // A new build opens the tree.
    notes
        .app
        .update(notes.cx, |app, cx| app.select_tab(TabId::Notes, cx));
    notes.cx.run_until_parked();
    notes.type_text("After the load");
    assert_eq!(notes.saved(), "After the load");
}

#[gpui::test]
fn notes_follow_an_undo_of_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_build_undo") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.type_text("New");
    notes.app.update(notes.cx, |app, cx| {
        app.session().update(cx, SessionController::undo);
    });
    notes.cx.run_until_parked();
    assert_eq!(notes.shown(), "Leveling notes");
}

#[gpui::test]
fn mod_keys_and_the_wheel_zoom_between_the_limits_of_upstream(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_zoom") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    assert!((notes.size() - 16.).abs() < f32::EPSILON);
    notes.cx.simulate_keystrokes("secondary-= secondary-=");
    assert!((notes.size() - 18.).abs() < f32::EPSILON);

    let bounds = notes.cx.debug_bounds("notes-text");
    assert!(bounds.is_some(), "the notes are on screen");
    let Some(bounds) = bounds else {
        return;
    };
    notes.cx.simulate_event(ScrollEvent {
        position: bounds.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-10.))),
        modifiers: Modifiers::control(),
        ..ScrollEvent::default()
    });
    assert!((notes.size() - 17.).abs() < f32::EPSILON);
    notes.cx.simulate_keystrokes("secondary-0");
    assert!((notes.size() - 16.).abs() < f32::EPSILON);
    for _ in 0..10 {
        notes.cx.simulate_keystrokes("secondary--");
    }
    assert!((notes.size() - 10.).abs() < f32::EPSILON);

    notes.cx.simulate_keystrokes("secondary-= secondary-=");
    notes
        .app
        .update(notes.cx, |app, cx| app.select_tab(TabId::Tree, cx));
    notes
        .app
        .update(notes.cx, |app, cx| app.select_tab(TabId::Notes, cx));
    notes.cx.run_until_parked();
    assert!((notes.size() - 12.).abs() < f32::EPSILON, "the zoom stays");
}
