//! GPUI interaction tests for `Similar builds on poe.ninja`: the header button, the league
//! drop-down, the filter checkboxes, the link, and its buttons. They never call poe.ninja.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_desktop::dialogs::similar_builds::SimilarBuildsModal;
use pob_desktop::windows::Sites;
use pob_desktop::{DesktopApp, SessionController, StartupBuild};
use pob_fixtures::DesktopFixture;
use pob_session::import::TransferError;
use pob_session::poe_ninja::{BuildLeague, BuildLeagueSource, BuildLeaguesError};

use crate::shell::write_both_games;
use crate::support::app::{init_app, new_fixture, offline, open_app_window, open_shell_with};

/// A poe.ninja that lists the leagues of [`LEAGUES`], or fails when `fails` is set, and counts
/// the fetches.
#[derive(Default)]
struct FakeNinja {
    fails: bool,
    fetches: AtomicUsize,
}

/// The public build leagues of [`FakeNinja`], the current league first.
const LEAGUES: [(&str, &str); 3] = [
    ("Covens", "covens"),
    ("Hardcore Covens", "covenshc"),
    ("Standard", "standard"),
];

impl BuildLeagueSource for FakeNinja {
    fn build_leagues(&self, _: Game) -> Result<Vec<BuildLeague>, BuildLeaguesError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        if self.fails {
            return Err(TransferError::Timeout.into());
        }
        Ok(LEAGUES
            .iter()
            .map(|(name, slug)| BuildLeague::new(name, slug))
            .collect())
    }
}

impl FakeNinja {
    fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }
}

/// The sites without the network, with `ninja` as poe.ninja.
fn sites(ninja: &Arc<FakeNinja>) -> Sites {
    Sites {
        build_leagues: ninja.clone(),
        ..offline()
    }
}

/// A Juggernaut with a Cleave group and a Leap Slam group that have the same support gem. The test
/// game data has no gems, so no gem grants a main skill.
const BUILD_XML: &str = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"90\" className=\"Marauder\" \
    ascendClassName=\"Juggernaut\" mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" ascendClassId=\"1\" nodes=\"\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" label=\"Main\">\
    <Gem nameSpec=\"Cleave\" level=\"20\" enabled=\"true\" count=\"1\"/>\
    <Gem nameSpec=\"Brutality Support\" level=\"20\" enabled=\"true\" count=\"1\"/>\
    </Skill><Skill enabled=\"true\">\
    <Gem nameSpec=\"Leap Slam\" level=\"20\" enabled=\"true\" count=\"1\"/>\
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
    modal: Entity<SimilarBuildsModal>,
    visual: &'a mut VisualTestContext,
}

/// Opens the shell with the fixture `label` and `ninja` as poe.ninja, imports [`BUILD_XML`], and
/// clicks the header button. `None` fails the test.
fn open_with_build<'a>(
    label: &str,
    ninja: &Arc<FakeNinja>,
    cx: &'a mut TestAppContext,
) -> Option<DialogShell<'a>> {
    open_with_xml(label, BUILD_XML, ninja, cx)
}

/// [`open_with_build`] with the build `xml`.
fn open_with_xml<'a>(
    label: &str,
    xml: &str,
    ninja: &Arc<FakeNinja>,
    cx: &'a mut TestAppContext,
) -> Option<DialogShell<'a>> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell_with(&fixture, data_dir, sites(ninja), cx);
    import(&session, xml, visual);
    let modal = open_dialog(&app, visual)?;
    Some(DialogShell {
        _fixture: fixture,
        app,
        modal,
        visual,
    })
}

