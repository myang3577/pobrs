//! The nodes of the ascendancy of the build in the center of the tree.

use std::collections::HashMap;

use gpui::{Modifiers, TestAppContext, point, px};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data};
use serde_json::{Value, json};

use super::{TestResult, allocated, camera, node_position, open_shell, rich_tree, settle};

const XML: &str = "<PathOfBuilding2>\
     <Build targetVersion=\"0_1\" level=\"90\" className=\"Warrior\" ascendClassName=\"Titan\"/>\
     <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"6\" ascendClassId=\"1\" nodes=\"1,20\"/></Tree>\
     <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"/></Skills>\
     <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
     <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config>\
     </PathOfBuilding2>";
/// The place of the Titan, in tree units right of the center.
const TITAN_X: f64 = 6000.0;

/// The rich tree with the Titan start (20) and its multiple-choice notable (21), 200 below.
fn titan_tree() -> Result<Value, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(rich_tree(Game::Poe2)?)?;
    let background =
        |x: f64| json!({"x": x, "y": 0.0, "width": 1500.0, "height": 1500.0, "image": "Classes"});
    raw["classes"][0]["background"] = background(0.0);
    raw["classes"][0]["ascendancies"][0]["background"] = background(TITAN_X);
    let parts: HashMap<&str, Vec<Value>> = HashMap::from([
        (
            "groups",
            vec![
                json!({"id": 20, "x": TITAN_X, "y": 0.0, "orbits": [0], "nodes": [20]}),
                json!({"id": 21, "x": TITAN_X, "y": 200.0, "orbits": [0], "nodes": [21]}),
            ],
        ),
        (
            "nodes",
            vec![
                json!({"id": 20, "name": "Titan", "kind": "ascendancy_start", "out_edges": [21],
                       "in_edges": []}),
                json!({"id": 21, "name": "Crushing Choice", "kind": "notable", "out_edges": [],
                "in_edges": [20], "variants": [
                    {"effect_id": 41, "name": "Strong", "stats": ["+20 to Strength"]},
                    {"effect_id": 42, "name": "Quick", "stats": ["+20 to Dexterity"]},
                ]}),
            ],
        ),
    ]);
    for (key, values) in parts {
        let list = raw[key].as_array_mut().ok_or("no list")?;
        for mut value in values {
            if key == "nodes" {
                let id = value["id"].clone();
                for (field, filled) in [
                    ("ascendancy_name", json!("Titan")),
                    ("group_id", id),
                    ("orbit", json!(0)),
                    ("orbit_index", json!(0)),
                    ("stats", json!([])),
                    ("mastery_effect_ids", json!([])),
                    ("unlock_nodes", json!([])),
                    ("free_allocate", json!(false)),
                    ("grant_passive_points", json!(0)),
                ] {
                    value[field] = filled;
                }
            }
            list.push(value);
        }
    }
    Ok(raw)
}

#[gpui::test]
fn a_click_on_the_copy_of_a_node_opens_its_choices_there(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let fixture = DesktopFixture::new("tree_center_ascendancy")?;
        let data = fixture.write_game_data_with_tree(
            "data",
            &serde_json::from_value(titan_tree()?)?,
            &desktop_game_data(Game::Poe2)?,
        )?;
        let opened = open_shell(fixture, &data, &[Game::Poe2], Game::Poe2, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.import_build(XML.to_owned(), None, cx);
        });
        settle(opened.cx);

        let scale = camera(&opened)?.scale;
        #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
        let way = point(px((TITAN_X * scale) as f32), px(0.0));
        let copy = node_position(&opened, 21)? - way;
        opened.cx.simulate_mouse_move(copy, None, Modifiers::none());
        settle(opened.cx);
        let hover = opened.tab.read_with(opened.cx, |tab, _| {
            tab.pointer.hover.as_ref().map(|h| h.node)
        });
        assert_eq!(hover, Some(21));

        opened.cx.simulate_click(copy, Modifiers::none());
        settle(opened.cx);
        let option = opened
            .cx
            .debug_bounds("node-choice-0")
            .ok_or("no such option")?;
        let distance = |at: gpui::Point<gpui::Pixels>| (option.center() - at).magnitude();
        assert!(distance(copy) < distance(copy + way));
        opened.cx.simulate_click(option.center(), Modifiers::none());
        settle(opened.cx);
        assert!(allocated(&opened).contains(&21));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
