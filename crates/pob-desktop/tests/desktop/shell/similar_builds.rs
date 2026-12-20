//! GPUI interaction tests for `Similar builds on poe.ninja`: the header button, the league, the
//! filter checkboxes, the link, and its buttons.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_desktop::dialogs::similar_builds::SimilarBuildsModal;
use pob_desktop::{DesktopApp, SessionController, StartupBuild};
use pob_fixtures::DesktopFixture;

use crate::shell::{open_shell, write_both_games};
use crate::support::app::{init_app, new_fixture, offline, open_app_window};
use crate::support::text::replace_text;

/// A Juggernaut with one Cleave group that has a support gem. The test game data has no gems, so
/// no gem grants a main skill and Cleave is one of the other skills.
const BUILD_XML: &str = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"90\" className=\"Marauder\" \
    ascendClassName=\"Juggernaut\" mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" ascendClassId=\"1\" nodes=\"\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" label=\"Main\">\
    <Gem nameSpec=\"Cleave\" level=\"20\" enabled=\"true\" count=\"1\"/>\
    <Gem nameSpec=\"Brutality Support\" level=\"20\" enabled=\"true\" count=\"1\"/>\
    </Skill></SkillSet></Skills></PathOfBuilding>";

/// A Marauder without an ascendancy, with one Ground Slam group.
const OTHER_BUILD_XML: &str = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"80\" className=\"Marauder\" \
    ascendClassName=\"None\" mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" ascendClassId=\"0\" nodes=\"\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" label=\"Main\">\
    <Gem nameSpec=\"Ground Slam\" level=\"20\" enabled=\"true\" count=\"1\"/>\
    </Skill></SkillSet></Skills></PathOfBuilding>";

/// The shell with [`BUILD_XML`] and the open dialog.
struct DialogShell<'a> {
    _fixture: DesktopFixture,
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    modal: Entity<SimilarBuildsModal>,
    visual: &'a mut VisualTestContext,
}

/// Opens the shell with the fixture `label`, imports [`BUILD_XML`], and clicks the header button.
/// `None` fails the test.
fn open_with_build<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<DialogShell<'a>> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    import(&session, BUILD_XML, visual);
    let modal = open_dialog(&app, visual)?;
    Some(DialogShell {
        _fixture: fixture,
        app,
        session,
        modal,
        visual,
    })
}

fn import(session: &Entity<SessionController>, xml: &str, visual: &mut VisualTestContext) {
    let xml = xml.to_owned();
    session.update(visual, |session, cx| {
        session.import_build(xml, ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
}

fn click(selector: &'static str, visual: &mut VisualTestContext) {
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::none());
    }
    visual.run_until_parked();
}

/// Clicks the header button and returns the dialog. `None` fails the test.
fn open_dialog(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<SimilarBuildsModal>> {
    click("header-poe-ninja", visual);
    let modal = app.read_with(visual, |app, _| app.similar_builds_modal());
    assert!(modal.is_some(), "the dialog opens");
    modal
}

/// Pastes `text` into the league field.
fn enter_league(text: &str, visual: &mut VisualTestContext) {
    click("similar-builds-league", visual);
    replace_text(visual, text);
}

fn url(modal: &Entity<SimilarBuildsModal>, visual: &VisualTestContext) -> Option<String> {
    modal.read_with(visual, |modal, _| modal.url().map(str::to_owned))
}

#[gpui::test]
fn checks_make_the_link_and_the_buttons_copy_and_open_it(cx: &mut TestAppContext) {
    let Some(DialogShell {
        _fixture,
        modal,
        visual,
        ..
    }) = open_with_build("similar_builds_link", cx)
    else {
        return;
    };

    // The groups without a filter do not show.
    for selector in [
        "similar-builds-check-Juggernaut",
        "similar-builds-check-Cleave",
        "similar-builds-check-Brutality Support",
    ] {
        assert!(visual.debug_bounds(selector).is_some(), "{selector} shows");
    }
    assert_eq!(url(&modal, visual), None, "no link without a league");
    click("similar-builds-open", visual);
    assert_eq!(visual.opened_url(), None, "Open in browser is disabled");

    enter_league("settlers", visual);
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/builds/settlers?class=Juggernaut"),
        "the class is checked"
    );

    click("similar-builds-check-Brutality Support", visual);
    click("similar-builds-check-Cleave", visual);
    click("similar-builds-check-Juggernaut", visual);
    let expected = "https://poe.ninja/builds/settlers?skills=Cleave,Brutality%20Support";
    assert_eq!(url(&modal, visual).as_deref(), Some(expected));

    click("similar-builds-copy", visual);
    let copied = visual.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(expected));
    click("similar-builds-open", visual);
    assert_eq!(visual.opened_url().as_deref(), Some(expected));
    assert_eq!(
        modal.read_with(visual, |modal, _| modal.error().map(str::to_owned)),
        None
    );
}