fn import(session: &Entity<SessionController>, xml: &str, visual: &mut VisualTestContext) {
    let xml = xml.to_owned();
    session.update(visual, |session, cx| {
        session.import_build(xml, None, cx);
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

/// Clicks the button of the character popover and returns the dialog. `None` fails the test.
fn open_dialog(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<SimilarBuildsModal>> {
    click("header-build-name", visual);
    click("header-poe-ninja", visual);
    let modal = app.read_with(visual, |app, _| app.similar_builds_modal());
    assert!(modal.is_some(), "the dialog opens");
    modal
}

/// Chooses the league `steps` entries below the chosen league with the keyboard.
fn choose_league(modal: &Entity<SimilarBuildsModal>, steps: usize, visual: &mut VisualTestContext) {
    let select = modal.read_with(visual, |modal, _| modal.league_select().clone());
    select.update_in(visual, rubigo::Select::open);
    visual.run_until_parked();
    for _ in 0..steps {
        visual.simulate_keystrokes("down");
    }
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
}

fn league(modal: &Entity<SimilarBuildsModal>, visual: &VisualTestContext) -> Option<String> {
    modal.read_with(visual, |modal, _| modal.league().map(str::to_owned))
}

fn league_error(modal: &Entity<SimilarBuildsModal>, visual: &VisualTestContext) -> Option<String> {
    modal.read_with(visual, |modal, _| modal.league_error().map(str::to_owned))
}

fn url(modal: &Entity<SimilarBuildsModal>, visual: &VisualTestContext) -> Option<String> {
    modal.read_with(visual, |modal, _| modal.url().map(str::to_owned))
}

#[gpui::test]
fn checks_make_the_link_and_the_buttons_copy_and_open_it(cx: &mut TestAppContext) {
    let ninja = Arc::new(FakeNinja::default());
    let Some(DialogShell {
        _fixture,
        modal,
        visual,
        ..
    }) = open_with_build("similar_builds_link", &ninja, cx)
    else {
        return;
    };

    // The groups without a filter do not show.
    for selector in [
        "similar-builds-check-Classes-Juggernaut",
        "similar-builds-check-skill-Cleave",
        "similar-builds-check-support-Cleave/Brutality Support",
        "similar-builds-check-support-Leap Slam/Brutality Support",
    ] {
        assert!(visual.debug_bounds(selector).is_some(), "{selector} shows");
    }
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/poe1/builds/covens?class=Juggernaut"),
        "the current league and the class are chosen"
    );

    // A support belongs to one skill, and checks it.
    click(
        "similar-builds-check-support-Cleave/Brutality Support",
        visual,
    );
    click("similar-builds-check-Classes-Juggernaut", visual);
    let expected = "https://poe.ninja/poe1/builds/covens?skills=Cleave\
        &linkedgems-Cleave=Brutality%20Support";
    assert_eq!(url(&modal, visual).as_deref(), Some(expected));

    click("similar-builds-copy", visual);
    let copied = visual.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(expected));
    click("similar-builds-open", visual);
    assert_eq!(visual.opened_url().as_deref(), Some(expected));
    assert_eq!(league_error(&modal, visual), None);
    assert_eq!(
        modal.read_with(visual, |modal, _| modal.error().map(str::to_owned)),
        None
    );
}

#[gpui::test]
fn an_item_and_a_skill_with_the_same_name_have_separate_checkboxes(cx: &mut TestAppContext) {
    let ninja = Arc::new(FakeNinja::default());
    let item = "</Skills><Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\nCleave\nIron Ring\
        </Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>";
    let xml = BUILD_XML.replace("</Skills>", item);
    let Some(DialogShell {
        _fixture,
        modal,
        visual,
        ..
    }) = open_with_xml("similar_builds_names", &xml, &ninja, cx)
    else {
        return;
    };
    click("similar-builds-check-Uniques-Cleave", visual);
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/poe1/builds/covens?class=Juggernaut&items=Cleave")
    );
    click("similar-builds-check-skill-Cleave", visual);
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/poe1/builds/covens?class=Juggernaut&allskills=Cleave&items=Cleave")
    );
}

#[gpui::test]
fn a_chosen_league_makes_the_link_and_each_dialog_starts_with_the_current_league(
    cx: &mut TestAppContext,
) {
    let ninja = Arc::new(FakeNinja::default());
    let Some(DialogShell {
        _fixture,
        app,
        modal,
        visual,
    }) = open_with_build("similar_builds_league", &ninja, cx)
    else {
        return;
    };
    assert_eq!(league(&modal, visual).as_deref(), Some("covens"));

    choose_league(&modal, 1, visual);
    assert_eq!(league(&modal, visual).as_deref(), Some("covenshc"));
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/poe1/builds/covenshc?class=Juggernaut")
    );
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();

    let Some(reopened) = open_dialog(&app, visual) else {
        return;
    };
    assert_eq!(league(&reopened, visual).as_deref(), Some("covens"));
    assert_eq!(
        ninja.fetches(),
        1,
        "the dialogs share one fetch of the list"
    );
}

#[gpui::test]
fn a_failed_league_list_shows_the_error_and_only_standard(cx: &mut TestAppContext) {
    let ninja = Arc::new(FakeNinja {
        fails: true,
        ..FakeNinja::default()
    });
    let Some(DialogShell {
        _fixture,
        app,
        modal,
        visual,
    }) = open_with_build("similar_builds_league_error", &ninja, cx)
    else {
        return;
    };
    let error = league_error(&modal, visual);
    assert_eq!(
        error.as_deref(),
        Some("couldn't load leagues from poe.ninja: request timed out")
    );
    let leagues = modal.read_with(visual, |modal, _| modal.leagues().to_vec());
    assert_eq!(leagues, [BuildLeague::new("Standard", "standard")]);
    assert_eq!(league(&modal, visual).as_deref(), Some("standard"));
    assert_eq!(
        url(&modal, visual).as_deref(),
        Some("https://poe.ninja/poe1/builds/standard?class=Juggernaut")
    );
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();

    let Some(_reopened) = open_dialog(&app, visual) else {
        return;
    };
    assert_eq!(ninja.fetches(), 2, "the next dialog fetches the list again");
}

#[gpui::test]
fn only_the_filters_scroll_in_a_short_window(cx: &mut TestAppContext) {
    let ninja = Arc::new(FakeNinja::default());
    let Some(DialogShell {
        _fixture, visual, ..
    }) = open_with_build("similar_builds_scroll", &ninja, cx)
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
    let ninja = Arc::new(FakeNinja::default());
    let _sessions = init_app(&fixture, data_dir, sites(&ninja), cx);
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
            .debug_bounds("similar-builds-check-Classes-Marauder")
            .is_some()
    );
    assert!(
        second
            .debug_bounds("similar-builds-check-Classes-Juggernaut")
            .is_none()
    );
    choose_league(&modal, 2, second);
    assert_eq!(
        url(&modal, second).as_deref(),
        Some("https://poe.ninja/poe1/builds/standard?class=Marauder")
    );

    let first = &mut VisualTestContext::from_window(first_window, cx);
    let Some(modal) = open_dialog(&first_app, first) else {
        return;
    };
    assert_eq!(
        url(&modal, first).as_deref(),
        Some("https://poe.ninja/poe1/builds/covens?class=Juggernaut"),
        "each dialog starts with the current league"
    );
    assert_eq!(ninja.fetches(), 1, "all windows share the league list");
}
