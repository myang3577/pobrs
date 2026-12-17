//! Links of the `pob:` and `pob2:` protocol handler.

use gpui::TestAppContext;
use pob_desktop::tabs::import::opened_link::OpenedLinkQueue;
use pob_fixtures::DesktopFixture;
use pob_workbench::import::OpenedLinks;

use super::{open_shell, write_both_games};
use pob_desktop::DesktopApp;

fn queue(links: &[&str], cx: &mut TestAppContext) -> OpenedLinks {
    let queue = OpenedLinks::default();
    queue.push(links.iter().copied());
    let global = queue.clone();
    cx.update(|cx| cx.set_global(OpenedLinkQueue(global)));
    queue
}

#[gpui::test]
fn asks_before_it_downloads_the_build_of_a_link_that_opened_the_app(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_opened_link") else {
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
    let Ok(fixture) = DesktopFixture::new("import_opened_link_later") else {
        return;
    };
    let queue = queue(&[], cx);
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let link = app.read_with(visual, |app, _| app.opened_link().clone());
    assert!(!link.read_with(visual, |link, _| link.is_open()));

    queue.push(["pob://example/abc"]);
    visual.deactivate_window();
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    assert!(
        link.read_with(visual, |link, _| link.is_open()),
        "a link that is not a build site link shows its error"
    );
}
