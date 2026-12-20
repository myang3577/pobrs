//! Build sharing (Generate, Copy, Export Support).

use gpui::{Modifiers, TestAppContext};

use super::{notice, open_import};
use crate::support::app::new_fixture;
use pob_desktop::tabs::import::ImportTab;

#[gpui::test]
fn generates_a_code_that_copy_takes_and_a_change_makes_stale(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_share_code") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    assert_eq!(tab.read_with(cx, ImportTab::share_code), None);

    tab.update(cx, ImportTab::generate);
    cx.run_until_parked();
    let code = tab.read_with(cx, ImportTab::share_code);
    assert!(code.as_ref().is_some_and(|code| !code.is_empty()));
    assert_eq!(notice(&session, cx), "Exported the active build.");
    let field = tab.read_with(cx, |tab, cx| tab.code_field().read(cx).text().to_string());
    assert_eq!(Some(field), code);

    tab.update(cx, ImportTab::copy_code);
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), code);
    assert_eq!(
        tab.read_with(cx, ImportTab::share_code),
        None,
        "Copy empties the box"
    );

    tab.update(cx, ImportTab::generate);
    cx.run_until_parked();
    session.update(cx, |session, cx| {
        session.set_build_header(Some(20), "Marauder".to_owned(), None, None, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        tab.read_with(cx, ImportTab::share_code),
        None,
        "a change of the build makes the code stale"
    );
}

#[gpui::test]
fn export_support_is_a_setting_of_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_export_support") else {
        return;
    };
    let (_, session, _, cx) = open_import(&fixture, cx);
    assert!(session.read_with(cx, |session, _| {
        session.build().is_some_and(|b| !b.export_party)
    }));
    let checkbox = cx.debug_bounds("export-support");
    assert!(checkbox.is_some(), "Export Support is visible");
    let Some(checkbox) = checkbox else {
        return;
    };
    cx.simulate_click(checkbox.center(), Modifiers::default());
    cx.run_until_parked();
    let on = session.read_with(cx, |session, _| {
        session.build().is_some_and(|b| b.export_party)
    });
    assert!(on);
}
