//! Share: the upload of the share code to pobb.in, its link, and its errors.

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext};
use pob_session::SessionError;
use pob_session::import::{SHARE_SITE, TransferError};

use crate::tabs::TabId;
use crate::tabs::import::ImportTab;
use crate::tabs::test_shell::{TestShell, open_test_shell};

const LINK: &str = "https://pobb.in/xz9HuGz0QQKc";

/// The Import tab with a generated share code.
fn generated(shell: &mut TestShell<'_>) -> (Entity<ImportTab>, String) {
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::import_tab(), cx));
    shell.cx.run_until_parked();
    let tab = shell
        .app
        .read_with(shell.cx, |app, _| app.import_tab().clone());
    tab.update(shell.cx, ImportTab::generate);
    shell.cx.run_until_parked();
    let code = tab.read_with(shell.cx, ImportTab::share_code);
    assert!(code.as_ref().is_some_and(|code| !code.is_empty()));
    (tab, code.unwrap_or_default())
}

fn code_field(tab: &Entity<ImportTab>, shell: &mut TestShell<'_>) -> String {
    tab.read_with(shell.cx, |tab, cx| {
        tab.code_field.read(cx).text().to_string()
    })
}

#[gpui::test]
fn share_uploads_the_code_then_copies_and_shows_the_link(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_link", (1512., 827.), cx) else {
        return;
    };
    let (tab, code) = generated(&mut shell);
    assert!(tab.read_with(shell.cx, ImportTab::can_share));

    let uploaded = Arc::new(Mutex::new(Vec::new()));
    let sent = Arc::clone(&uploaded);
    tab.update(shell.cx, |tab, cx| {
        tab.share_with(
            move |code| {
                if let Ok(mut sent) = sent.lock() {
                    sent.push(code.to_owned());
                }
                Ok(LINK.to_owned())
            },
            cx,
        );
    });
    assert!(tab.read_with(shell.cx, |tab, _| tab.is_sharing()));
    assert!(!tab.read_with(shell.cx, ImportTab::can_share), "one upload");
    shell.cx.run_until_parked();

    assert_eq!(
        uploaded.lock().map(|sent| sent.clone()).ok(),
        Some(vec![code])
    );
    assert!(!tab.read_with(shell.cx, |tab, _| tab.is_sharing()));
    assert_eq!(
        shell.cx.read_from_clipboard().and_then(|item| item.text()),
        Some(LINK.to_owned())
    );
    assert_eq!(code_field(&tab, &mut shell), LINK);
    let notice = shell.session.read_with(shell.cx, |session, _| {
        session.notice().unwrap_or_default().to_owned()
    });
    assert_eq!(notice, format!("Copied the link to the build: {LINK}"));
    assert!(
        !tab.read_with(shell.cx, ImportTab::can_share),
        "a link is not uploaded again"
    );

    tab.update(shell.cx, ImportTab::copy_code);
    assert_eq!(tab.read_with(shell.cx, ImportTab::share_code), None);
}

#[gpui::test]
fn a_failed_share_shows_the_error_and_keeps_the_code(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_error", (1512., 827.), cx) else {
        return;
    };
    let (tab, code) = generated(&mut shell);
    shell
        .cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("before".to_owned()));
    tab.update(shell.cx, |tab, cx| {
        tab.share_with(
            |_| {
                Err(SessionError::Upload {
                    site: SHARE_SITE,
                    source: TransferError::Timeout,
                })
            },
            cx,
        );
    });
    shell.cx.run_until_parked();

    let error = shell.session.read_with(shell.cx, |session, _| {
        session.error().unwrap_or_default().to_owned()
    });
    assert_eq!(
        error,
        "Could not share the build. pobb.in: the site took too long"
    );
    assert_eq!(code_field(&tab, &mut shell), code);
    assert_eq!(
        shell.cx.read_from_clipboard().and_then(|item| item.text()),
        Some("before".to_owned())
    );
    assert!(
        tab.read_with(shell.cx, ImportTab::can_share),
        "Share can try again"
    );
}

#[gpui::test]
fn a_link_of_a_build_that_changed_does_not_show(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_stale", (1512., 827.), cx) else {
        return;
    };
    let (tab, _) = generated(&mut shell);
    shell.session.update(shell.cx, |session, cx| {
        session.set_build_header(Some(20), "Marauder".to_owned(), None, None, cx);
    });
    shell.cx.run_until_parked();
    shell
        .cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("before".to_owned()));
    tab.update(shell.cx, |tab, cx| {
        tab.finish_share(Ok(LINK.to_owned()), cx);
    });

    assert_eq!(tab.read_with(shell.cx, ImportTab::share_code), None);
    assert_eq!(code_field(&tab, &mut shell), "");
    assert_eq!(
        shell.cx.read_from_clipboard().and_then(|item| item.text()),
        Some("before".to_owned())
    );
}
