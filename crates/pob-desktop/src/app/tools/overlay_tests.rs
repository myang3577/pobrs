//! Tests for the page of the overlay in the window of the app.

use gpui::TestAppContext;

use crate::actions::{CloseBuild, CopyObject, FocusSearch, OpenBuildList, Save, Undo};
use crate::atlas::tests::click;
use crate::rail::{Page, ToolId};
use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::windows::sessions;

impl TestShell<'_> {
    fn page(&self) -> Option<Page> {
        self.app.read_with(self.cx, |app, _| app.active_page())
    }
}

#[gpui::test]
fn the_rail_opens_the_page_and_the_build_stays_as_it_was(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("overlay_rail", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-skills");
    click(shell.cx, "rail-item-overlay");
    assert_eq!(shell.page(), Some(Page::Overlay));
    assert!(shell.cx.debug_bounds("overlay-page").is_some());
    assert!(shell.cx.debug_bounds("rail-build-pages").is_none());
    let title = shell.cx.window_title().unwrap_or_default();
    assert!(title.starts_with("Overlay · "), "{title}");

    click(shell.cx, "rail-item-build");
    assert_eq!(shell.page(), Some(Page::Tab(TabId::Skills)));
}

#[gpui::test]
fn the_commands_of_a_document_do_nothing_on_the_page(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("overlay_commands", (1280., 900.), cx) else {
        return;
    };
    shell.session.update(shell.cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    click(shell.cx, "rail-item-overlay");
    shell.cx.dispatch_action(Undo);
    shell.cx.dispatch_action(Save);
    shell.cx.dispatch_action(CopyObject);
    shell.cx.dispatch_action(FocusSearch);
    shell.cx.dispatch_action(CloseBuild);
    shell.cx.run_until_parked();
    assert_eq!(shell.page(), Some(Page::Overlay));
    let (level, dialog) = shell.app.read_with(shell.cx, |app, cx| {
        let session = app.session().read(cx);
        (
            session.build().map(|build| build.level),
            app.has_open_modal(cx),
        )
    });
    assert_eq!((level, dialog), (Some(42), false));

    shell.cx.dispatch_action(OpenBuildList);
    shell.cx.run_until_parked();
    assert_eq!(shell.page(), Some(Page::Builds));
}

#[gpui::test]
fn the_recording_takes_the_keys_of_the_app(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("overlay_app_keys", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-overlay");
    click(shell.cx, "overlay-key-wiki");
    shell.cx.simulate_keystrokes("secondary-1");
    assert_eq!(shell.page(), Some(Page::Overlay));
    shell.cx.simulate_keystrokes("secondary-1");
    assert_eq!(shell.page(), Some(Page::Tab(TabId::Tree)), "it recorded");
}

#[gpui::test]
fn a_row_that_is_not_complete_stays_while_another_page_shows(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("overlay_page_kept", (1280., 1000.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-overlay");
    click(shell.cx, "overlay-add-key");
    shell.cx.simulate_keystrokes("f2");
    click(shell.cx, "rail-item-atlas");
    let tool = shell.app.read_with(shell.cx, |app, _| app.active_tool());
    assert_eq!(tool, Some(ToolId::Atlas));
    click(shell.cx, "rail-item-overlay");
    click(shell.cx, "overlay-text-7");
    shell.cx.simulate_input("hi");
    shell.cx.simulate_keystrokes("enter");
    let settings = shell.cx.update(|_, cx| sessions(cx).overlay());
    assert_eq!(settings.chat_keys().len(), 8);
}

#[gpui::test]
fn a_text_applies_when_the_user_opens_another_page_or_quits(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("overlay_page_left", (1280., 1000.), cx) else {
        return;
    };
    let all = shell.cx.update(|_, cx| sessions(cx));
    let text = || all.overlay().chat_keys()[1].text.as_str().to_owned();
    click(shell.cx, "rail-item-overlay");
    click(shell.cx, "overlay-text-1");
    shell.cx.simulate_input(" 1");
    assert_eq!(text(), "/hideout");
    click(shell.cx, "rail-item-atlas");
    assert_eq!(text(), "/hideout 1");

    click(shell.cx, "rail-item-overlay");
    click(shell.cx, "overlay-text-1");
    shell.cx.simulate_input("2");
    assert_eq!(text(), "/hideout 1");
    let TestShell {
        app, session, cx, ..
    } = shell;
    drop((app, session));
    cx.cx.update(gpui::App::shutdown);
    assert_eq!(text(), "/hideout 12");
}
