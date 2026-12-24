//! Links of the `pob:` and `pob2:` protocol handler. A link opens its build at once in a new tab
//! (or reuses a window with only an empty, unmodified build), with no dialog or progress toast; an
//! error shows as an error toast.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::{AnyWindowHandle, App, Entity, TestAppContext, VisualTestContext};
use pob_build::{BuildLinkSource, ImportTarget, OldVersion};
use pob_core::Game;
use pob_desktop::home::builds::import::opened_link::{OpenedLinkImport, OpenedLinkQueue};
use pob_desktop::{DesktopApp, SessionController};
use pob_fixtures::DesktopFixture;
use pob_session::assets::AssetStore;
use pob_session::import::{OpenedLinks, TransferError};
use pob_session::{SessionError, SessionKind, Sessions};
use rubigo::Toasts;

use super::{OTHER_XML, POE1_XML, POE2_XML, open_shell, write_both_games};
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
                let BuildLinkSource::Code(url) = link.source else {
                    return Err(SessionError::NotBuildLink);
                };
                downloads
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(url);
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
    window: AnyWindowHandle,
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
        let window = visual.update(|window, _| window.window_handle());
        let link = app.read_with(visual, |app, _| app.opened_link().clone());
        Shell {
            window,
            app,
            session,
            link,
            cx: visual,
        }
    }

    fn start<'a>(
        label: &str,
        site: &FakeSite,
        links: &[&str],
        cx: &'a mut TestAppContext,
    ) -> Option<(DesktopFixture, OpenedLinks, Shell<'a>)> {
        let fixture = new_fixture(label)?;
        let queue = site.queue(links, cx);
        let shell = Shell::open(&fixture, cx);
        Some((fixture, queue, shell))
    }

    fn level(&mut self) -> Option<u32> {
        self.session.read_with(self.cx, |session, _| {
            session.build().map(|build| build.level)
        })
    }

    fn notes(&mut self) -> String {
        self.session.read_with(self.cx, |session, _| {
            session.build().map_or_default(|build| build.notes.clone())
        })
    }

    fn deliver(&mut self, queue: &OpenedLinks, uri: &str) {
        self.cx.update(|window, cx| {
            assert!(window.is_window_active());
            queue.push([uri]);
            OpenedLinkQueue::notify(cx);
        });
        self.cx.run_until_parked();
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

/// Checks that a second `DesktopApp` tab opened alongside `first`, is active, shows no modal and
/// only the notice of the import, and holds a build at `expected_level`.
fn assert_opened_tab(first: AnyWindowHandle, expected_level: u32, cx: &mut TestAppContext) {
    let windows = cx.windows();
    assert_eq!(windows.len(), 2, "a new tab opens for the link");
    let second = windows
        .into_iter()
        .find(|handle| *handle != first)
        .and_then(|handle| handle.downcast::<DesktopApp>());
    assert!(second.is_some(), "the new tab is a DesktopApp window");
    let Some(second) = second else {
        return;
    };
    assert_eq!(
        cx.read(App::active_window),
        Some(second.into()),
        "the new tab is active"
    );
    let mut second_cx = VisualTestContext::from_window(second.into(), cx);
    second_cx.run_until_parked();
    let second_app = second
        .root(&mut second_cx)
        .unwrap_or_else(|_| unreachable!("the second window is open"));
    let second_session = second_app.read_with(&second_cx, |app, _| app.session().clone());
    assert_eq!(
        second_session.read_with(&second_cx, |s, _| s.build().map(|b| b.level)),
        Some(expected_level),
        "the new tab has the imported build"
    );
    assert!(!second_app.read_with(&second_cx, DesktopApp::has_open_modal));
    let second_toasts: Vec<_> = second_cx.update(|window, cx| {
        Toasts::messages(window.window_handle().window_id(), cx)
            .into_iter()
            .map(String::from)
            .collect()
    });
    let level = format!("level {expected_level}.");
    assert!(
        matches!(second_toasts.as_slice(), [toast] if toast.ends_with(&level)),
        "only the notice of the import: {second_toasts:?}"
    );
}

#[gpui::test]
fn a_link_that_opened_the_app_opens_its_build_with_no_dialog(cx: &mut TestAppContext) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) = Shell::start(
        "import_opened_link",
        &site,
        &["pob://pobbin/old", NINJA_LINK],
        cx,
    ) else {
        return;
    };

    let first = shell.window;
    shell.assert_no_prompt();
    assert_eq!(shell.level(), Some(42), "the build of the link is open");
    assert_eq!(
        site.downloads(),
        [
            "https://poe.ninja/poe1/pob/raw/overview/code?account=heygyus-0416&name=RESURRECTTTTT&overview=covens&type=exp"
        ],
        "only the newest link downloads, with its query"
    );
    assert_eq!(shell.toasts(), ["Imported PoE 1 Marauder, level 42."]);
    assert!(queue.take().is_empty(), "the app took every waiting link");
    assert_eq!(
        cx.windows(),
        [first],
        "startup with an empty build reuses the window"
    );
}

