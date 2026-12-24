//! The share popover: the code of the build, Copy, and the party support option.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_core::codec::decode_share_code;
use pob_desktop::DesktopApp;
use pob_desktop::header::HeaderPopover;
use pob_desktop::header::share::SharePanel;

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;

/// Opens the share popover of the header.
pub(crate) fn open_share(
    app: &Entity<DesktopApp>,
    cx: &mut VisualTestContext,
) -> Entity<SharePanel> {
    app.update_in(cx, |app, window, cx| {
        app.open_header_popover(HeaderPopover::Share, window, cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |app, cx| app.header().read(cx).share().clone())
}

fn level_in_code(share: &Entity<SharePanel>, cx: &mut VisualTestContext) -> Option<bool> {
    let code = share.read_with(cx, SharePanel::share_code)?;
    let xml = decode_share_code(&code).ok()?;
    Some(xml.contains("level=\"20\""))
}

#[gpui::test]
fn the_code_is_ready_and_follows_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("share_code") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, cx) = open_shell(&fixture, data_dir, cx);
    let share = open_share(&app, cx);
    let code = share.read_with(cx, SharePanel::share_code);
    assert!(code.as_ref().is_some_and(|code| !code.is_empty()));
    let field = share.read_with(cx, |share, cx| {
        share.code_field().read(cx).text().to_string()
    });
    assert_eq!(Some(field), code);

    share.update(cx, SharePanel::copy_code);
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), code);

    assert_eq!(level_in_code(&share, cx), Some(false));
    session.update(cx, |session, cx| {
        session.set_build_header(Some(20), None, cx);
    });
    cx.run_until_parked();
    assert_eq!(level_in_code(&share, cx), Some(true), "a new code");
}

#[gpui::test]
fn party_support_is_a_setting_of_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("share_party_support") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, cx) = open_shell(&fixture, data_dir, cx);
    open_share(&app, cx);
    let is_on = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| {
            session.build().is_some_and(|build| build.export_party)
        })
    };
    assert!(!is_on(cx));
    let checkbox = cx.debug_bounds("share-party-support");
    assert!(checkbox.is_some(), "the option is visible");
    let Some(checkbox) = checkbox else {
        return;
    };
    cx.simulate_click(checkbox.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(is_on(cx));
}

#[gpui::test]
fn save_file_writes_the_xml_and_keeps_the_unsaved_changes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("share_save_file") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let path = fixture.root().join("exported.xml");
    let (app, session, cx) = open_shell(&fixture, data_dir, cx);
    session.update(cx, |session, cx| {
        session.run_edit(|session| session.update_notes("Exported".to_owned()), cx);
    });
    let share = open_share(&app, cx);
    share.update(cx, SharePanel::save_file);
    let picked = path.clone();
    cx.simulate_new_path_selection(move |_| Some(picked.clone()));
    cx.run_until_parked();
    assert!(std::fs::read_to_string(path).is_ok_and(|xml| xml.contains("Exported")));
    assert!(session.read_with(cx, |session, _| session.is_dirty()));
    let notice = super::notice(&session, cx);
    assert!(notice.starts_with("Exported build XML"), "{notice}");
}
