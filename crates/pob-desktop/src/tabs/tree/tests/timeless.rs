//! GPUI interaction tests for the Timeless Jewel Finder: the action, the dialog over the
//! whole window, saved settings, the locked form while a request runs, and seed application.

use gpui::{Entity, Focusable, Modifiers, TestAppContext};
use pob_build::{TimelessSeedMatch, TimelessSeedSearchRequest, TimelessSeedSearchResult};
use pob_core::Game;

use super::{Opened, TestResult, open_rich, settle};
use crate::app::DesktopApp;
use crate::tabs::tree::interaction::keys::FindTimelessJewel;
use crate::tabs::tree::timeless::TimelessFinderEntity;
use crate::tabs::tree::timeless::state::SearchListTab;

/// Runs `Find a timeless jewel` and returns the open Finder.
fn open_finder(
    opened: &mut Opened<'_>,
) -> Result<Entity<TimelessFinderEntity>, Box<dyn std::error::Error>> {
    opened.cx.dispatch_action(FindTimelessJewel);
    settle(opened.cx);
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.timeless.entity().cloned())
        .ok_or_else(|| "the action did not open the Finder".into())
}

/// A searched request of Lethal Pride in the jewel socket of the fixture tree.
fn searched_request() -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        jewel_type: 2,
        socket_node_id: 5,
        conqueror: "Kaom".to_owned(),
        allocated_only: false,
        node_distance: 0,
        protected_nodes: Vec::new(),
        total_minimum_weight: None,
        filters: Vec::new(),
        fallback_filters: Vec::new(),
        unweighted_desired_ids: Vec::new(),
    }
}

/// Applies `seed` and closes the Finder before the edit ends.
fn apply_in_closed_finder(opened: &mut Opened<'_>, seed: u32) -> TestResult {
    let finder = open_finder(opened)?;
    let request = searched_request();
    finder.update(opened.cx, |f, cx| {
        f.searched = Some(request);
        f.apply_seed(seed, cx);
    });
    drop(finder);
    opened.tab.update(opened.cx, |tab, cx| {
        tab.timeless.close();
        cx.notify();
    });
    settle(opened.cx);
    Ok(())
}

