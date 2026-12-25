//! GPUI tests for the popup of a node with options.

use std::time::Duration;

use gpui::{Bounds, Modifiers, MouseButton, Pixels, TestAppContext, px, size};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data};
use pob_session::edit::tree_choices::TreeChoice;
use serde_json::json;

use super::{
    Opened, TestResult, allocated, click_node, focus_tab, hover_node, node_position, open_rich,
    open_shell, press, rich_tree, settle,
};
use crate::actions::ToggleQuickSwitcher;
use crate::app::DesktopApp;
use crate::tabs::TabId;
use crate::widgets::passive_tooltip::choice_popup::ChoiceState::{Chosen, Free, Taken};

/// Clicks the option at `index` of the open popup.
fn pick(opened: &mut Opened<'_>, index: usize) -> TestResult {
    let bounds = option_bounds(opened, index)?;
    opened.cx.simulate_click(bounds.center(), Modifiers::none());
    settle(opened.cx);
    Ok(())
}

/// Puts the pointer on the option at `index` and waits for its stat changes.
fn hover_option(opened: &mut Opened<'_>, index: usize) -> TestResult {
    let bounds = option_bounds(opened, index)?;
    opened
        .cx
        .simulate_mouse_move(bounds.center(), None, Modifiers::none());
    opened
        .cx
        .background_executor
        .advance_clock(Duration::from_millis(120));
    settle(opened.cx);
    Ok(())
}

fn option_bounds(opened: &mut Opened<'_>, index: usize) -> Result<Bounds<Pixels>, &'static str> {
    let selector: &'static str = format!("node-choice-{index}").leak();
    opened.cx.debug_bounds(selector).ok_or("no such option")
}

/// Allocates `nodes`, a path from the allocated nodes.
fn allocate(opened: &mut Opened<'_>, nodes: &'static [u32]) {
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(move |session| session.allocate_passive_nodes(nodes, 0), cx);
    });
    settle(opened.cx);
}

fn is_open(opened: &Opened<'_>) -> bool {
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.choice_popup.is_open())
}

/// The mastery effect of node `id`.
fn effect(opened: &Opened<'_>, id: u32) -> Option<u32> {
    opened.session.read_with(opened.cx, |session, _| {
        session.build()?.mastery_effects.get(&id).copied()
    })
}

/// The rich tree with the Armour Mastery (7) next to the Brute (2). Its only effect, 101, is also
/// an effect of the Life Mastery (6), which has `effects`. The Armour Mastery has the effect, and
/// the Life Mastery got a click.
fn open_shared_masteries<'a>(
    cx: &'a mut TestAppContext,
    effects: &[u32],
) -> Result<Opened<'a>, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(rich_tree(Game::Poe1)?)?;
    raw["groups"][0]["nodes"] = json!([1, 2, 3, 4, 5, 6, 7, 9]);
    let nodes = raw["nodes"].as_array_mut().ok_or("no nodes")?;
    for node in nodes.iter_mut() {
        match node["id"].as_u64() {
            Some(2) => node["out_edges"] = json!([3, 5, 6, 7]),
            Some(6) => node["mastery_effect_ids"] = json!(effects),
            _ => {}
        }
    }
    nodes.push(json!(
        {"id": 7, "name": "Armour Mastery", "kind": "mastery", "group_id": 7, "orbit": 3,
         "orbit_index": 0, "out_edges": [], "in_edges": [2], "stats": [],
         "mastery_effect_ids": [101], "unlock_nodes": [], "free_allocate": false,
         "grant_passive_points": 0}
    ));
    let fixture = DesktopFixture::new("tree_shared_masteries")?;
    let data = fixture.write_game_data_with_tree(
        "data",
        &serde_json::from_value(raw)?,
        &desktop_game_data(Game::Poe1)?,
    )?;
    let mut opened = open_shell(fixture, &data, &[Game::Poe1], Game::Poe1, cx)?;
    allocate(&mut opened, &[2, 7]);
    opened.session.update(opened.cx, |session, cx| {
        let choice = TreeChoice::Mastery {
            node_id: 7,
            effect_id: Some(101),
        };
        session.make_tree_choice(choice, cx);
    });
    settle(opened.cx);
    click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
    Ok(opened)
}

