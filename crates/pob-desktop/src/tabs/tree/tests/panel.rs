//! The toolbar of the tree page with its search, and the node power panel.

use gpui::{Focusable, TestAppContext, px, size};
use pob_core::Game;

use super::{
    Opened, TestResult, add_bossing_spec, click_control, open_rich, press, settle, show_power,
};

fn shows(opened: &mut Opened<'_>, selector: &'static str) -> bool {
    opened.cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn node_power_opens_its_panel_and_a_closed_panel_keeps_no_focus(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let width = |opened: &Opened<'_>| {
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.view.size.width)
        };
        assert!(!shows(&mut opened, "tree-panel"), "the tree has the page");
        let wide = width(&opened);

        click_control(&mut opened, "tree-node-power")?;
        assert!(shows(&mut opened, "tree-panel"));
        assert!((wide - width(&opened) - 300.0).abs() < 1.0);

        click_control(&mut opened, "node-power-close")?;
        assert!(!shows(&mut opened, "tree-panel"));
        let tab = opened.tab.clone();
        let tree_has_keys = opened
            .cx
            .update(|window, cx| tab.focus_handle(cx).is_focused(window));
        assert!(tree_has_keys);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_tree_list_shows_from_two_trees(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        assert!(!shows(&mut opened, "tree-spec-select"));
        add_bossing_spec(&mut opened);
        assert!(shows(&mut opened, "tree-spec-select"));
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

/// The toolbar wraps at the narrowest window and stays on the page.
#[gpui::test]
fn the_toolbar_fits_a_narrow_window(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        show_power(&mut opened, true);
        opened.cx.simulate_resize(size(px(1000.), px(700.)));
        settle(opened.cx);
        let toolbar = opened.cx.debug_bounds("tree-toolbar").ok_or("no toolbar")?;
        for control in [
            "tree-points",
            "tree-alloc-mode-selector",
            "tree-search",
            "tree-node-power",
            "tree-more",
        ] {
            let bounds = opened.cx.debug_bounds(control).ok_or(control)?;
            assert!(bounds.right() <= px(1000.), "{control}: {bounds:?}");
            assert!(bounds.bottom() <= toolbar.bottom(), "{control}: {bounds:?}");
        }
        let panel = opened.cx.debug_bounds("tree-panel").ok_or("no panel")?;
        assert!(panel.top() >= toolbar.bottom());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