#[gpui::test]
fn a_pasted_builds_url_becomes_the_league_and_the_league_is_remembered(cx: &mut TestAppContext) {
    let Some(DialogShell {
        _fixture,
        app,
        session,
        modal,
        visual,
        ..
    }) = open_with_build("similar_builds_league", cx)
    else {
        return;
    };

    enter_league(
        "https://poe.ninja/builds/mercenaries?class=Juggernaut",
        visual,
    );
    assert_eq!(
        modal.read_with(visual, SimilarBuildsModal::league),
        "mercenaries"
    );
    click("similar-builds-copy", visual);
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();

    let Some(reopened) = open_dialog(&app, visual) else {
        return;
    };
    assert_eq!(
        reopened.read_with(visual, SimilarBuildsModal::league),
        "mercenaries"
    );
    let poe2 = session.read_with(visual, |session, _| {
        session.build_session().poe_ninja_league(Game::Poe2)
    });
    assert_eq!(poe2, "", "each game has its own league");
}

#[gpui::test]
fn a_failed_settings_write_shows_in_the_dialog(cx: &mut TestAppContext) {
    let Some(DialogShell {
        _fixture: fixture,
        modal,
        visual,
        ..
    }) = open_with_build("similar_builds_error", cx)
    else {
        return;
    };
    // A directory in place of the settings file makes any later write fail. A file that is
    // already unreadable at launch is never written, so this happens after the launch.
    let settings = fixture.root().join("settings.json");
    if settings.exists() {
        assert!(std::fs::remove_file(&settings).is_ok());
    }
    assert!(std::fs::create_dir(&settings).is_ok());

    enter_league("standard", visual);
    click("similar-builds-open", visual);
    let error = modal.read_with(visual, |modal, _| modal.error().map(str::to_owned));
    assert!(
        error.is_some_and(|error| error.starts_with("failed to write the settings")),
        "the dialog shows the write error"
    );
}

#[gpui::test]
fn only_the_filters_scroll_in_a_short_window(cx: &mut TestAppContext) {
    let Some(DialogShell {
        _fixture, visual, ..
    }) = open_with_build("similar_builds_scroll", cx)
    else {
        return;
    };
    let window_height = px(330.);
    visual.simulate_resize(size(px(900.), window_height));
    visual.run_until_parked();

    for selector in [
        "similar-builds-league",
        "similar-builds-link",
        "similar-builds-open",
    ] {
        let bounds = visual.debug_bounds(selector);
        assert!(
            bounds.is_some_and(|bounds| bounds.bottom() <= window_height),
            "{selector} stays in the window"
        );
    }
    let filters = visual.debug_bounds("similar-builds-filters");
    let link = visual.debug_bounds("similar-builds-link");
    assert!(
        filters
            .zip(link)
            .is_some_and(|(filters, link)| filters.bottom() <= link.top()),
        "the filters end above the link"
    );
}

#[gpui::test]
fn each_window_opens_the_dialog_of_its_own_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("similar_builds_windows") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let (first_app, first_session, first) =
        open_app_window(Game::Poe1, StartupBuild::LastBuild, cx);
    import(&first_session, BUILD_XML, first);
    let first_window = first.update(|window, _| window.window_handle());
    let (second_app, second_session, second) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    import(&second_session, OTHER_BUILD_XML, second);
    let second_window = second.update(|window, _| window.window_handle());
    let second = &mut VisualTestContext::from_window(second_window, cx);

    let Some(modal) = open_dialog(&second_app, second) else {
        return;
    };
    assert!(
        first_app
            .read_with(second, |app, _| app.similar_builds_modal())
            .is_none(),
        "the dialog opens only in the window of the button"
    );
    assert!(
        second
            .debug_bounds("similar-builds-check-Marauder")
            .is_some()
    );
    assert!(
        second
            .debug_bounds("similar-builds-check-Juggernaut")
            .is_none()
    );
    enter_league("settlers", second);
    assert_eq!(
        url(&modal, second).as_deref(),
        Some("https://poe.ninja/builds/settlers?class=Marauder")
    );
    click("similar-builds-copy", second);

    let first = &mut VisualTestContext::from_window(first_window, cx);
    let Some(modal) = open_dialog(&first_app, first) else {
        return;
    };
    assert_eq!(
        modal.read_with(first, SimilarBuildsModal::league),
        "settlers",
        "all windows share the last league of a game"
    );
    assert_eq!(
        url(&modal, first).as_deref(),
        Some("https://poe.ninja/builds/settlers?class=Juggernaut")
    );
}