#[gpui::test]
fn a_link_at_startup_with_a_saved_last_build_opens_a_tab_for_the_link(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_opened_link_saved_startup") else {
        return;
    };
    let prior = Sessions::new(fixture.root(), AssetStore::default());
    let (_, prior_session) = prior.open(SessionKind::Window, Game::Poe1);
    let imported =
        prior_session.import_build_to(POE1_XML, ImportTarget::New, None, OldVersion::Ask);
    assert!(imported.is_ok(), "{imported:?}");
    let saved = prior_session.save_build("Saved");
    assert!(saved.is_ok(), "{saved:?}");

    let site = FakeSite::default();
    let _queue = site.queue(&[NINJA_LINK], cx);
    let mut shell = Shell::open(&fixture, cx);
    let first = shell.window;

    shell.assert_no_prompt();
    assert_eq!(
        shell.level(),
        Some(90),
        "the first tab keeps the saved build"
    );
    assert_eq!(shell.toasts(), Vec::<String>::new());
    assert_opened_tab(first, 42, cx);
}

#[gpui::test]
fn a_link_with_only_the_empty_startup_build_reuses_that_window(cx: &mut TestAppContext) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_empty", &site, &[], cx)
    else {
        return;
    };
    let before = shell.level();
    let first = shell.window;

    shell.deliver(&queue, "pob2://pobbin/abc");
    shell.assert_no_prompt();
    assert_ne!(shell.level(), before);
    assert_eq!(
        shell.level(),
        Some(90),
        "the PoE 2 build of the link is open"
    );
    assert_eq!(shell.toasts(), ["Imported PoE 2 Sorceress, level 90."]);
    assert_eq!(site.downloads(), ["https://pobb.in/pob/abc"]);
    assert_eq!(queue.take(), Vec::<String>::new());
    assert_eq!(
        cx.windows(),
        [first],
        "an empty unmodified startup build reuses the window"
    );
}

#[gpui::test]
fn a_link_after_a_game_switch_reuses_the_empty_window(cx: &mut TestAppContext) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_game_switch", &site, &[], cx)
    else {
        return;
    };
    let first = shell.window;
    shell.app.update(shell.cx, |app, cx| {
        app.request_switch_game(Game::Poe2, cx);
    });
    shell.cx.run_until_parked();

    shell.deliver(&queue, "pob2://pobbin/abc");
    shell.assert_no_prompt();
    assert_eq!(shell.level(), Some(90), "the build of the link is open");
    assert_eq!(
        cx.windows(),
        [first],
        "the empty build of the other game reuses the window"
    );
}

