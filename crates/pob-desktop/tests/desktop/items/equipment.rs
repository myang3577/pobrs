//! The picture of the gear: the slots, the flask check boxes, the weapon set buttons, and the
//! panel of the selected slot.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext, px, size};
use pob_build::PlannerNoteTarget;
use pob_desktop::tabs::items::HoverPlace;
use pob_fixtures::{DesktopFixture, item_base};
use serde_json::json;

use super::{ITEMS_XML, ItemsShell, open_items, open_items_with, write_poe1_data};

#[gpui::test]
fn a_selected_slot_equips_an_item_of_the_build_and_unequip_empties_it(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_equip", ITEMS_XML, cx) else {
        return;
    };
    assert_eq!(shell.item_in("Ring 2"), None);
    shell.click("slot-Ring 2");
    let tab = shell.tab();
    let selection = tab.read_with(shell.cx, |tab, _| tab.selection().clone());
    assert_eq!(selection, HoverPlace::Slot("Ring 2".to_owned()));
    assert!(shell.cx.debug_bounds("selected-unequip").is_none());

    shell.click("upgrade-equip-Gale Coil, Iron Ring");
    assert_eq!(shell.item_in("Ring 2"), Some(3));
    assert!(shell.cx.debug_bounds("selected-item-card").is_some());

    shell.click("selected-unequip");
    assert_eq!(shell.item_in("Ring 2"), None);
}

#[gpui::test]
fn undo_puts_the_replaced_item_back(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_undo", ITEMS_XML, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.click("upgrade-equip-Gale Coil, Iron Ring");
    assert_eq!(shell.item_in("Ring 1"), Some(3));
    shell.keys("secondary-z");
    assert_eq!(shell.item_in("Ring 1"), Some(1));
}

/// The open item is the selection. An item that a slot holds selects the slot, also when it goes
/// there while it is selected.
#[gpui::test]
fn an_open_item_selects_its_slot(cx: &mut TestAppContext) {
    // An item with an unknown base fits each slot, so the rings need their bases.
    let rings =
        ["Steel Ring", "Iron Ring"].map(|name| item_base(name, "Ring", &["ring", "default"]));
    let data = |fixture: &DesktopFixture| write_poe1_data(fixture, json!({ "bases": rings }));
    let Some(mut shell) = open_items_with("items_slot_select", ITEMS_XML, data, cx) else {
        return;
    };
    let selection = |shell: &mut ItemsShell<'_>| {
        let tab = shell.tab();
        tab.read_with(shell.cx, |tab, _| tab.selection().clone())
    };
    let gale = "upgrade-row-Gale Coil, Iron Ring";
    shell.click("slot-Ring 1");
    shell.double_click(gale);
    shell.click("display-cancel");
    assert_eq!(selection(&mut shell), HoverPlace::Pool(3));
    shell.click("selected-equip");
    assert_eq!(shell.item_in("Ring 1"), Some(3));
    let ring = HoverPlace::Slot("Ring 1".to_owned());
    assert_eq!(selection(&mut shell), ring);

    shell.click("slot-Helmet");
    shell.choose_gear("Show all items");
    shell.double_click(gale);
    shell.click("display-cancel");
    assert_eq!(selection(&mut shell), ring);
}

/// The page does not scroll sideways and its columns do not overlap at any width.
#[gpui::test]
fn the_panels_stay_in_the_page_at_each_width(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_widths", ITEMS_XML, cx) else {
        return;
    };
    for width in [900., 1000., 1150., 1280., 1400., 1440., 1920.] {
        shell.cx.simulate_resize(size(px(width), px(900.)));
        shell.cx.run_until_parked();
        let page = shell.bounds("items-tab");
        let left = shell.bounds("gear-more");
        let right = shell.bounds("detail-scroll");
        assert!(left.left() >= page.left(), "{left:?} in {page:?}");
        assert!(right.right() <= page.right(), "{right:?} in {page:?}");
        assert!(
            left.right() <= right.left() || left.bottom() <= right.top(),
            "{left:?} and {right:?} overlap at {width}"
        );
    }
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
    assert!(shell.cx.debug_bounds("slot-Weapon 1").is_some());
    assert!(shell.cx.debug_bounds("slot-Weapon 1 Swap").is_none());

    shell.click("weapon-set-2");
    assert_eq!(shell.build().map(|build| build.sets.weapon_set), Some(2));
    assert!(shell.cx.debug_bounds("slot-Weapon 1 Swap").is_some());
    assert!(shell.cx.debug_bounds("slot-Weapon 1").is_none());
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
    shell.click("slot-Helmet");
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
    shell.click("slot-Helmet");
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
