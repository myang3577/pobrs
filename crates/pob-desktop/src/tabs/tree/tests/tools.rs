//! GPUI interaction tests for Tree toolbar search, Node Power, Power Report, specs, spec compare,
//! reset tree, tree conversion, and class click.

use std::time::Duration;

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_build::{PowerMetric, SetKind};
use pob_core::Game;
use pob_session::settings::view_state::ViewStateChange;
use pob_tree_model::search::MatchStep;

use super::{
    TestResult, active_spec, add_bossing_spec, click_node, open_rich, select_alloc_mode, settle,
    show_power,
};
use crate::tabs::tree::overlay::power_report::rows::PowerReportFilter;
use crate::tabs::tree::toolbar::version::copy_and_convert;
use crate::tabs::tree::{TreeTab, TreeTabEvent};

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
        let saved_search = opened.session.read_with(opened.cx, |session, _| {
            session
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
        show_power(&mut opened, true);
        settle(opened.cx);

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
fn spec_switch_spec_compare_and_class_click_work(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        add_bossing_spec(&mut opened);
        assert_eq!(active_spec(&opened), Some(2));
        toggle_node(&mut opened, 2);

        set_active_spec(&mut opened, 1);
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

        set_active_spec(&mut opened, 2);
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
fn reset_tree_modal_dismisses_on_spec_switch(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(
                |session| session.create_set(SetKind::TreeSpec, Some("Alt".to_owned()), false),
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

        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.set_active_spec(2), cx);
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

fn set_active_spec(opened: &mut super::Opened<'_>, spec_id: u32) {
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(move |session| session.set_active_spec(spec_id), cx);
    });
    settle(opened.cx);
}

fn toggle_node(opened: &mut super::Opened<'_>, node_id: u32) {
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(move |session| session.toggle_passive_node(node_id, 0), cx);
    });
    settle(opened.cx);
}

#[gpui::test]
fn toolbar_alloc_mode_refreshes_node_power_for_the_new_weapon_set(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        show_power(&mut opened, true);
        settle(opened.cx);
        let weapon_set = |opened: &super::Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                tab.power.result().map(|result| result.request.weapon_set)
            })
        };
        assert_eq!(weapon_set(&opened), Some(0));

        select_alloc_mode(&mut opened, 1);
        // No result of the previous set stays.
        assert_eq!(opened.tab.read_with(opened.cx, |tab, _| tab.alloc_mode), 1);
        assert_ne!(weapon_set(&opened), Some(0));
        settle(opened.cx);
        assert_eq!(weapon_set(&opened), Some(1));
        assert_eq!(
            opened.app.read_with(opened.cx, |app, _| app.alloc_mode()),
            1
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_heatmap_stays_while_an_edit_recalculates_and_goes_with_its_request(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let state = |opened: &super::Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                let shown = tab
                    .tree
                    .as_ref()
                    .is_some_and(|tree| tree.build.marks.power.is_some());
                (tab.power.loading(), shown)
            })
        };
        show_power(&mut opened, true);
        assert_eq!(state(&opened), (true, false));
        settle(opened.cx);
        assert_eq!(state(&opened), (false, true));

        // An edit changes the revision of the build, not the request.
        opened.tab.update(opened.cx, |tab, cx| {
            tab.power.expire_result();
            tab.on_power_settings_changed(cx);
        });
        assert_eq!(state(&opened), (true, true));
        settle(opened.cx);

        opened.tab.update(opened.cx, |tab, cx| {
            tab.power
                .select_metric(PowerMetric::Stat("Life".to_owned()), cx);
            tab.on_power_settings_changed(cx);
        });
        assert_eq!(state(&opened), (true, false));
        settle(opened.cx);
        assert_eq!(state(&opened), (false, true));

        show_power(&mut opened, false);
        assert_eq!(state(&opened), (false, false));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_new_power_request_cancels_the_running_calculation(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        show_power(&mut opened, true);
        let running = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.power.running_cancel_token())
            .ok_or("no running power calculation")?;
        assert!(!running.is_canceled());

        opened.tab.update(opened.cx, |tab, cx| {
            tab.power
                .select_metric(PowerMetric::Stat("Life".to_owned()), cx);
            tab.on_power_settings_changed(cx);
        });
        assert!(running.is_canceled());
        show_power(&mut opened, false);
        let latest = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.power.running_cancel_token());
        assert!(latest.is_none());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

/// The toasts of the shell.
fn toasts(opened: &mut super::Opened<'_>) -> Vec<String> {
    opened
        .cx
        .update(|window, cx| rubigo::Toasts::messages(window.window_handle().window_id(), cx))
        .into_iter()
        .map(|message| message.to_string())
        .collect()
}

#[gpui::test]
fn a_poe_1_power_report_shows_a_toast_while_it_builds(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        // A key press runs until the report is ready; the toggle starts it.
        show_power(&mut opened, true);
        assert_eq!(toasts(&mut opened), ["Building Power Report..."]);
        opened.cx.update(|window, _| window.refresh());
        opened.cx.run_until_parked();
        assert_eq!(
            toasts(&mut opened),
            Vec::<String>::new(),
            "the report is ready"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_poe_2_power_report_shows_no_toast(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        show_power(&mut opened, true);
        let running = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.power.loading());
        assert!(running, "the report builds");
        assert_eq!(toasts(&mut opened), Vec::<String>::new());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn tree_converted_shows_only_after_the_conversion_succeeds(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        let version = opened
            .session
            .read_with(opened.cx, |session, _| {
                session.build().and_then(|b| b.tree_version.clone())
            })
            .ok_or("the build has no tree version")?;
        let convert = |opened: &mut super::Opened<'_>, version: &str| {
            let session = opened.session.clone();
            let owner = opened.tab.downgrade();
            let version = version.to_owned();
            opened.cx.update(|_, cx| {
                copy_and_convert(
                    &session,
                    version,
                    "Target".to_owned(),
                    owner,
                    |tab: &mut TreeTab| &mut tab.version,
                    cx,
                );
            });
        };
        let label = |opened: &super::Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                tab.version.converted_label().map(str::to_owned)
            })
        };

        let mut opened = opened;
        convert(&mut opened, "0_1");
        assert_eq!(label(&opened), None);
        settle(opened.cx);
        assert_eq!(label(&opened), None);
        assert!(
            opened
                .session
                .read_with(opened.cx, |session, _| session.error().is_some())
        );

        convert(&mut opened, &version);
        assert_eq!(label(&opened), None);
        settle(opened.cx);
        assert_eq!(label(&opened).as_deref(), Some("Target"));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn view_state_writes_never_reach_a_replacement_build(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.new_build(Game::Poe1, cx);
            session.set_view_state(
                ViewStateChange::TreeSearch {
                    search: "life".to_owned(),
                },
                cx,
            );
        });
        settle(opened.cx);
        let saved = opened.session.read_with(opened.cx, |session, _| {
            session
                .build_session()
                .build_view()
                .ok()
                .flatten()
                .map(|build| build.view_state.tree_view.search)
        });
        assert_eq!(saved.as_deref(), Some(""));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
