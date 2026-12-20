//! Import form state across tab switches and link downloads.

use gpui::TestAppContext;
use pob_desktop::TabId;
use pob_desktop::tabs::import::ImportTab;
use pob_desktop::tabs::import::mode::ImportMode;
use pob_desktop::widgets::import_code::{ImportCodeBox, ImportCodeEvent, ImportedCode};

use super::{OTHER_XML, code_state, enter_code, open_import, show_import};
use crate::support::app::new_fixture;

#[gpui::test]
fn leaving_the_tab_resets_the_import_form(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_form_reset") else {
        return;
    };
    let (app, _, tab, cx) = open_import(&fixture, cx);
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::Comparison, cx));
    enter_code(&tab, OTHER_XML, cx);
    assert!(code_state(&tab, cx).1);

    app.update(cx, |app, cx| app.select_tab(TabId::Notes, cx));
    show_import(&app, cx);
    assert_eq!(code_state(&tab, cx), (String::new(), false));
    assert_eq!(tab.read_with(cx, ImportTab::mode), ImportMode::New);
    assert!(tab.read_with(cx, |tab, cx| {
        tab.code_box().read(cx).area().read(cx).text().is_empty()
    }));
}

#[gpui::test]
fn link_completion_uses_the_mode_at_submit(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_link_mode") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    let link = "https://pobb.in/abc";
    enter_code(&tab, link, cx);
    let code_box = tab.read_with(cx, |tab, _| tab.code_box().clone());
    cx.update(|_, cx| {
        tab.update(cx, |tab, cx| {
            tab.choose_mode(ImportMode::Comparison, cx);
            tab.submit_import(cx);
            assert!(tab.code_box().read(cx).fetching());
            tab.choose_mode(ImportMode::New, cx);
        });
        // Deliver a local result before the network task can run.
        code_box.update(cx, ImportCodeBox::cancel_download);
        code_box.update(cx, |_, cx| {
            cx.emit(ImportCodeEvent::Read(ImportedCode {
                code: OTHER_XML.to_owned(),
                import_link: Some(link.to_owned()),
            }));
        });
    });
    cx.run_until_parked();

    let labels = session.read_with(cx, |session, _| {
        session
            .build_session()
            .compare_view()
            .map(|view| view.labels)
    });
    assert_eq!(labels.ok(), Some(vec!["Imported comparison".to_owned()]));
    assert_eq!(
        session.read_with(cx, |session, _| session.build().map(|build| build.level)),
        Some(1)
    );
}

#[gpui::test]
fn leaving_the_tab_cancels_a_link_download(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_link_leave") else {
        return;
    };
    let (app, _, tab, cx) = open_import(&fixture, cx);
    enter_code(&tab, "https://pobb.in/abc", cx);
    cx.update(|_, cx| {
        tab.update(cx, ImportTab::submit_import);
        assert!(tab.read(cx).code_box().read(cx).fetching());
        app.update(cx, |app, cx| app.select_tab(TabId::Notes, cx));
    });
    assert!(tab.read_with(cx, |tab, cx| {
        let code = tab.code_box().read(cx);
        !code.fetching() && code.input().is_empty()
    }));
}
