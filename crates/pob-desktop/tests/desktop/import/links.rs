//! Links of the `pob:` and `pob2:` protocol handler.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_desktop::tabs::import::opened_link::{OpenedLinkImport, OpenedLinkQueue};
use pob_fixtures::DesktopFixture;
use pob_session::import::OpenedLinks;

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;
use pob_desktop::DesktopApp;

fn queue(links: &[&str], cx: &mut TestAppContext) -> OpenedLinks {
    let queue = OpenedLinks::default();
    queue.push(links.iter().copied());
    let global = queue.clone();
    cx.update(|cx| cx.set_global(OpenedLinkQueue(global)));
    queue
}

fn open_with_empty_queue<'a>(
    fixture: &DesktopFixture,
    cx: &'a mut TestAppContext,
) -> (
    OpenedLinks,
    Entity<OpenedLinkImport>,
    &'a mut VisualTestContext,
) {
    let queue = queue(&[], cx);
    let data_dir = write_both_games(fixture);
    let (app, _, visual) = open_shell(fixture, data_dir, cx);
    let link = app.read_with(visual, |app, _| app.opened_link().clone());
    assert!(!link.read_with(visual, |link, _| link.is_open()));
    (queue, link, visual)
}

#[gpui::test]
fn asks_before_it_downloads_the_build_of_a_link_that_opened_the_app(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link") else {
        return;
    };
    let queue = queue(&["pob://pobbin/old", "pob://pobbin/abc"], cx);
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let link = app.read_with(visual, |app, _| app.opened_link().clone());
    assert!(link.read_with(visual, |link, _| link.is_open()));
    assert!(app.read_with(visual, DesktopApp::has_open_modal));
    assert!(queue.take().is_empty(), "the app took every waiting link");
}

#[gpui::test]
fn reads_a_later_link_when_the_window_gets_the_focus(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link_later") else {
        return;
    };
    let (queue, link, visual) = open_with_empty_queue(&fixture, cx);

    queue.push(["pob://example/abc"]);
    visual.deactivate_window();
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    assert!(
        link.read_with(visual, |link, _| link.is_open()),
        "a link that is not a build site link shows its error"
    );
}

#[gpui::test]
fn delivery_while_active_opens_the_link_dialog(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link_active") else {
        return;
    };
    let (queue, link, visual) = open_with_empty_queue(&fixture, cx);

    visual.update(|window, cx| {
        assert!(window.is_window_active());
        queue.push(["pob2://pobbin/abc"]);
        OpenedLinkQueue::notify(cx);
    });
    visual.run_until_parked();
    assert!(link.read_with(visual, |link, _| link.is_open()));
    assert_eq!(queue.take(), Vec::<String>::new());
}
