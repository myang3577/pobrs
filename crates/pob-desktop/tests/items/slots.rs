//! The slot column: the slot drop-downs, the flask check boxes, and the weapon set buttons.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_build::PlannerNoteTarget;

use crate::{ITEMS_XML, ItemsShell, open_items};

#[gpui::test]
fn a_slot_drop_down_equips_an_item_and_none_empties_the_slot(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_equip", ITEMS_XML, cx) else {
        return;
    };
    assert_eq!(shell.item_in("Ring 2"), None);

    shell.click("slot-select-Ring 2");
    shell.keys("g a l e enter");
    assert_eq!(shell.item_in("Ring 2"), Some(3));

    shell.click("slot-select-Ring 2");
    shell.keys("n o n e enter");
    assert_eq!(shell.item_in("Ring 2"), None);
}

/// The highlighted option of a slot drop-down shows the card of its item
/// (`ItemSlotControl.lua:58-66`).
#[gpui::test]
fn a_slot_option_shows_the_card_of_its_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_option_card", ITEMS_XML, cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("item-card-base-Iron Ring").is_none());
    shell.click("slot-select-Ring 2");
    shell.keys("g a l e");
    assert!(
        shell.cx.debug_bounds("item-card-base-Iron Ring").is_some(),
        "the card of Gale Coil shows beside its option"
    );
}

#[gpui::test]
fn the_flask_check_box_turns_the_flask_on_and_off(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_flask_toggle", ITEMS_XML, cx) else {
        return;
    };
    let active = |shell: &mut ItemsShell<'_>| {
        shell.build().and_then(|build| {
            build
                .items
                .iter()
                .find(|item| item.slot == "Flask 1")
                .map(|item| item.active)
        })
    };
    assert_eq!(active(&mut shell), Some(false));
    shell.click("activate-Flask 1");
    assert_eq!(active(&mut shell), Some(true));
    shell.click("activate-Flask 1");
    assert_eq!(active(&mut shell), Some(false));
}

#[gpui::test]
fn the_weapon_set_buttons_show_the_slots_of_the_chosen_set(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_weapon_sets", ITEMS_XML, cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("slot-select-Weapon 1").is_some());
    assert!(shell.cx.debug_bounds("slot-select-Weapon 1 Swap").is_none());

    shell.click("weapon-set-2");
    assert_eq!(shell.build().map(|build| build.sets.weapon_set), Some(2));
    assert!(shell.cx.debug_bounds("slot-select-Weapon 1 Swap").is_some());
    assert!(shell.cx.debug_bounds("slot-select-Weapon 1").is_none());
}

const POE2_XML: &str = r#"<PathOfBuilding2>
  <Build targetVersion="0_1" level="90" className="Sorceress"/>
  <Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" nodes=""/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Storm Crown
Iron Crown
+20 to maximum Life</Item>
    <ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet>
  </Items>
</PathOfBuilding2>"#;

/// The saved planner note of the Helmet slot.
fn helmet_note(shell: &mut ItemsShell<'_>) -> String {
    let saved = Rc::new(RefCell::new(None));
    let out = Rc::clone(&saved);
    let query = shell.session.read_with(shell.cx, |session, cx| {
        session.query(
            |session| {
                session.build_planner_note(&PlannerNoteTarget::Slot {
                    slot: "Helmet".to_owned(),
                })
            },
            cx,
        )
    });
    shell
        .cx
        .spawn(async move |_| {
            *out.borrow_mut() = query.await.ok();
        })
        .detach();
    shell.cx.run_until_parked();
    saved.take().map_or_default(|note| note.note)
}

#[gpui::test]
fn the_note_button_of_a_poe2_slot_opens_its_planner_note(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_note", POE2_XML, cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("slot-note-Helmet").is_some());
    shell.click("slot-note-Helmet");
    let open = shell
        .app
        .read_with(shell.cx, pob_desktop::DesktopApp::has_open_modal);
    assert!(open, "the note editor opens");

    shell.click("planner-note-add-item-text");
    shell.click("planner-note-save");
    let open = shell
        .app
        .read_with(shell.cx, pob_desktop::DesktopApp::has_open_modal);
    assert!(!open, "saving closes the note editor");
    assert!(
        helmet_note(&mut shell).contains("Storm Crown"),
        "saving persists the inserted item text"
    );
}

/// The note editor focuses its text area, and closing it returns focus to the note button.
#[gpui::test]
fn the_planner_note_returns_focus_to_its_note_button(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_note_focus", POE2_XML, cx) else {
        return;
    };
    let button = shell.bounds("slot-note-Helmet").center();
    shell
        .cx
        .simulate_mouse_down(button, MouseButton::Left, Modifiers::default());
    let opener = shell.cx.update(|window, cx| window.focused(cx));
    assert!(opener.is_some(), "the note button takes focus");
    shell
        .cx
        .simulate_mouse_up(button, MouseButton::Left, Modifiers::default());
    shell.cx.run_until_parked();

    shell.cx.simulate_input("Typed note");
    shell.click("planner-note-save");
    let focused = shell.cx.update(|window, cx| window.focused(cx));
    assert_eq!(focused, opener, "saving returns focus to the note button");
    assert_eq!(
        helmet_note(&mut shell),
        "Typed note",
        "the text area has focus when the editor opens"
    );
}

#[gpui::test]
fn symbol_slot_controls_have_accessible_names(cx: &mut TestAppContext) {
    let Some(shell) = open_items("items_slot_names", ITEMS_XML, cx) else {
        return;
    };
    shell.cx.simulate_accessibility_activation();
    assert!(shell.cx.refresh().is_ok());
    let tree = shell
        .cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default();
    for name in ["Activate Flask 1", "Weapon set 1", "Weapon set 2"] {
        let label = format!("\"label\": \"{name}\"");
        assert!(tree.contains(&label), "{name} names its control");
    }
}