/// The rich tree of `PoE` 1 with the popup of the Life Mastery (6) open.
fn open_life_mastery(cx: &mut TestAppContext) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    let mut opened = open_rich(Game::Poe1, cx)?;
    allocate(&mut opened, &[2]);
    click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
    Ok(opened)
}

#[gpui::test]
fn a_mastery_without_a_free_effect_opens_no_popup(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_shared_masteries(cx, &[101])?;
        let (popup_open, modal_open) = opened.tab.read_with(opened.cx, |tab, _| {
            (tab.choice_popup.is_open(), tab.has_open_modal())
        });
        assert!(!popup_open, "nothing to choose, so no popup");
        assert!(!modal_open);
        assert!(!opened.app.read_with(opened.cx, DesktopApp::has_open_modal));
        assert!(!allocated(&opened).contains(&6));

        click_node(&mut opened, 3, MouseButton::Left, Modifiers::none())?;
        assert!(allocated(&opened).contains(&3), "the tree takes clicks");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_mastery_popup_allocates_the_node_with_the_picked_effect(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        assert!(opened.cx.debug_bounds("node-choice").is_some());
        assert!(!opened.app.read_with(opened.cx, DesktopApp::has_open_modal));
        assert!(!allocated(&opened).contains(&6), "no option is picked yet");

        pick(&mut opened, 1)?;
        assert!(!is_open(&opened));
        assert!(allocated(&opened).contains(&6));
        assert_eq!(effect(&opened, 6), Some(102));

        opened
            .tab
            .update(opened.cx, |tab, cx| tab.open_choice(6, None, cx));
        settle(opened.cx);
        let rows = opened.tab.read_with(opened.cx, |tab, _| tab.choice_rows());
        assert_eq!(
            rows,
            [
                ("+50 to maximum Life".to_owned(), Free),
                ("+30 to Strength".to_owned(), Chosen),
            ]
        );
        pick(&mut opened, 0)?;
        assert_eq!(effect(&opened, 6), Some(101));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn an_effect_of_another_mastery_shows_and_cannot_be_picked(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_shared_masteries(cx, &[101, 102])?;
        let states: Vec<_> = opened.tab.read_with(opened.cx, |tab, _| {
            tab.choice_rows().into_iter().map(|(_, s)| s).collect()
        });
        assert_eq!(states, [Taken, Free]);
        pick(&mut opened, 0)?;
        assert!(is_open(&opened));
        assert!(!allocated(&opened).contains(&6));
        pick(&mut opened, 1)?;
        assert_eq!(effect(&opened, 6), Some(102));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn escape_and_a_click_outside_close_the_popup(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        focus_tab(&mut opened);
        press(opened.cx, "escape");
        assert!(!is_open(&opened));

        hover_node(&mut opened, 6)?;
        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        hover_node(&mut opened, 3)?;
        let hovered = opened.tab.read_with(opened.cx, |tab, _| {
            tab.pointer.hover.as_ref().map(|hover| hover.node)
        });
        assert_eq!(hovered, Some(6), "the path to the node stays in view");

        click_node(&mut opened, 3, MouseButton::Left, Modifiers::none())?;
        assert!(!is_open(&opened));
        assert!(!allocated(&opened).contains(&6), "no option is picked");
        assert!(allocated(&opened).contains(&3), "the click also acts");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_popup_follows_a_change_of_the_build(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        allocate(&mut opened, &[3]);
        assert!(is_open(&opened), "the node can still be allocated");

        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.toggle_passive_node(2, 0), cx);
        });
        settle(opened.cx);
        assert!(!is_open(&opened), "no path leads to the node");

        allocate(&mut opened, &[2]);
        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        allocate(&mut opened, &[6]);
        assert!(!is_open(&opened), "the node is allocated");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn an_attribute_popup_allocates_the_node_with_the_picked_attribute(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        click_node(&mut opened, 4, MouseButton::Left, Modifiers::none())?;
        let rows = opened.tab.read_with(opened.cx, |tab, _| tab.choice_rows());
        assert_eq!(rows[1], ("+5 to Dexterity".to_owned(), Free));
        pick(&mut opened, 1)?;
        assert!(allocated(&opened).contains(&4));
        let name = opened.tab.read_with(opened.cx, |tab, _| {
            let tree = tab.tree.as_ref()?;
            Some(tree.build.effective_node(&tree.data, 4)?.0.name)
        });
        assert_eq!(name.as_deref(), Some("Dexterity"));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_variant_popup_picks_and_changes_the_variant(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut raw = serde_json::to_value(rich_tree(Game::Poe2)?)?;
        let nodes = raw["nodes"].as_array_mut().ok_or("no nodes")?;
        let node = nodes
            .iter_mut()
            .find(|node| node["id"] == 2)
            .ok_or("no node")?;
        node["name"] = json!("Threads of Chaos");
        node["stats"] = json!([]);
        node["variants"] = json!([
            {"effect_id": 31, "name": "Weaving Fire", "stats": ["+20 to Strength"]},
            {"effect_id": 32, "name": "Weaving Cold", "stats": ["+20 to Dexterity"]}
        ]);
        let fixture = DesktopFixture::new("tree_variant_popup")?;
        let data = fixture.write_game_data_with_tree(
            "data",
            &serde_json::from_value(raw)?,
            &desktop_game_data(Game::Poe2)?,
        )?;
        let mut opened = open_shell(fixture, &data, &[Game::Poe2], Game::Poe2, cx)?;

        click_node(&mut opened, 2, MouseButton::Left, Modifiers::none())?;
        pick(&mut opened, 1)?;
        assert!(allocated(&opened).contains(&2));

        opened
            .tab
            .update(opened.cx, |tab, cx| tab.open_choice(2, None, cx));
        settle(opened.cx);
        let rows = opened.tab.read_with(opened.cx, |tab, _| tab.choice_rows());
        assert_eq!(
            rows,
            [
                ("Weaving Fire, +20 to Strength".to_owned(), Free),
                ("Weaving Cold, +20 to Dexterity".to_owned(), Chosen),
            ]
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_stat_changes_do_not_move_the_options(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        // The popup is at the bottom edge of the window.
        let top = option_bounds(&mut opened, 0)?.top();
        opened.cx.simulate_resize(size(px(1200.), top + px(60.)));
        settle(opened.cx);
        if !is_open(&opened) {
            click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        }
        let before = option_bounds(&mut opened, 1)?;
        hover_option(&mut opened, 1)?;
        let previews = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.shows_choice_preview());
        assert!(previews, "the hovered effect shows its stat changes");
        assert_eq!(option_bounds(&mut opened, 1)?, before);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_dialog_covers_the_popup(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        opened.cx.dispatch_action(ToggleQuickSwitcher);
        settle(opened.cx);
        assert!(opened.app.read_with(opened.cx, DesktopApp::has_open_modal));
        pick(&mut opened, 1)?;
        assert!(!allocated(&opened).contains(&6));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_zoom_key_and_a_page_change_close_the_popup(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_life_mastery(cx)?;
        press(opened.cx, "=");
        assert!(!is_open(&opened));

        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        assert!(is_open(&opened));
        opened
            .app
            .update(opened.cx, |app, cx| app.select_tab(TabId::Notes, cx));
        settle(opened.cx);
        assert!(!is_open(&opened));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn an_unallocated_mastery_can_take_the_effect_that_the_build_keeps(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let xml = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"90\" \
             className=\"Marauder\"/><Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" \
             classId=\"1\" nodes=\"1,2\" masteryEffects=\"{6,102}\"/></Tree></PathOfBuilding>";
        opened.session.update(opened.cx, |session, cx| {
            session.import_build(xml.to_owned(), None, cx);
        });
        settle(opened.cx);
        assert_eq!(effect(&opened, 6), Some(102));

        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        pick(&mut opened, 1)?;
        assert!(allocated(&opened).contains(&6));
        assert_eq!(effect(&opened, 6), Some(102));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_traced_path_stays_in_view_and_survives_an_edit(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let shift = Modifiers::shift();
        opened
            .tab
            .update(opened.cx, |tab, cx| tab.update_modifiers(shift, cx));
        for id in [2, 3, 4] {
            let at = node_position(&opened, id)?;
            opened.cx.simulate_mouse_move(at, None, shift);
        }
        click_node(&mut opened, 4, MouseButton::Left, shift)?;
        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::none(), cx);
        });
        opened.session.update(opened.cx, |session, cx| {
            session.set_build_header(Some(70), None, cx);
        });
        settle(opened.cx);
        assert!(is_open(&opened));
        let path = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.marks.path.clone());
        assert_eq!(path, [2, 3, 4]);

        pick(&mut opened, 0)?;
        assert!([2, 3, 4].iter().all(|id| allocated(&opened).contains(id)));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
