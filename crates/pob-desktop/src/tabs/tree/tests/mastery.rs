//! GPUI tests for the mastery selector when the other masteries take every effect.

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data};
use pob_session::edit::tree_choices::TreeChoice;
use serde_json::json;

use super::{Opened, TestResult, allocated, click_node, open_shell, rich_tree, settle};
use crate::app::DesktopApp;

/// The rich tree, where the Armour Mastery (7) next to the Brute (2) has the only effect of the
/// Life Mastery (6).
fn open_shared_masteries(
    cx: &mut TestAppContext,
) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(rich_tree(Game::Poe1)?)?;
    raw["groups"][0]["nodes"] = json!([1, 2, 3, 4, 5, 6, 7, 9]);
    let nodes = raw["nodes"].as_array_mut().ok_or("no nodes")?;
    for node in nodes.iter_mut() {
        match node["id"].as_u64() {
            Some(2) => node["out_edges"] = json!([3, 5, 6, 7]),
            Some(6) => node["mastery_effect_ids"] = json!([101]),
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
    open_shell(fixture, &data, &[Game::Poe1], Game::Poe1, cx)
}

#[gpui::test]
fn a_mastery_without_a_free_effect_opens_no_selector_and_blocks_no_input(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_shared_masteries(cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2, 7], 0), cx);
            let choice = TreeChoice::Mastery {
                node_id: 7,
                effect_id: Some(101),
            };
            session.make_tree_choice(choice, cx);
        });
        settle(opened.cx);

        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        let (selector_open, modal_open) = opened.tab.read_with(opened.cx, |tab, _| {
            (tab.mastery.is_open(), tab.has_open_modal())
        });
        assert!(!selector_open, "nothing to choose, so no selector");
        assert!(!modal_open);
        assert!(!opened.app.read_with(opened.cx, DesktopApp::has_open_modal));
        assert!(!allocated(&opened).contains(&6));

        click_node(&mut opened, 3, MouseButton::Left, Modifiers::none())?;
        assert!(allocated(&opened).contains(&3), "the tree takes clicks");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
