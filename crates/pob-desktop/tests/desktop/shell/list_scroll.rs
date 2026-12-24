//! Lists that scroll the row that the arrow keys select into view.

use gpui::{Context, Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_build::SetKind;
use pob_desktop::tabs::tree::TreeTab;
use pob_desktop::{DesktopApp, SessionController};

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;
use crate::support::scroll::assert_keys_scroll_to;

/// Opens the shell, runs `seed` `count` times with the index of the entry, and then runs `check`.
fn with_entries(
    label: &str,
    count: usize,
    cx: &mut TestAppContext,
    seed: fn(&mut SessionController, usize, &mut Context<SessionController>),
    check: impl FnOnce(&Entity<DesktopApp>, &mut VisualTestContext),
) {
    let Some(fixture) = new_fixture(label) else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    session.update(visual, |session, cx| {
        for index in 0..count {
            seed(session, index, cx);
        }
    });
    visual.run_until_parked();
    check(&app, visual);
}

#[gpui::test]
fn the_saved_builds_scroll_the_selected_card_into_view(cx: &mut TestAppContext) {
    fn save(session: &mut SessionController, index: usize, cx: &mut Context<SessionController>) {
        session.save_build(format!("Build {index:02}"), |_, _| {}, cx);
    }
    with_entries("builds_list_scroll", 50, cx, save, |app, visual| {
        app.update_in(visual, |app, window, cx| {
            app.open_builds_home(None, window, cx);
        });
        visual.run_until_parked();
        let open_build = visual.debug_bounds("builds-card-49");
        assert!(open_build.is_some(), "the page opens at the open build");
        assert!(
            visual.debug_bounds("builds-card-0").is_none(),
            "the page draws only the visible cards"
        );
        visual.simulate_click(
            open_build.unwrap_or_default().center(),
            Modifiers::default(),
        );
        visual.simulate_keystrokes("home");
        visual.run_until_parked();
        let _ = visual.refresh();
        let list = visual.debug_bounds("builds-list");
        assert!(list.is_some(), "builds-list shows");
        let height = f32::from(list.unwrap_or_default().size.height);
        assert_keys_scroll_to(
            visual,
            ("builds-card-0", "builds-card-49"),
            "right",
            49,
            height,
        );
    });
}

/// The set lists are half as high as the window; End scrolls to the last set, and Cmd+Backspace
/// asks to delete it.
#[gpui::test]
fn a_set_list_scrolls_the_selected_set_into_view(cx: &mut TestAppContext) {
    fn create(session: &mut SessionController, index: usize, cx: &mut Context<SessionController>) {
        let name = format!("Tree {index:02}");
        session.create_set(SetKind::TreeSpec, name, false, |_, _| {}, cx);
    }
    with_entries("set_list_scroll", 30, cx, create, |app, visual| {
        let tree = app.read_with(visual, |app, _| app.tree_tab().clone());
        tree.update(visual, TreeTab::open_spec_manager);
        visual.run_until_parked();
        let height = visual.update(|window, _| f32::from(window.viewport_size().height) / 2.);
        let rows = ("tree-spec-row-1", "tree-spec-row-31");
        assert_keys_scroll_to(visual, rows, "end", 1, height);

        assert!(visual.debug_bounds("set-prompt-cancel").is_none());
        visual.simulate_keystrokes("cmd-backspace");
        visual.run_until_parked();
        assert!(
            visual.debug_bounds("set-prompt-cancel").is_some(),
            "Cmd+Backspace asks to delete the set"
        );
    });
}