#[gpui::test]
fn finder_button_opens_a_dialog_that_blocks_the_whole_window(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_finder(&mut opened)?;
        assert!(opened.app.read_with(opened.cx, DesktopApp::has_open_modal));

        // The backdrop covers the header: its character popover does not open.
        let switch = opened
            .cx
            .debug_bounds("header-build-name")
            .ok_or("the header shows no build")?;
        opened.cx.simulate_click(switch.center(), Modifiers::none());
        settle(opened.cx);
        assert!(!opened.app.read_with(opened.cx, |app, cx| {
            app.header().read(cx).popover().is_some()
        }));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn finder_persists_typed_lists_resets_and_closes_on_new_build(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let finder = open_finder(&mut opened)?;
        let list = finder.read_with(opened.cx, |f, _| f.list_input.clone());
        opened.cx.update(|window, cx| {
            window.activate_window();
            let focus = list.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        });
        settle(opened.cx);
        opened.cx.simulate_input("\n12345, 2, 0, 0");
        settle(opened.cx);
        let typed = opened.session.read_with(opened.cx, |session, _| {
            session
                .build()
                .and_then(|b| b.view_state.timeless.search_list.clone())
        });
        assert!(
            typed
                .as_deref()
                .is_some_and(|list| list.ends_with("\n12345, 2, 0, 0")),
            "{typed:?}"
        );

        finder.update(opened.cx, |f, cx| {
            f.toggle_allocated_only(true, cx);
            f.set_node_distance(3, cx);
            f.select_tab(SearchListTab::Fallback, cx);
        });
        let (shown, fallback) = finder.read_with(opened.cx, |f, cx| {
            (
                list.read(cx).text().to_string(),
                f.fallback_text().to_owned(),
            )
        });
        assert_eq!(shown, fallback);
        finder.update(opened.cx, |f, cx| {
            f.reset_all(cx);
        });
        settle(opened.cx);
        let saved = opened.session.read_with(opened.cx, |session, _| {
            session.build().map(|b| b.view_state.timeless.clone())
        });
        let saved = saved.ok_or("no build")?;
        assert!(saved.socket_filter);
        assert_eq!(saved.socket_filter_distance, 3);
        assert_eq!(saved.search_list.as_deref(), Some(""));
        assert!(list.read_with(opened.cx, |area, _| area.text().is_empty()));

        opened.session.update(opened.cx, |session, cx| {
            session.new_build(Game::Poe1, cx);
        });
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.timeless.is_open())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn finder_form_is_locked_while_a_seed_applies(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let finder = open_finder(&mut opened)?;
        let input = finder.read_with(opened.cx, |f, _| f.total_min_input.clone());
        let focus = input.read_with(opened.cx, Focusable::focus_handle);
        let request = searched_request();
        finder.update(opened.cx, |f, cx| {
            f.searched = Some(request);
            f.apply_seed(10_500, cx);
        });
        opened.cx.update(|window, cx| window.focus(&focus, cx));
        opened.cx.simulate_keystrokes("1 0 0");
        assert_eq!(
            input.read_with(opened.cx, |input, _| input.text().clone()),
            ""
        );
        assert_eq!(finder.read_with(opened.cx, |f, _| f.total_min_weight), None);

        settle(opened.cx);
        assert!(finder.read_with(opened.cx, |f, _| f.op_pending.is_none()));
        opened.cx.update(|window, cx| window.focus(&focus, cx));
        opened.cx.simulate_keystrokes("1 0 0");
        assert_eq!(
            finder.read_with(opened.cx, |f, _| f.total_min_weight),
            Some(100.0)
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn seed_apply_updates_the_session_after_the_finder_closes(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let revision = opened
            .session
            .read_with(opened.cx, |session, _| session.build_revision());

        // A failed apply in a closed Finder shows the error banner.
        apply_in_closed_finder(&mut opened, 9_999)?;
        let error = opened
            .session
            .read_with(opened.cx, |session, _| session.error().map(str::to_owned));
        assert!(
            error.as_ref().is_some_and(|e| e.contains("seeds are")),
            "{error:?}"
        );

        // A valid apply still reaches the build, the undo history, and the views.
        apply_in_closed_finder(&mut opened, 10_500)?;
        let (applied_revision, can_undo, items) =
            opened.session.read_with(opened.cx, |session, _| {
                let build = session.build();
                (
                    session.build_revision(),
                    build.is_some_and(|b| b.session.can_undo),
                    build.map_or(0, |b| b.all_items.len()),
                )
            });
        assert!(applied_revision > revision);
        assert!(can_undo);
        assert_eq!(items, 1);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn socket_dropdown_renders_tree_preview_for_hovered_socket(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let finder = open_finder(&mut opened)?;
        // First call schedules the background socket rasterization.
        let initial = finder.update(opened.cx, |f, cx| f.render_socket_preview(0, cx));
        assert!(initial.is_none());
        settle(opened.cx);
        let ready = finder.update(opened.cx, |f, cx| f.render_socket_preview(0, cx));
        assert!(
            ready.is_some(),
            "300x300 socket preview renders once rasterized"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

/// Puts 25 seeds of `jewel_type` in the Finder and returns the URLs of two clicks on
/// "Open Trade URL".
fn trade_urls(
    opened: &mut Opened<'_>,
    jewel_type: u8,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let finder = open_finder(opened)?;
    let results = (1..=25)
        .map(|seed| TimelessSeedMatch {
            seed: 10_000 + seed,
            total_score: 1.0,
            matched_count: 1,
            matches: Vec::new(),
        })
        .collect();
    finder.update(opened.cx, |f, cx| {
        f.result = Some(TimelessSeedSearchResult {
            jewel_type,
            socket_node_id: 5,
            seeds_scanned: 25,
            total_matches: 25,
            results,
        });
        cx.notify();
    });
    settle(opened.cx);
    let mut urls = Vec::new();
    for _ in 0..2 {
        let button = opened
            .cx
            .debug_bounds("tf-trade-open")
            .ok_or("the finder shows no Open Trade URL")?;
        opened.cx.simulate_click(button.center(), Modifiers::none());
        settle(opened.cx);
        urls.push(opened.cx.opened_url().ok_or("no address opened")?);
    }
    Ok(urls)
}

#[gpui::test]
fn open_trade_url_searches_the_seeds_of_the_results_in_batches(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let urls = trade_urls(&mut opened, 2)?;
        // Without the network, the league is Standard. The second click searches the next seeds.
        for url in &urls {
            assert!(
                url.starts_with("https://www.pathofexile.com/trade/search/Standard/"),
                "{url}"
            );
        }
        assert_ne!(urls[0], urls[1]);
        let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_ref(), urls.last());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_poe2_build_finds_the_jewels_of_its_game(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let finder = open_finder(&mut opened)?;
        let (names, error) = finder.read_with(opened.cx, |f, _| {
            let types = f.catalog.iter().flat_map(|catalog| &catalog.jewel_types);
            (
                types.map(|jewel| jewel.name.clone()).collect::<Vec<_>>(),
                f.catalog_error.clone(),
            )
        });
        assert_eq!(error, None);
        assert_eq!(names, ["Heroic Tragedy", "Undying Hate"]);
        assert_eq!(finder.read_with(opened.cx, |f, _| f.jewel_type), 6);
        let urls = trade_urls(&mut opened, 7)?;
        for url in &urls {
            assert!(
                url.starts_with("https://www.pathofexile.com/trade2/search/poe2/Standard/"),
                "{url}"
            );
        }
        assert_ne!(urls[0], urls[1]);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