#[gpui::test]
fn a_link_leaves_a_window_with_unsaved_work_in_the_other_game(cx: &mut TestAppContext) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_kept_build", &site, &[], cx)
    else {
        return;
    };
    let first = shell.window;
    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(|session| session.update_notes("Draft".to_owned()), cx);
    });
    shell.app.update(shell.cx, |app, cx| {
        app.request_switch_game(Game::Poe2, cx);
    });
    shell.cx.run_until_parked();
    let level = shell.level();

    shell.deliver(&queue, "pob2://pobbin/abc");
    shell.assert_no_prompt();
    assert_eq!(shell.level(), level, "the window keeps its builds");
    let windows = cx.windows();
    assert_eq!(windows.len(), 2);
    assert!(windows.contains(&first));
}

#[gpui::test]
fn a_link_after_close_build_reuses_the_window_and_closes_the_builds_home(cx: &mut TestAppContext) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_closed", &site, &[NINJA_LINK], cx)
    else {
        return;
    };
    let first = shell.window;
    assert_eq!(shell.level(), Some(42));
    let app = shell.app.clone();
    shell.cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.request_close_build(window, cx);
            app.discard_pending_guard(window, cx);
        });
    });
    shell.cx.run_until_parked();
    assert!(app.read_with(shell.cx, |app, _| app.is_builds_home_open()));
    assert_ne!(shell.level(), Some(42), "the closed build is gone");

    shell.deliver(&queue, "pob2://pobbin/abc");
    shell.assert_no_prompt();
    assert_eq!(shell.level(), Some(90), "the build of the link is open");
    assert!(!app.read_with(shell.cx, |app, _| app.is_builds_home_open()));
    assert_eq!(cx.windows(), [first], "the empty window is reused");
}

#[gpui::test]
fn a_link_while_a_modified_build_is_open_adds_a_tab_and_keeps_the_modified_build(
    cx: &mut TestAppContext,
) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_modified", &site, &[], cx)
    else {
        return;
    };
    let first = shell.window;
    let before_level = shell.level();

    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(
            |session| session.update_notes("Unsaved work".to_owned()),
            cx,
        );
    });
    shell.cx.run_until_parked();
    assert!(shell.session.read_with(shell.cx, |s, _| s.is_dirty()));

    shell.deliver(&queue, "pob2://pobbin/abc");
    shell.assert_no_prompt();
    assert_eq!(shell.level(), before_level);
    assert_eq!(shell.notes(), "Unsaved work");
    assert!(shell.session.read_with(shell.cx, |s, _| s.is_dirty()));
    assert_eq!(shell.toasts(), Vec::<String>::new());
    assert_eq!(site.downloads(), ["https://pobb.in/pob/abc"]);
    assert_eq!(queue.take(), Vec::<String>::new());
    assert_opened_tab(first, 90, cx);
}

#[gpui::test]
fn a_failed_download_shows_a_toast_and_keeps_the_build(cx: &mut TestAppContext) {
    let site = FakeSite::failing(400);
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_failed", &site, &[], cx)
    else {
        return;
    };
    let before = shell.level();
    let first = shell.window;

    shell.deliver(&queue, NINJA_LINK);
    shell.assert_no_prompt();
    assert_eq!(shell.level(), before);
    assert_eq!(
        shell.toasts(),
        ["Couldn't open build link\npoe.ninja: site returned HTTP 400"]
    );
    assert_eq!(cx.windows(), [first], "a failed link opens no tab");
}

#[gpui::test]
fn a_later_link_of_an_unknown_site_shows_a_toast_when_the_window_gets_the_focus(
    cx: &mut TestAppContext,
) {
    let site = FakeSite::default();
    let Some((_fixture, queue, mut shell)) =
        Shell::start("import_opened_link_later", &site, &[], cx)
    else {
        return;
    };
    let first = shell.window;

    queue.push(["pob://example/abc"]);
    shell.cx.deactivate_window();
    shell.cx.update(|window, _| window.activate_window());
    shell.cx.run_until_parked();
    shell.assert_no_prompt();
    assert_eq!(site.downloads(), Vec::<String>::new());
    let toasts = shell.toasts();
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    assert!(
        toasts[0].starts_with("Couldn't open build link\n"),
        "{toasts:?}"
    );
    assert_eq!(cx.windows(), [first], "an unknown site opens no tab");
}
