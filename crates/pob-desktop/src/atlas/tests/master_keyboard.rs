//! Keyboard navigation and accessibility state of the Atlas Masters tab.

use gpui::{KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext};
use pob_core::Game;
use serde_json::Value;

use super::{click, open_game_window, settle, show_atlas_tree, snapshot};

const KEYSTONE: &str = "Stitch the Flesh";

#[gpui::test]
fn tab_reaches_keystones_and_enter_and_space_toggle_them(cx: &mut TestAppContext) {
    let (_fixture, (app, _, mut visual)) = open_game_window("atlas_keystone_keys", Game::Poe2, cx)
        .unwrap_or_else(|| unreachable!("the test window opens"));
    show_atlas_tree(&app, &mut visual);
    click(&mut visual, "atlas-tab-masters");
    click(&mut visual, "atlas-master-Doryani");
    visual.simulate_accessibility_activation();
    visual.simulate_keystrokes("tab");
    assert_focused_toggle(&mut visual, KEYSTONE, "Button", "False");

    activate(&mut visual, "enter", None);
    let saved = snapshot(&app, &visual);
    let picks = saved
        .tree
        .active()
        .and_then(|loadout| loadout.master.as_ref());
    assert!(picks.is_some_and(|picks| picks.keystones.contains("DoryaniKeystone1")));
    assert_focused_toggle(&mut visual, KEYSTONE, "Button", "True");

    activate(&mut visual, "space", Some(" "));
    assert_eq!(snapshot(&app, &visual).master_points.used, 0);
    assert_focused_toggle(&mut visual, KEYSTONE, "Button", "False");
}

#[gpui::test]
fn master_arrows_move_focus_and_selection_between_none_and_doryani(cx: &mut TestAppContext) {
    let (_fixture, (app, _, mut visual)) = open_game_window("atlas_master_keys", Game::Poe2, cx)
        .unwrap_or_else(|| unreachable!("the test window opens"));
    show_atlas_tree(&app, &mut visual);
    click(&mut visual, "atlas-tab-masters");
    visual.simulate_accessibility_activation();
    visual.simulate_keystrokes("tab");
    assert_master_radio(&mut visual, "None");

    visual.simulate_keystrokes("right");
    assert_master_radio(&mut visual, "Doryani");
    let saved = snapshot(&app, &visual);
    let master = saved
        .tree
        .active()
        .and_then(|loadout| loadout.master.as_ref());
    assert_eq!(master.map(|picks| picks.master.as_str()), Some("Doryani"));

    visual.simulate_keystrokes("tab");
    assert_focused_toggle(&mut visual, KEYSTONE, "Button", "False");
    visual.simulate_keystrokes("shift-tab");
    assert_master_radio(&mut visual, "Doryani");

    visual.simulate_keystrokes("left");
    assert_master_radio(&mut visual, "None");
    let saved = snapshot(&app, &visual);
    assert!(
        saved
            .tree
            .active()
            .is_some_and(|loadout| loadout.master.is_none())
    );
}

fn activate(visual: &mut VisualTestContext, key: &str, key_char: Option<&str>) {
    visual.simulate_keystrokes(key);
    visual.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: key.to_owned(),
            key_char: key_char.map(str::to_owned),
            modifiers: Modifiers::default(),
        },
    });
}

fn accessibility_tree(visual: &mut VisualTestContext) -> Value {
    settle(visual);
    let tree = visual.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.unwrap_or_else(|| unreachable!("the accessibility tree renders"));
    serde_json::from_str(&tree).unwrap_or_else(|error| unreachable!("{error}"))
}

fn assert_focused_toggle(visual: &mut VisualTestContext, label: &str, role: &str, toggled: &str) {
    let tree = accessibility_tree(visual);
    let focus = tree["gpui_focus"].as_str().unwrap_or_default();
    let aria = &tree["nodes"][focus]["aria"];
    assert_eq!(aria["label"], label, "focused element: {aria}");
    assert_eq!(aria["role"], role);
    assert_eq!(aria["toggled"], toggled);
}

fn assert_master_radio(visual: &mut VisualTestContext, selected: &str) {
    let tree = accessibility_tree(visual);
    let nodes = tree["nodes"]
        .as_object()
        .unwrap_or_else(|| unreachable!("the tree has nodes"));
    let group = nodes.values().find(|node| {
        node["aria"]["role"] == "RadioGroup" && node["aria"]["label"] == "Atlas Master"
    });
    let group = group.unwrap_or_else(|| unreachable!("the Atlas Master radio group renders"));
    let options = group["children"]
        .as_array()
        .unwrap_or_else(|| unreachable!("the group has options"));
    assert_eq!(options.len(), 4);
    for (id, label) in options.iter().zip(["None", "Doryani", "Hilda", "Jado"]) {
        let aria = &tree["nodes"][id.as_str().unwrap_or_default()]["aria"];
        let checked = label == selected;
        assert_eq!(aria["role"], "RadioButton", "{label}");
        assert_eq!(aria["label"], label);
        assert_eq!(aria["toggled"], if checked { "True" } else { "False" });
        assert_eq!(&tree["gpui_focus"] == id, checked, "{label}");
    }
}
