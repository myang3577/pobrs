//! GPUI interaction tests of the Import/Export Build tab: the import box, import modes, build
//! sharing, game data, the build planner export, and opened build links.

mod build_sharing;
mod code_box;
mod form_state;
mod links;
mod modes;
mod pending_edits;
mod planner;
#[path = "../support/mod.rs"]
mod support;

use gpui::{ClipboardItem, Entity, Focusable, TestAppContext, VisualTestContext};
use pob_desktop::tabs::import::ImportTab;
use pob_desktop::{DesktopApp, SessionController, TabId};
use pob_fixtures::DesktopFixture;

pub(crate) use support::{new_fixture, open_shell, write_both_games};

pub(crate) const POE1_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;
pub(crate) const POE2_XML: &str = r#"<PathOfBuilding2><Build targetVersion="0_1" level="90" className="Sorceress"/><Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"/></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding2>"#;
pub(crate) const OTHER_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

/// A shell with the game data of both games, on the Import/Export tab.
pub(crate) fn open_import<'a>(
    fixture: &DesktopFixture,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    Entity<ImportTab>,
    &'a mut VisualTestContext,
) {
    let data_dir = write_both_games(fixture);
    let (app, session, visual) = open_shell(fixture, data_dir, cx);
    show_import(&app, visual);
    let tab = app.read_with(visual, |app, _| app.import_tab().clone());
    (app, session, tab, visual)
}

/// Shows the Import/Export tab.
pub(crate) fn show_import(app: &Entity<DesktopApp>, cx: &mut VisualTestContext) {
    app.update(cx, |app, cx| app.select_tab(TabId::import_tab(), cx));
    cx.run_until_parked();
}

/// Presses Mod+V outside a text field with `text` on the clipboard.
fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
}

/// Enters `text` in the import box, as the user types it.
pub(crate) fn enter_code(tab: &Entity<ImportTab>, text: &str, cx: &mut VisualTestContext) {
    let code_box = tab.read_with(cx, |tab, _| tab.code_box().clone());
    code_box.update(cx, |code_box, cx| code_box.set_text(text, cx));
    cx.run_until_parked();
}

/// Presses Enter in the import box.
pub(crate) fn press_enter(tab: &Entity<ImportTab>, cx: &mut VisualTestContext) {
    let handle = tab.read_with(cx, ImportTab::import_focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

/// The label of the import box and whether it allows an import.
pub(crate) fn code_state(tab: &Entity<ImportTab>, cx: &mut VisualTestContext) -> (String, bool) {
    tab.read_with(cx, |tab, cx| {
        let code_box = tab.code_box().read(cx);
        let text = code_box
            .state()
            .map_or_else(String::new, |state| state.text.to_string());
        (text, code_box.can_import())
    })
}

pub(crate) fn notice(session: &Entity<SessionController>, cx: &mut VisualTestContext) -> String {
    session.read_with(cx, |session, _| {
        session.notice().unwrap_or_default().to_owned()
    })
}

pub(crate) fn active_tab(app: &Entity<DesktopApp>, cx: &mut VisualTestContext) -> Option<TabId> {
    app.read_with(cx, |app, _| app.active_tab())
}

#[gpui::test]
fn startup_shows_game_data_errors_on_the_import_tab(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_startup") else {
        return;
    };
    let missing = fixture.root().join("missing");
    let (app, session, visual) = open_shell(&fixture, missing, cx);
    assert_eq!(active_tab(&app, visual), Some(TabId::ImportExport));
    let restore_errors = session.read_with(visual, |session, _| {
        session
            .status()
            .map_or(0, |status| status.restore_errors.len())
    });
    assert_eq!(
        restore_errors, 2,
        "both games report why their data did not load"
    );
    for selector in ["game-data-error-poe1", "game-data-error-poe2"] {
        assert!(visual.debug_bounds(selector).is_some());
    }
}

#[gpui::test]
fn a_build_pasted_outside_a_text_field_opens_the_tab_with_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_paste_build") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    assert_eq!(active_tab(&app, visual), Some(TabId::Tree));

    // Text that is not a build does not leave the tab.
    paste("hello", visual);
    assert_eq!(active_tab(&app, visual), Some(TabId::Tree));

    paste(OTHER_XML, visual);
    assert_eq!(active_tab(&app, visual), Some(TabId::ImportExport));
    let tab = app.read_with(visual, |app, _| app.import_tab().clone());
    assert_eq!(code_state(&tab, visual), ("XML is valid".to_owned(), true));
    let area = tab.read_with(visual, |tab, cx| tab.code_box().read(cx).area().clone());
    let focused = visual.update(|window, cx| area.read(cx).focus_handle(cx).is_focused(window));
    assert!(focused, "the paste puts the focus in the import box");
}

#[gpui::test]
fn startup_tab_uses_bundled_game_data(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_startup_loaded") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    assert!(session.read_with(visual, |session, _| {
        session.is_data_loaded(session.active_game())
    }));
    assert_eq!(active_tab(&app, visual), Some(TabId::Tree));
}

#[gpui::test]
fn a_calculated_import_opens_the_tree_tab(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opens_tree") else {
        return;
    };
    let (app, _, tab, visual) = open_import(&fixture, cx);
    enter_code(&tab, OTHER_XML, visual);
    press_enter(&tab, visual);
    assert_eq!(active_tab(&app, visual), Some(TabId::Tree));

    // The focus leaves the hidden import box, so that the shell shortcuts keep working.
    paste(OTHER_XML, visual);
    assert_eq!(active_tab(&app, visual), Some(TabId::ImportExport));
}

#[gpui::test]
fn an_import_without_game_data_stays_on_the_tab(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_without_data") else {
        return;
    };
    let missing = fixture.root().join("missing");
    let (app, session, visual) = open_shell(&fixture, missing, cx);
    let tab = app.read_with(visual, |app, _| app.import_tab().clone());
    enter_code(&tab, OTHER_XML, visual);
    press_enter(&tab, visual);
    let level = session.read_with(visual, |session, _| session.build().map(|b| b.level));
    assert_eq!(level, Some(42), "the build imports without a calculation");
    assert_eq!(active_tab(&app, visual), Some(TabId::ImportExport));
}
