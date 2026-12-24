//! GPUI interaction tests of the Overview page: when it opens, what its buttons open, its columns,
//! and the card of an item.

use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_desktop::{DesktopApp, Page, SessionController, StartupBuild, TabId};
use pob_fixtures::DesktopFixture;

use crate::import::active_page;
use crate::items::ITEMS_XML;
use crate::shell::agents::{AgentWindow, notify_agent_change, open_agent_window};
use crate::shell::{click, seed_saved_build};
use crate::support::app::{
    init_app, new_fixture, offline, open_app_window, open_shell, write_both_games,
};

const OVERVIEW: Option<Page> = Some(Page::Tab(TabId::Overview));
const TREE: Option<Page> = Some(Page::Tab(TabId::Tree));

/// A shell that shows the overview of the imported [`ITEMS_XML`].
struct Overview<'a> {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: &'a mut VisualTestContext,
    _fixture: DesktopFixture,
}

fn open_overview<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<Overview<'a>> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    let (app, session, cx) = open_shell(&fixture, data_dir, cx);
    session.update(cx, |session, cx| {
        session.import_build(ITEMS_XML.to_owned(), ImportTarget::New, None, cx);
    });
    cx.run_until_parked();
    assert_eq!(active_page(&app, cx), OVERVIEW);
    let _ = cx.refresh();
    Some(Overview {
        app,
        session,
        cx,
        _fixture: fixture,
    })
}

impl Overview<'_> {
    fn is_shown(&mut self, selector: &'static str) -> bool {
        let _ = self.cx.refresh();
        self.cx.debug_bounds(selector).is_some()
    }
}

#[gpui::test]
fn a_saved_build_opens_on_the_overview_and_a_new_build_on_the_tree(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("overview_saved_build") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir.clone(), cx);
    assert_eq!(active_page(&app, visual), TREE, "the build is empty");
    seed_saved_build(&fixture, &data_dir, Game::Poe1, Some(42), "Saved");

    for page in [TabId::Tree, TabId::Notes] {
        app.update(visual, |app, cx| app.select_tab(page, cx));
        session.update(visual, |session, cx| {
            session.load_saved_build("Saved".to_owned(), true, |_, _| {}, cx);
        });
        visual.run_until_parked();
        assert_eq!(active_page(&app, visual), OVERVIEW);
    }

    app.update(visual, DesktopApp::request_new_build);
    visual.run_until_parked();
    assert_eq!(active_page(&app, visual), TREE);

    app.update_in(visual, DesktopApp::request_close_build);
    visual.run_until_parked();
    assert_eq!(
        active_page(&app, visual),
        Some(Page::Builds),
        "the empty build does not cover the library"
    );
}

#[gpui::test]
fn the_last_build_opens_on_the_overview_at_startup(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("overview_startup") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_saved_build(&fixture, &data_dir, Game::Poe1, Some(42), "Saved");
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let (app, _, visual) = open_app_window(Game::Poe1, StartupBuild::LastBuild, cx);
    assert_eq!(active_page(&app, visual), OVERVIEW);
}

