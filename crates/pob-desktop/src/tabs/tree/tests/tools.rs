//! GPUI interaction tests for Tree toolbar search, Node Power, Power Report, specs, spec compare,
//! reset tree, class click, and the Timeless Jewel Finder.

use std::time::Duration;

use gpui::{Focusable, Modifiers, MouseButton, TestAppContext};
use pob_app::{PowerMetric, SetKind};
use pob_core::Game;
use pob_tree_model::search::MatchStep;

use super::{TestResult, active_spec, click_node, focus_tab, open_rich, settle};
use crate::tabs::tree::overlay::power_report::rows::PowerReportFilter;
use crate::tabs::tree::timeless::state::SearchListTab;
use crate::tabs::tree::{NextSpec, PrevSpec, TogglePower, TreeTabEvent};

#[gpui::test]
fn search_highlights_steps_centers_and_persists_with_escape_clear(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        let before_scale = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.view.camera().map(|c| c.scale))
            .ok_or("no camera")?;

        opened.tab.update(opened.cx, |tab, cx| {
            tab.on_search_query_changed("life".to_owned(), cx);
        });
        settle(opened.cx);

        let matches = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.search.matches().to_vec());
        assert!(matches.contains(&2));
        assert!(matches.contains(&3));

        opened.tab.update(opened.cx, |tab, cx| {
            tab.step_search(MatchStep::Next, cx);
        });
        assert_eq!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.search.current()),
            Some(matches[0])
        );
        let after_scale = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.view.camera().map(|c| c.scale))
            .ok_or("no camera")?;
        assert!((before_scale - after_scale).abs() < 1e-9);

        opened.tab.update(opened.cx, |tab, cx| {
            tab.step_search(MatchStep::Previous, cx);
        });
        assert_eq!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.search.current()),
            matches.last().copied()
        );

        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(450));
        settle(opened.cx);
        let saved_search = opened.store.read_with(opened.cx, |store, _| {
            store
                .build()
                .map_or_default(|b| b.view_state.tree_view.search.clone())
        });
        assert_eq!(saved_search, "life");

        opened.tab.update(opened.cx, |tab, cx| {
            tab.search.clear();
            tab.refresh_overlay_marks();
            cx.notify();
        });
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.search.matches().is_empty())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn power_toggle_and_report_focus_update_build_marks(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        focus_tab(&mut opened);
        opened.cx.dispatch_action(TogglePower);
        settle(opened.cx);
        assert!(opened.tab.read_with(opened.cx, |tab, _| tab.power.shown()));

        opened.tab.update(opened.cx, |tab, cx| {
            tab.power
                .select_metric(PowerMetric::Stat("Life".to_owned()), cx);
            tab.power.toggle_report();
            tab.power_report
                .set_filter(PowerReportFilter::Unallocated, cx);
            tab.power_report.set_show_masteries(true);
            tab.power_report.set_focused(2, false);
            tab.refresh_overlay_marks();
            cx.notify();
        });
        settle(opened.cx);
        assert_eq!(
            opened.tab.read_with(opened.cx, |tab, _| {
                tab.tree.as_ref().and_then(|t| t.build.marks.focused)
            }),
            Some(2)
        );
        toggle_node(&mut opened, 2);
        assert_eq!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power_report.focused_node()),
            None
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn spec_stepping_spec_compare_and_class_click_work(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.store.update(opened.cx, |store, cx| {
            store.run_edit(
                |wb| wb.create_set(SetKind::TreeSpec, Some("Bossing".to_owned()), true),
                cx,
            );
        });
        settle(opened.cx);
        assert_eq!(active_spec(&opened), Some(2));
        toggle_node(&mut opened, 2);

        focus_tab(&mut opened);
        opened.cx.dispatch_action(PrevSpec);
        settle(opened.cx);
        assert_eq!(active_spec(&opened), Some(1));
        opened.tab.update(opened.cx, |tab, cx| {
            tab.compare.set_comparing(true);
            tab.compare.set_compare_spec(2);
            tab.on_compare_changed(cx);
        });
        settle(opened.cx);
        let added_has_2 = opened.tab.read_with(opened.cx, |tab, _| {
            tab.compare
                .overlay()
                .is_some_and(|ov| ov.added.contains(&2))
        });
        assert!(added_has_2);

        opened.cx.dispatch_action(NextSpec);
        settle(opened.cx);
        assert_eq!(active_spec(&opened), Some(2));

        let requested = std::rc::Rc::new(std::cell::RefCell::new(None));
        let capture = std::rc::Rc::clone(&requested);
        let _sub = opened.cx.update(|_, cx| {
            cx.subscribe(&opened.tab, move |_, event, _| {
                if let TreeTabEvent::RequestClassChange(pending) = event {
                    *capture.borrow_mut() = Some(pending.clone());
                }
            })
        });
        click_node(&mut opened, 9, MouseButton::Left, Modifiers::none())?;
        assert_eq!(
            requested.borrow().as_ref().map(|p| p.class_name.as_str()),
            Some("Ranger")
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn timeless_finder_persists_typed_lists_resets_and_closes_on_new_build(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        let store = opened.store.clone();
        opened.cx.update(|window, cx| {
            opened.tab.update(cx, |tab, cx| {
                tab.timeless.open(store, window, cx);
                cx.notify();
            });
        });
        settle(opened.cx);
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.timeless.is_open())
        );

        let finder = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.timeless.entity().cloned())
            .ok_or("finder not open")?;
        let list = finder.read_with(opened.cx, |f, _| f.list_input.clone());
        opened.cx.update(|window, cx| {
            window.activate_window();
            let focus = list.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        });
        settle(opened.cx);
        opened.cx.simulate_input("\n12345, 2, 0, 0");
        settle(opened.cx);
        let typed = opened.store.read_with(opened.cx, |store, _| {
            store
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
        let saved = opened.store.read_with(opened.cx, |store, _| {
            store.build().map(|b| b.view_state.timeless.clone())
        });
        let saved = saved.ok_or("no build")?;
        assert!(saved.socket_filter);
        assert_eq!(saved.socket_filter_distance, 3);
        assert_eq!(saved.search_list.as_deref(), Some(""));
        assert!(list.read_with(opened.cx, |area, _| area.text().is_empty()));

        opened.store.update(opened.cx, |store, cx| {
            store.new_build(Game::Poe1, cx);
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
fn reset_tree_modal_dismisses_on_spec_switch(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.store.update(opened.cx, |store, cx| {
            store.run_edit(
                |wb| wb.create_set(SetKind::TreeSpec, Some("Alt".to_owned()), false),
                cx,
            );
        });
        settle(opened.cx);
        opened.tab.update(opened.cx, |tab, cx| {
            tab.reset.open();
            cx.notify();
        });
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.reset.is_open())
        );

        opened.store.update(opened.cx, |store, cx| {
            store.run_edit(|wb| wb.set_active_spec(2), cx);
        });
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.reset.is_open())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_node(opened: &mut super::Opened<'_>, node_id: u32) {
    opened.store.update(opened.cx, |store, cx| {
        store.run_edit(move |wb| wb.toggle_passive_node(node_id, 0), cx);
    });
    settle(opened.cx);
}
