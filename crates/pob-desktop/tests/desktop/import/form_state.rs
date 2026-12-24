//! The state of the import panel across pages and link downloads.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_desktop::TabId;
use pob_desktop::home::builds::import::ImportPanel;
use pob_desktop::home::builds::import::mode::ImportMode;
use pob_desktop::widgets::import_code::{ImportCodeBox, ImportCodeEvent, ImportedCode};

use super::{OTHER_XML, code_state, compared_labels, enter_code, open_import, show_import};
use crate::support::app::new_fixture;

#[gpui::test]
fn leaving_the_page_resets_the_import_panel(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_form_reset") else {
        return;
    };
    let (app, _, panel, cx) = open_import(&fixture, cx);
    panel.update(cx, |panel, cx| panel.choose_mode(ImportMode::Compare, cx));
    enter_code(&panel, OTHER_XML, cx);
    assert!(code_state(&panel, cx).1);

    app.update(cx, |app, cx| app.select_tab(TabId::Notes, cx));
    let panel = show_import(&app, cx);
    assert_eq!(code_state(&panel, cx), (String::new(), false));
    assert_eq!(panel.read_with(cx, ImportPanel::mode), ImportMode::New);
}

/// Gives the panel the build of `link` in place of the network.
fn deliver(panel: &Entity<ImportPanel>, link: &str, cx: &mut VisualTestContext) {
    let code_box = panel.read_with(cx, |panel, _| panel.code_box().clone());
    code_box.update(cx, ImportCodeBox::cancel_download);
    code_box.update(cx, |_, cx| {
        cx.emit(ImportCodeEvent::Read(ImportedCode {
            code: OTHER_XML.to_owned(),
            import_link: Some(link.to_owned()),
        }));
    });
}

#[gpui::test]
fn a_link_shows_its_build_before_the_import(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_link_preview") else {
        return;
    };
    let (_, session, panel, cx) = open_import(&fixture, cx);
    let link = "https://pobb.in/abc";
    enter_code(&panel, link, cx);
    let is_fetching =
        |cx: &mut VisualTestContext| panel.read_with(cx, |p, cx| p.code_box().read(cx).fetching());
    assert!(!is_fetching(cx), "the user can still type");

    deliver(&panel, link, cx);
    cx.run_until_parked();
    let level = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| session.build().map(|build| build.level))
    };
    let preview = panel.read_with(cx, |panel, _| panel.build_preview().cloned());
    assert_eq!(preview.and_then(|build| build.level), Some(42));
    assert_eq!(level(cx), Some(1), "nothing is imported");

    panel.update(cx, ImportPanel::submit);
    cx.run_until_parked();
    assert_eq!(level(cx), Some(42));
}

#[gpui::test]
fn enter_downloads_a_link_at_once_and_imports_its_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_link_enter") else {
        return;
    };
    let (_, session, panel, cx) = open_import(&fixture, cx);
    let link = "https://pobb.in/abc";
    enter_code(&panel, link, cx);
    panel.update(cx, |panel, cx| panel.choose_mode(ImportMode::Compare, cx));
    cx.update(|_, cx| {
        panel.update(cx, ImportPanel::submit);
        assert!(panel.read(cx).code_box().read(cx).fetching());
        // Deliver a local result before the network task can run.
        let code_box = panel.read(cx).code_box().clone();
        code_box.update(cx, |code_box, cx| {
            code_box.cancel_download(cx);
            cx.emit(ImportCodeEvent::Read(ImportedCode {
                code: OTHER_XML.to_owned(),
                import_link: Some(link.to_owned()),
            }));
        });
    });
    cx.run_until_parked();
    assert_eq!(compared_labels(&session, cx), ["Imported comparison"]);
}

#[gpui::test]
fn leaving_the_page_cancels_a_link_download(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_link_leave") else {
        return;
    };
    let (app, _, panel, cx) = open_import(&fixture, cx);
    enter_code(&panel, "https://pobb.in/abc", cx);
    let weak = panel.downgrade();
    cx.update(|_, cx| {
        panel.update(cx, ImportPanel::submit);
        assert!(panel.read(cx).code_box().read(cx).fetching());
    });
    drop(panel);
    app.update(cx, |app, cx| app.select_tab(TabId::Notes, cx));
    cx.run_until_parked();
    assert!(
        weak.upgrade().is_none(),
        "the panel and its download are gone"
    );
}
