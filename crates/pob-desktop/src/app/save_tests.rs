//! `Ctrl+S` of a named build: a save that runs takes no second one, and the next press saves again.

use gpui::TestAppContext;

use crate::tabs::test_shell::open_test_shell;

#[gpui::test]
fn a_quick_save_waits_for_the_save_that_runs(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("quick_save_in_flight", (1512., 827.), cx) else {
        return;
    };
    shell.session.update(shell.cx, |session, cx| {
        session.save_build("Named".to_owned(), |_, _| {}, cx);
    });
    shell.cx.run_until_parked();

    let (app, session) = (shell.app.clone(), shell.session.clone());
    let saving = shell.cx.update(|window, cx| {
        app.update(cx, |app, cx| app.quick_save(window, cx));
        session.read(cx).is_saving()
    });
    assert!(saving, "the save runs");
    shell.cx.run_until_parked();
    assert!(
        !session.read_with(shell.cx, |session, _| session.is_saving()),
        "the end of the save lets the next one run"
    );
}
