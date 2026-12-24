//! GPUI interaction tests of the import panel and the share popover: the field, the import modes,
//! the build code, game data errors, the in-game planner, and opened build links.

mod build_sharing;
mod code_box;
mod form_state;
mod links;
mod modes;
mod parts;
mod pending_edits;
mod planner;

use gpui::{ClipboardItem, Entity, Focusable, TestAppContext, VisualTestContext};
use pob_desktop::home::builds::import::ImportPanel;
use pob_desktop::{DesktopApp, Page, SessionController, TabId};
use pob_fixtures::DesktopFixture;
use rubigo::Toasts;

pub(crate) use crate::support::app::{new_fixture, open_shell, write_both_games};

pub(crate) const POE1_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;
pub(crate) const POE2_XML: &str = r#"<PathOfBuilding2><Build targetVersion="0_1" level="90" className="Sorceress"/><Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"/></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding2>"#;
pub(crate) const OTHER_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

/// A shell with the game data of both games, on the Builds page.
pub(crate) fn open_import<'a>(
    fixture: &DesktopFixture,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    Entity<ImportPanel>,
    &'a mut VisualTestContext,
) {
    let data_dir = write_both_games(fixture);
    let (app, session, visual) = open_shell(fixture, data_dir, cx);
    let panel = show_import(&app, visual);
    (app, session, panel, visual)
}

/// Shows the Builds page and returns its import panel.
pub(crate) fn show_import(
    app: &Entity<DesktopApp>,
    cx: &mut VisualTestContext,
) -> Entity<ImportPanel> {
    app.update_in(cx, |app, window, cx| app.open_builds_home(None, window, cx));
    cx.run_until_parked();
    open_panel(app, cx).unwrap_or_else(|| unreachable!("the Builds page is open"))
}

/// The import panel of the Builds page. `None` while the page is closed.
pub(crate) fn open_panel(
    app: &Entity<DesktopApp>,
    cx: &mut VisualTestContext,
) -> Option<Entity<ImportPanel>> {
    let home = app.read_with(cx, |app, _| app.builds_home())?;
    Some(home.read_with(cx, |home, _| home.import_panel().clone()))
}

/// The names of the builds that the user added to the Compare page.
fn compared_labels(session: &Entity<SessionController>, cx: &VisualTestContext) -> Vec<String> {
    let view = session.read_with(cx, |session, _| session.build_session().compare_view());
    assert!(view.is_ok(), "the compared builds load");
    view.map_or_else(
        |_| Vec::new(),
        |view| {
            let added = view.rows.into_iter().filter(|row| !row.is_pinned);
            added.map(|row| row.label).collect()
        },
    )
}

/// Presses Mod+V outside a text field with `text` on the clipboard.
fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    cx.simulate_keystrokes("secondary-v");
    cx.run_until_parked();
}

/// Enters `text` in the import field, as the user types it.
pub(crate) fn enter_code(tab: &Entity<ImportPanel>, text: &str, cx: &mut VisualTestContext) {
    let code_box = tab.read_with(cx, |tab, _| tab.code_box().clone());
    code_box.update(cx, |code_box, cx| code_box.set_text(text, cx));
    cx.run_until_parked();
}

/// Presses Enter in the import field.
pub(crate) fn press_enter(tab: &Entity<ImportPanel>, cx: &mut VisualTestContext) {
    let handle = tab.read_with(cx, ImportPanel::field_focus);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

/// The label of the import field and whether it allows an import.
pub(crate) fn code_state(tab: &Entity<ImportPanel>, cx: &mut VisualTestContext) -> (String, bool) {
    tab.read_with(cx, |tab, cx| {
        let code_box = tab.code_box().read(cx);
        let text = code_box
            .state()
            .map_or_else(String::new, |state| state.text.to_string());
        (text, code_box.can_import())
    })
}

/// The text of the toasts of the window.
pub(crate) fn notice(cx: &mut VisualTestContext) -> String {
    let toasts = cx.update(|window, cx| Toasts::messages(window.window_handle().window_id(), cx));
    toasts.join("\n")
}

pub(crate) fn active_page(app: &Entity<DesktopApp>, cx: &mut VisualTestContext) -> Option<Page> {
    app.read_with(cx, |app, _| app.active_page())
}

#[gpui::test]
fn startup_shows_game_data_errors_on_the_builds_page(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_startup") else {
        return;
    };
    let missing = fixture.root().join("missing");
    let (app, session, visual) = open_shell(&fixture, missing, cx);
    assert_eq!(active_page(&app, visual), Some(Page::Builds));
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
fn a_build_pasted_outside_a_text_field_opens_the_builds_page_with_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_paste_build") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    assert_eq!(active_page(&app, visual), Some(Page::Tab(TabId::Tree)));

    // Text that is not a build does not leave the page.
    paste("hello", visual);
    assert_eq!(active_page(&app, visual), Some(Page::Tab(TabId::Tree)));

    paste(OTHER_XML, visual);
    assert_eq!(active_page(&app, visual), Some(Page::Builds));
    let Some(tab) = open_panel(&app, visual) else {
        return;
    };
    assert_eq!(code_state(&tab, visual), ("XML is valid".to_owned(), true));
    let area = tab.read_with(visual, |tab, cx| tab.code_box().read(cx).area().clone());
    let focused = visual.update(|window, cx| area.read(cx).focus_handle(cx).is_focused(window));
    assert!(focused, "the paste puts the focus in the import field");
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
    assert_eq!(active_page(&app, visual), Some(Page::Tab(TabId::Tree)));
}

#[gpui::test]
fn a_calculated_import_opens_the_tree(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opens_tree") else {
        return;
    };
    let (app, _, tab, visual) = open_import(&fixture, cx);
    enter_code(&tab, OTHER_XML, visual);
    press_enter(&tab, visual);
    assert_eq!(active_page(&app, visual), Some(Page::Tab(TabId::Tree)));

    // The focus leaves the closed import field, so that the shell shortcuts keep working.
    paste(OTHER_XML, visual);
    assert_eq!(active_page(&app, visual), Some(Page::Builds));
}

#[gpui::test]
fn an_import_without_game_data_stays_on_the_builds_page(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_without_data") else {
        return;
    };
    let missing = fixture.root().join("missing");
    let (app, session, visual) = open_shell(&fixture, missing, cx);
    let Some(tab) = open_panel(&app, visual) else {
        return;
    };
    enter_code(&tab, OTHER_XML, visual);
    press_enter(&tab, visual);
    let level = session.read_with(visual, |session, _| session.build().map(|b| b.level));
    assert_eq!(level, Some(42), "the build imports without a calculation");
    assert_eq!(active_page(&app, visual), Some(Page::Builds));
}
