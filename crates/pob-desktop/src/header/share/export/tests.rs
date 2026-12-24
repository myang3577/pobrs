//! The upload of the code to pobb.in, its link, and its errors.

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext};
use pob_session::SessionError;
use pob_session::import::{SHARE_SITE, TransferError};
use rubigo::Toasts;

use crate::header::HeaderPopover;
use crate::header::share::SharePanel;
use crate::tabs::test_shell::{TestShell, open_test_shell};

const LINK: &str = "https://pobb.in/xz9HuGz0QQKc";

/// The open share popover with the code of the build.
fn shared(shell: &mut TestShell<'_>) -> (Entity<SharePanel>, String) {
    shell.app.update_in(shell.cx, |app, window, cx| {
        app.open_header_popover(HeaderPopover::Share, window, cx);
    });
    shell.cx.run_until_parked();
    let share = shell
        .app
        .read_with(shell.cx, |app, cx| app.header().read(cx).share().clone());
    let code = share.read_with(shell.cx, SharePanel::share_code);
    assert!(code.as_ref().is_some_and(|code| !code.is_empty()));
    (share, code.unwrap_or_default())
}

fn code_field(share: &Entity<SharePanel>, shell: &mut TestShell<'_>) -> String {
    share.read_with(shell.cx, |share, cx| {
        share.code_field.read(cx).text().to_string()
    })
}

#[gpui::test]
fn share_uploads_the_code_then_copies_and_shows_the_link(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_link", (1512., 827.), cx) else {
        return;
    };
    let (share, code) = shared(&mut shell);
    assert!(share.read_with(shell.cx, SharePanel::can_share));

    let uploaded = Arc::new(Mutex::new(Vec::new()));
    let sent = Arc::clone(&uploaded);
    share.update(shell.cx, |share, cx| {
        share.share_with(
            move |code| {
                if let Ok(mut sent) = sent.lock() {
                    sent.push(code.to_owned());
                }
                Ok(LINK.to_owned())
            },
            cx,
        );
    });
    assert!(share.read_with(shell.cx, |share, _| share.is_sharing()));
    assert!(
        !share.read_with(shell.cx, SharePanel::can_share),
        "one upload"
    );
    shell.cx.run_until_parked();

    assert_eq!(
        uploaded.lock().map(|sent| sent.clone()).ok(),
        Some(vec![code])
    );
    assert!(!share.read_with(shell.cx, |share, _| share.is_sharing()));
    assert_eq!(
        shell.cx.read_from_clipboard().and_then(|item| item.text()),
        Some(LINK.to_owned())
    );
    assert_eq!(code_field(&share, &mut shell), LINK);
    let toasts = shell
        .cx
        .update(|window, cx| Toasts::messages(window.window_handle().window_id(), cx));
    assert_eq!(toasts, [format!("Build link copied to clipboard: {LINK}")]);
    assert!(
        !share.read_with(shell.cx, SharePanel::can_share),
        "a link is not uploaded again"
    );
}

#[gpui::test]
fn a_failed_upload_shows_the_error_and_keeps_the_code(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_error", (1512., 827.), cx) else {
        return;
    };
    let (share, code) = shared(&mut shell);
    shell
        .cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("before".to_owned()));
    share.update(shell.cx, |share, cx| {
        share.share_with(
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
    assert_eq!(error, "Couldn't share build: pobb.in: request timed out");
    assert_eq!(code_field(&share, &mut shell), code);
    assert_eq!(
        shell.cx.read_from_clipboard().and_then(|item| item.text()),
        Some("before".to_owned())
    );
    assert!(
        share.read_with(shell.cx, SharePanel::can_share),
        "Share can try again"
    );
}

#[gpui::test]
fn a_link_of_a_build_that_changed_does_not_show(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("import_share_stale", (1512., 827.), cx) else {
        return;
    };
    let (share, _) = shared(&mut shell);
    share.update(shell.cx, |share, cx| {
        share.share_with(|_| Ok(LINK.to_owned()), cx);
    });
    shell.session.update(shell.cx, |session, cx| {
        session.set_build_header(Some(20), None, cx);
    });
    shell.cx.run_until_parked();

    let shown = code_field(&share, &mut shell);
    assert_ne!(shown, LINK);
    assert_eq!(
        Some(shown),
        share.read_with(shell.cx, SharePanel::share_code),
        "the code of the changed build"
    );
}
