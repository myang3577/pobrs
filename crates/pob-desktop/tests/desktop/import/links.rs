//! Links of the `pob:` and `pob2:` protocol handler. A link opens its build at once, with no
//! dialog, and an error shows as a toast.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_desktop::tabs::import::opened_link::{OpenedLinkImport, OpenedLinkQueue};
use pob_desktop::{DesktopApp, SessionController};
use pob_fixtures::DesktopFixture;
use pob_session::SessionError;
use pob_session::import::{OpenedLinks, TransferError};
use rubigo::Toasts;

use super::{OTHER_XML, POE2_XML, open_shell, write_both_games};
use crate::support::app::new_fixture;

/// The link of the "Open in Path of Building" button of a poe.ninja character page.
const NINJA_LINK: &str =
    "pob://poeninja/overview/code?account=heygyus-0416&name=RESURRECTTTTT&overview=covens&type=exp";

/// A build site without the network. It records the addresses that the app would download.
#[derive(Clone, Default)]
struct FakeSite {
    downloads: Arc<Mutex<Vec<String>>>,
    /// The status of the answers. `None` answers with the build of the game of the link.
    error_status: Option<u16>,
}

impl FakeSite {
    /// A site that answers each download with `status`.
    fn failing(status: u16) -> Self {
        Self {
            error_status: Some(status),
            ..Self::default()
        }
    }

    fn downloads(&self) -> Vec<String> {
        self.downloads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Sets the queue of opened links with this site as their download.
    fn queue(&self, links: &[&str], cx: &mut TestAppContext) -> OpenedLinks {
        let queue = OpenedLinks::default();
        queue.push(links.iter().copied());
        let downloads = Arc::clone(&self.downloads);
        let error_status = self.error_status;
        let global = OpenedLinkQueue {
            links: queue.clone(),
            download: Arc::new(move |session, uri| {
                let link = session
                    .find_build_link(uri)?
                    .ok_or(SessionError::NotBuildLink)?;
                downloads
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(link.url);
                if let Some(status) = error_status {
                    return Err(SessionError::Download {
                        site: link.site,
                        source: TransferError::Status(status),
                    });
                }
                let build = if uri.starts_with("pob2:") {
                    POE2_XML
                } else {
                    OTHER_XML
                };
                Ok(build.to_owned())
            }),
        };
        cx.update(|cx| cx.set_global(global));
        queue
    }
}

struct Shell<'a> {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    link: Entity<OpenedLinkImport>,
    cx: &'a mut VisualTestContext,
}

impl Shell<'_> {
    fn open<'a>(fixture: &DesktopFixture, cx: &'a mut TestAppContext) -> Shell<'a> {
        let data_dir = write_both_games(fixture);
        let (app, session, visual) = open_shell(fixture, data_dir, cx);
        visual.run_until_parked();
        let link = app.read_with(visual, |app, _| app.opened_link().clone());
        Shell {
            app,
            session,
            link,
            cx: visual,
        }
    }

    fn level(&mut self) -> Option<u32> {
        self.session.read_with(self.cx, |session, _| {
            session.build().map(|build| build.level)
        })
    }

    fn toasts(&mut self) -> Vec<String> {
        self.cx.update(|window, cx| {
            Toasts::messages(window.window_handle().window_id(), cx)
                .into_iter()
                .map(String::from)
                .collect()
        })
    }

    /// Checks that no dialog asks about the link and that no download runs.
    fn assert_no_prompt(&mut self) {
        assert!(!self.app.read_with(self.cx, DesktopApp::has_open_modal));
        assert!(
            !self
                .link
                .read_with(self.cx, |link, _| link.is_downloading())
        );
    }
}

#[gpui::test]
fn a_link_that_opened_the_app_opens_its_build_with_no_dialog(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link") else {
        return;
    };
    let site = FakeSite::default();
    let queue = site.queue(&["pob://pobbin/old", NINJA_LINK], cx);
    let mut shell = Shell::open(&fixture, cx);

    shell.assert_no_prompt();
    assert_eq!(shell.level(), Some(42), "the build of the link is open");
    assert_eq!(
        site.downloads(),
        [
            "https://poe.ninja/poe1/pob/raw/overview/code?account=heygyus-0416&name=RESURRECTTTTT&overview=covens&type=exp"
        ],
        "only the newest link downloads, with its query"
    );
    assert_eq!(shell.toasts(), Vec::<String>::new());
    assert!(queue.take().is_empty(), "the app took every waiting link");
}

#[gpui::test]
fn a_link_while_the_app_runs_opens_its_build_with_no_dialog(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link_active") else {
        return;
    };
    let site = FakeSite::default();
    let queue = site.queue(&[], cx);
    let mut shell = Shell::open(&fixture, cx);
    let before = shell.level();

    shell.cx.update(|window, cx| {
        assert!(window.is_window_active());
        queue.push(["pob2://pobbin/abc"]);
        OpenedLinkQueue::notify(cx);
    });
    shell.cx.run_until_parked();
    shell.assert_no_prompt();
    assert_ne!(shell.level(), before);
    assert_eq!(
        shell.level(),
        Some(90),
        "the PoE 2 build of the link is open"
    );
    assert_eq!(site.downloads(), ["https://pobb.in/pob/abc"]);
    assert_eq!(queue.take(), Vec::<String>::new());
}

#[gpui::test]
fn a_failed_download_shows_a_toast_and_keeps_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link_failed") else {
        return;
    };
    let site = FakeSite::failing(400);
    let queue = site.queue(&[], cx);
    let mut shell = Shell::open(&fixture, cx);
    let before = shell.level();

    shell.cx.update(|_, cx| {
        queue.push([NINJA_LINK]);
        OpenedLinkQueue::notify(cx);
    });
    shell.cx.run_until_parked();
    shell.assert_no_prompt();
    assert_eq!(shell.level(), before);
    assert_eq!(
        shell.toasts(),
        ["The build link did not open\npoe.ninja: the site answered with status 400"]
    );
}

#[gpui::test]
fn a_later_link_of_an_unknown_site_shows_a_toast_when_the_window_gets_the_focus(
    cx: &mut TestAppContext,
) {
    let Some(fixture) = new_fixture("import_opened_link_later") else {
        return;
    };
    let site = FakeSite::default();
    let queue = site.queue(&[], cx);
    let mut shell = Shell::open(&fixture, cx);

    queue.push(["pob://example/abc"]);
    shell.cx.deactivate_window();
    shell.cx.update(|window, _| window.activate_window());
    shell.cx.run_until_parked();
    shell.assert_no_prompt();
    assert_eq!(site.downloads(), Vec::<String>::new());
    let toasts = shell.toasts();
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    assert!(
        toasts[0].starts_with("The build link did not open\n"),
        "{toasts:?}"
    );
}
