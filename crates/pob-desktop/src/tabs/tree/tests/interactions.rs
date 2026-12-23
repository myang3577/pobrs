//! GPUI interaction tests for Shift path tracing, weapon-set clicks, hover stat diffs, copy,
//! tooltip hiding, saved camera debounce, mastery selector, socket popover, and node choices.

use std::time::Duration;

use gpui::{Focusable, Modifiers, MouseButton, TestAppContext, point, px};
use pob_build::CustomModifierInput;
use pob_core::Game;

use super::{
    Opened, TestResult, allocated, click_node, focus_tab, hover_node, node_position, open_rich,
    select_alloc_mode, settle, weapon_set_nodes,
};
use crate::tabs::tree::choices::note::wrap_selection;
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::{ClearPointer, TreeTab};
use crate::widgets::context_menu::test_support::{entry, run};

#[gpui::test]
fn hover_loads_stat_diffs_and_refund_marks(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2, 3], 0), cx);
        });
        settle(opened.cx);

        hover_node(&mut opened, 2)?;
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(120));
        settle(opened.cx);

        let (has_preview, has_alone, refund_len) = opened.tab.read_with(opened.cx, |tab, _| {
            (
                tab.diff.preview().is_some(),
                tab.diff.alone().is_some(),
                tab.marks.refund.len(),
            )
        });
        assert!(has_preview);
        assert!(has_alone);
        assert!(refund_len >= 2);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn mod_c_copies_hovered_notable_and_skips_socket(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        hover_node(&mut opened, 2)?;
        focus_tab(&mut opened);
        opened.cx.simulate_keystrokes("secondary-c");
        settle(opened.cx);

        let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(
            copied.as_deref(),
            Some("# Brute\n+20 to Strength\n+30 to maximum Life\n")
        );

        hover_node(&mut opened, 5)?;
        assert_eq!(
            opened.tab.read_with(opened.cx, TreeTab::hovered_copy_text),
            None
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn shift_trace_follows_traced_route_and_allocates_on_click(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::shift(), cx);
        });
        let pos4 = node_position(&opened, 4)?;
        let pos3 = node_position(&opened, 3)?;
        opened
            .cx
            .simulate_mouse_move(pos4, None, Modifiers::shift());
        settle(opened.cx);
        opened
            .cx
            .simulate_mouse_move(pos3, None, Modifiers::shift());
        settle(opened.cx);

        let (tracing, path) = opened.tab.read_with(opened.cx, |tab, _| {
            (tab.marks.tracing, tab.marks.path.clone())
        });
        assert!(tracing);
        assert_eq!(path, vec![4, 3]);

        click_node(&mut opened, 3, MouseButton::Left, Modifiers::shift())?;
        let alloc = allocated(&opened);
        assert!(alloc.contains(&4));
        assert!(alloc.contains(&3));
        assert!(!alloc.contains(&2));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn poe2_toolbar_alloc_mode_allocates_into_weapon_sets_and_ctrl_shift_click_is_removed(
    cx: &mut TestAppContext,
) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let mods = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::none()
        };
        click_node(&mut opened, 2, MouseButton::Left, mods)?;
        assert!(!allocated(&opened).contains(&2));
        assert_eq!(weapon_set_nodes(&opened, 0), [] as [u32; 0]);

        select_alloc_mode(&mut opened, 1);
        settle(opened.cx);
        click_node(&mut opened, 2, MouseButton::Left, Modifiers::none())?;
        assert!(weapon_set_nodes(&opened, 0).contains(&2));

        select_alloc_mode(&mut opened, 2);
        settle(opened.cx);
        click_node(&mut opened, 3, MouseButton::Left, Modifiers::none())?;
        assert!(weapon_set_nodes(&opened, 1).contains(&3));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn poe2_alloc_mode_clamps_when_weapon_set_count_drops(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let select = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.alloc_mode_select.select());
        let assert_state = |opened: &Opened<'_>, sets: u32, mode: u32, label: &str| {
            let count = opened
                .session
                .read_with(opened.cx, |s, _| s.build().map(|b| b.sets.weapon_set_count));
            assert_eq!(count, Some(sets));
            assert_eq!(
                opened.tab.read_with(opened.cx, |tab, _| tab.alloc_mode),
                mode
            );
            assert_eq!(
                opened.app.read_with(opened.cx, |app, _| app.alloc_mode()),
                mode
            );
            assert_eq!(
                select.read_with(opened.cx, |s, _| (
                    s.selected_index(),
                    s.selected_label().map(str::to_owned)
                )),
                (Some(mode as usize), Some(label.to_owned()))
            );
        };

        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(
                |session| {
                    session.set_custom_modifier_blocks(vec![CustomModifierInput {
                        title: "Third set".to_owned(),
                        enabled: true,
                        text: "Gain an additional weapon set".to_owned(),
                    }])
                },
                cx,
            );
        });
        settle(opened.cx);

        select_alloc_mode(&mut opened, 3);
        settle(opened.cx);
        assert_state(&opened, 3, 3, "Set 3");

        // Removing the third weapon set clamps Set 3 -> Set 2 across TreeTab, selector, and app.
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.set_custom_modifier_blocks(Vec::new()), cx);
        });
        settle(opened.cx);
        assert_state(&opened, 2, 2, "Set 2");

        click_node(&mut opened, 2, MouseButton::Left, Modifiers::none())?;
        assert!(weapon_set_nodes(&opened, 1).contains(&2));
        assert_eq!(weapon_set_nodes(&opened, 2), [] as [u32; 0]);

        // Setting an out-of-range mode directly also clamps and syncs DesktopApp.
        opened.tab.update(opened.cx, |tab, cx| {
            tab.set_alloc_mode(3, cx);
        });
        settle(opened.cx);
        assert_state(&opened, 2, 2, "Set 2");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn hover_granted_node_previews_item_removal_without_refund_marks(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let amulet = "Rarity: RARE\nGlyph Charm\nAmber Amulet\nImplicits: 1\nAllocates Brute";
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(
                move |session| session.equip_custom_item("Amulet", amulet),
                cx,
            );
        });
        settle(opened.cx);

        hover_node(&mut opened, 2)?;
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(120));
        settle(opened.cx);

        let (preview, alone, refund_len) = opened.tab.read_with(opened.cx, |tab, _| {
            (
                tab.diff.preview().cloned(),
                tab.diff.alone().cloned(),
                tab.marks.refund.len(),
            )
        });
        let preview = preview.ok_or("missing granted-node preview")?;
        assert!(preview.granted);
        assert!(!preview.allocated);
        assert!(alone.is_none());
        assert_eq!(refund_len, 0);
        assert!(
            preview
                .deltas
                .iter()
                .any(|d| d.stat == "Life" && d.delta < 0.0),
            "{:?}",
            preview.deltas
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn compare_only_node_is_hit_tested_and_renders_tooltip_without_stat_diff(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        let compare_id = 70_000;
        let mut extra_view = crate::tabs::tree::model::test_tree_node(
            compare_id,
            pob_session::views::tree::nodes::TreeNodeKind::Notable,
            "Feed the Fury",
        );
        extra_view.x = -100.0;
        extra_view.y = -100.0;
        extra_view.stats = vec!["+10 to Maximum Life".to_owned()];

        opened.tab.update(opened.cx, |tab, cx| {
            if let Some(tree) = &mut tab.tree {
                let mut compare = pob_tree_model::overlay::SpecCompare::default();
                compare.added.insert(compare_id);
                compare
                    .compare_only_nodes
                    .push(crate::tabs::tree::model::cluster_node(&extra_view));
                compare.compare_only_edges.push((5, compare_id));
                let mut views = rustc_hash::FxHashMap::default();
                views.insert(compare_id, extra_view);
                let overlay = crate::tabs::tree::model::OverlayMarks {
                    spec_compare: Some(compare),
                    compare_only_nodes: views,
                    ..crate::tabs::tree::model::OverlayMarks::default()
                };
                tree.build.apply_overlay(&overlay);
                cx.notify();
            }
        });
        settle(opened.cx);

        let pos = opened
            .tab
            .read_with(opened.cx, |tab, _| -> Result<_, &'static str> {
                let camera = tab.view.camera().ok_or("no camera")?;
                let projected =
                    camera.project(pob_tree_model::geometry::Point::new(-100.0, -100.0));
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "Projected canvas coordinates fit f32."
                )]
                let offset = point(px(projected.x as f32), px(projected.y as f32));
                Ok(tab.pointer.origin + offset)
            })?;
        opened.cx.simulate_mouse_move(pos, None, Modifiers::none());
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(120));
        settle(opened.cx);

        let (hovered, has_diff, has_tooltip) = opened.cx.update(|window, cx| {
            opened.tab.update(cx, |tab, cx| {
                (
                    tab.pointer.hover.as_ref().map(|h| h.node),
                    tab.diff.preview().is_some(),
                    tab.render_tooltip(window, cx).is_some(),
                )
            })
        });
        assert_eq!(hovered, Some(compare_id));
        assert!(!has_diff, "compare-only node requests no stat diff");
        assert!(has_tooltip, "compare-only node renders its tooltip");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn mastery_selector_and_socket_popover_open_from_a_click_and_the_menu(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2], 0), cx);
        });
        settle(opened.cx);

        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.mastery.is_open())
        );
        assert!(!allocated(&opened).contains(&6));

        opened.tab.update(opened.cx, |tab, cx| {
            tab.mastery.close();
            cx.notify();
        });
        let menu = opened.tab.update(opened.cx, |tab, cx| {
            tab.node_menu(5, point(px(0.), px(0.)), cx)
        });
        assert!(entry(&menu, "Choose jewel...")?.is_disabled());

        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[5], 0), cx);
        });
        settle(opened.cx);
        // The menu of the socket: Unallocate | Choose jewel... | Copy name | Open wiki page.
        click_node(&mut opened, 5, MouseButton::Right, Modifiers::none())?;
        opened.cx.simulate_keystrokes("down down enter");
        settle(opened.cx);
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
        );

        focus_tab(&mut opened);
        opened.cx.dispatch_action(ClearPointer);
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn poe2_attribute_picker_and_node_note_modal_from_the_menu_work(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        click_node(&mut opened, 4, MouseButton::Left, Modifiers::none())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.choices.attribute.target.is_open())
        );
        opened.tab.update(opened.cx, |tab, cx| {
            tab.choices.attribute.target.close();
            cx.notify();
        });

        let menu = opened.tab.update(opened.cx, |tab, cx| {
            tab.node_menu(4, point(px(0.), px(0.)), cx)
        });
        run(&menu, "Add note...", opened.cx)?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.choices.note.target.is_open())
        );
        let input = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.choices.note.input().clone());
        input.update_in(opened.cx, |field, window, cx| {
            field.set_text("Swap here at level 60", cx);
            field.set_selection(0..4, window, cx);
        });
        opened
            .cx
            .update(|window, cx| wrap_selection(&input, "<b>", window, cx));
        let (text, selection) = input.read_with(opened.cx, |field, _| {
            (field.text().to_string(), field.selection())
        });
        assert_eq!(text, "<b>{Swap} here at level 60");
        assert_eq!(selection, 9..9);
        assert!(
            opened
                .cx
                .update(|window, cx| { input.read(cx).focus_handle(cx).is_focused(window) })
        );

        // The Tree tab keys must not take keys from the note.
        settle(opened.cx);
        opened.cx.simulate_keystrokes("p");
        let text = input.read_with(opened.cx, |field, _| field.text().to_string());
        assert_eq!(text, "<b>{Swap}p here at level 60");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_and_shift_tooltip_hiding_and_saved_camera_debounce(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        hover_node(&mut opened, 2)?;
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );

        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::control(), cx);
        });
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );
        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::shift(), cx);
        });
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_shift)
        );

        focus_tab(&mut opened);
        opened.tab.update(opened.cx, |tab, cx| {
            tab.view.pan(120.0, -40.0);
            tab.on_camera_changed(cx);
            cx.notify();
        });
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(450));
        settle(opened.cx);
        let saved_view = opened.session.read_with(opened.cx, |session, _| {
            session.build().map(|b| b.view_state.tree_view.clone())
        });
        let saved_view = saved_view.ok_or("no build")?;
        assert!(saved_view.zoom_x.abs() > 0.0 || saved_view.zoom_y.abs() > 0.0);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