#[gpui::test]
fn an_edit_and_an_undo_keep_the_page(cx: &mut TestAppContext) {
    let Some(overview) = open_overview("overview_undo", cx) else {
        return;
    };
    let Overview {
        app, session, cx, ..
    } = overview;
    app.update(cx, |app, cx| app.select_tab(TabId::Notes, cx));
    session.update(cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    cx.run_until_parked();
    session.update(cx, SessionController::undo);
    cx.run_until_parked();
    assert_eq!(active_page(&app, cx), Some(Page::Tab(TabId::Notes)));
}

#[gpui::test]
fn a_build_that_an_agent_imports_keeps_the_page(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("overview_agent") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let opened = open_agent_window(&sessions, cx);
    assert!(opened.is_ok(), "{:?}", opened.as_ref().err());
    let Ok(AgentWindow {
        app,
        visual,
        session,
        ..
    }) = opened
    else {
        return;
    };
    let before = active_page(&app, visual);
    let imported = session.import_build(ITEMS_XML);
    assert!(imported.is_ok(), "{imported:?}");
    notify_agent_change(&session, "Agent import", Vec::new());
    visual.run_until_parked();
    let level = app.read_with(visual, |app, cx| {
        app.session().read(cx).build().map(|build| build.level)
    });
    assert_eq!(level, Some(50));
    assert_eq!(active_page(&app, visual), before);
}

#[gpui::test]
fn the_buttons_of_the_panels_open_the_pages(cx: &mut TestAppContext) {
    let Some(mut overview) = open_overview("overview_buttons", cx) else {
        return;
    };
    for (button, tab) in [
        ("overview-open-calcs", TabId::Calcs),
        ("overview-open-skill", TabId::Skills),
        ("overview-open-gear", TabId::Items),
        ("overview-gear-Ring 1", TabId::Items),
    ] {
        overview
            .app
            .update(overview.cx, |app, cx| app.select_tab(TabId::Overview, cx));
        overview.cx.run_until_parked();
        assert!(overview.is_shown(button), "{button} shows");
        click(overview.cx, button);
        assert_eq!(
            active_page(&overview.app, overview.cx),
            Some(Page::Tab(tab)),
            "{button}"
        );
    }
    let edited = overview.session.read_with(overview.cx, |session, _| {
        let item = session.build().and_then(|build| build.display_item.clone());
        item.and_then(|item| item.saved_id)
    });
    assert_eq!(edited, Some(1), "a click on an item edits it");
}

#[gpui::test]
fn the_page_follows_each_edit(cx: &mut TestAppContext) {
    let Some(mut overview) = open_overview("overview_edit", cx) else {
        return;
    };
    assert!(overview.is_shown("overview-gear-Ring 1"));
    assert!(!overview.is_shown("overview-gear-Ring 2"));
    overview.session.update(overview.cx, |session, cx| {
        session.run_edit(|session| session.equip_pool_item(3, "Ring 2"), cx);
    });
    overview.cx.run_until_parked();
    assert!(overview.is_shown("overview-gear-Ring 2"));
}

#[gpui::test]
fn a_hovered_item_shows_its_card(cx: &mut TestAppContext) {
    let Some(mut overview) = open_overview("overview_hover", cx) else {
        return;
    };
    let bounds = overview.cx.debug_bounds("overview-gear-Ring 1");
    assert!(bounds.is_some());
    let Some(bounds) = bounds else {
        return;
    };
    assert!(!overview.is_shown("overview-item-card-explicit-0-text"));
    overview
        .cx
        .simulate_mouse_move(bounds.center(), None, Modifiers::none());
    overview.cx.executor().advance_clock(Duration::from_secs(1));
    overview.cx.run_until_parked();
    assert!(overview.is_shown("overview-item-card-explicit-0-text"));
}

#[gpui::test]
fn the_panels_are_in_one_column_in_a_narrow_window(cx: &mut TestAppContext) {
    let Some(overview) = open_overview("overview_columns", cx) else {
        return;
    };
    let cx = overview.cx;
    for (width, is_beside) in [(1280., true), (1000., false)] {
        cx.simulate_resize(size(px(width), px(900.)));
        cx.run_until_parked();
        let _ = cx.refresh();
        let calcs = cx.debug_bounds("overview-open-calcs");
        let skill = cx.debug_bounds("overview-open-skill");
        let (Some(calcs), Some(skill)) = (calcs, skill) else {
            assert!(calcs.is_some() && skill.is_some(), "the panels show");
            return;
        };
        assert_eq!(skill.right() > calcs.right() + px(9.), is_beside, "{width}");
        assert!(skill.right() <= px(width), "no panel is cut off");
    }
}

#[gpui::test]
fn a_build_without_game_data_shows_what_it_knows(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("overview_without_data") else {
        return;
    };
    let missing = fixture.root().join("missing");
    let (app, session, visual) = open_shell(&fixture, missing, cx);
    session.update(visual, |session, cx| {
        session.import_build(ITEMS_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Overview, cx));
    visual.run_until_parked();
    let _ = visual.refresh();
    for shown in ["overview-uncalculated", "overview-problem-0"] {
        assert!(visual.debug_bounds(shown).is_some(), "{shown}");
    }
    assert!(visual.debug_bounds("overview-main-damage").is_none());
    click(visual, "overview-open-builds");
    assert_eq!(active_page(&app, visual), Some(Page::Builds));
}
