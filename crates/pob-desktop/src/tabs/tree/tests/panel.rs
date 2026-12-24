//! The panel at the right of the tree: open and closed, the remembered state, and its search.

use gpui::{Focusable, TestAppContext, px, size};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data};

use super::{Opened, TestResult, click_control, open_rich, open_shell, press, rich_tree, settle};
use crate::tabs::tree::ToggleTreePanel;

fn shows(opened: &mut Opened<'_>, selector: &'static str) -> bool {
    opened.cx.debug_bounds(selector).is_some()
}

/// Whether the settings of the next launch open the panel.
fn remembered(opened: &Opened<'_>) -> bool {
    opened.session.read_with(opened.cx, |session, _| {
        session.build_session().tree_panel_open()
    })
}

#[gpui::test]
fn the_panel_closes_and_opens_and_the_app_remembers_it(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        assert!(
            shows(&mut opened, "tree-panel"),
            "the panel is open at first"
        );
        let narrow = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.view.size.width);

        click_control(&mut opened, "tree-panel-toggle")?;
        assert!(!shows(&mut opened, "tree-panel"));
        assert!(!remembered(&opened));
        let wide = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.view.size.width);
        assert!(
            (wide - narrow - 300.0).abs() < 1.0,
            "the tree gets the space"
        );

        click_control(&mut opened, "tree-panel-toggle")?;
        assert!(shows(&mut opened, "tree-panel"));
        assert!(remembered(&opened));

        opened.cx.dispatch_action(ToggleTreePanel);
        settle(opened.cx);
        assert!(
            !shows(&mut opened, "tree-panel"),
            "the action does the same"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_panel_starts_closed_after_the_user_closed_it(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let fixture = DesktopFixture::new("tree_panel_closed")?;
        std::fs::write(
            fixture.root().join("settings.json"),
            r#"{"tree_panel_open":false}"#,
        )?;
        let data = fixture.write_game_data_with_tree(
            "data",
            &rich_tree(Game::Poe1)?,
            &desktop_game_data(Game::Poe1)?,
        )?;
        let mut opened = open_shell(fixture, &data, &[Game::Poe1], Game::Poe1, cx)?;
        assert!(!shows(&mut opened, "tree-panel"));
        assert!(shows(&mut opened, "tree-panel-toggle"));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_search_shortcut_opens_the_panel_and_a_closed_panel_keeps_no_focus(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        click_control(&mut opened, "tree-panel-toggle")?;
        press(opened.cx, "secondary-f");
        assert!(shows(&mut opened, "tree-panel"));
        let is_focused = |opened: &mut Opened<'_>| {
            let tab = opened.tab.clone();
            opened.cx.update(|window, cx| {
                let input = tab.read(cx).search_input.focus_handle(cx);
                (
                    input.is_focused(window),
                    tab.focus_handle(cx).is_focused(window),
                )
            })
        };
        assert_eq!(is_focused(&mut opened), (true, false));

        opened.cx.dispatch_action(ToggleTreePanel);
        settle(opened.cx);
        assert_eq!(
            is_focused(&mut opened),
            (false, true),
            "the tree gets the keys"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_search_shows_its_matches_and_steps_both_ways(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        assert!(
            !shows(&mut opened, "tree-search-count"),
            "no query, no count"
        );
        press(opened.cx, "secondary-f");
        opened.cx.simulate_input("life");
        settle(opened.cx);
        assert!(shows(&mut opened, "tree-search-count"));
        let state = |opened: &Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                (tab.search.matches().to_vec(), tab.search.current())
            })
        };
        let (matches, current) = state(&opened);
        assert!(matches.len() > 1);
        assert_eq!(current, None);
        click_control(&mut opened, "tree-search-next")?;
        assert_eq!(state(&opened).1, matches.first().copied());
        click_control(&mut opened, "tree-search-previous")?;
        assert_eq!(state(&opened).1, matches.last().copied());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

/// The floating groups stay on the canvas and clear of each other at the narrowest window.
#[gpui::test]
fn the_floating_groups_fit_a_narrow_window(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        opened.cx.simulate_resize(size(px(1000.), px(700.)));
        settle(opened.cx);
        let bounds = |opened: &mut Opened<'_>, selector: &'static str| {
            opened.cx.debug_bounds(selector).ok_or(selector)
        };
        let panel = bounds(&mut opened, "tree-panel")?;
        let tools = bounds(&mut opened, "tree-tools")?;
        let status = bounds(&mut opened, "tree-status")?;
        assert!(tools.right() < panel.left(), "{tools:?} {panel:?}");
        assert!(status.right() < panel.left(), "{status:?} {panel:?}");
        assert!(tools.bottom() < status.top(), "{tools:?} {status:?}");
        assert!(panel.right() <= px(1000.));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_zoom_buttons_change_the_camera(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let start = super::camera(&opened)?;
        click_control(&mut opened, "tree-zoom-out")?;
        let out = super::camera(&opened)?.scale;
        assert!(out < start.scale);
        click_control(&mut opened, "tree-zoom-in")?;
        assert!(super::camera(&opened)?.scale > out);
        click_control(&mut opened, "tree-zoom-out")?;
        click_control(&mut opened, "tree-zoom-all")?;
        assert_eq!(super::camera(&opened)?, start);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
