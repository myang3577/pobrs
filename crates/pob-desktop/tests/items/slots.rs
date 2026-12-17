//! The slot column: the slot drop-downs, the flask check boxes, and the weapon set buttons.

use gpui::TestAppContext;

use crate::{ITEMS_XML, open_items};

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

#[gpui::test]
fn the_flask_check_box_turns_the_flask_on_and_off(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_flask_toggle", ITEMS_XML, cx) else {
        return;
    };
    let active = |shell: &mut crate::ItemsShell<'_>| {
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
  <Build level="90" className="Sorceress"/>
  <Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Storm Crown
Iron Crown
+20 to maximum Life</Item>
    <ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet>
  </Items>
</PathOfBuilding2>"#;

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
    let saved = std::rc::Rc::new(std::cell::RefCell::new(None));
    let out = std::rc::Rc::clone(&saved);
    let query = shell.store.read_with(shell.cx, |store, cx| {
        store.query(
            |wb| {
                wb.build_planner_note(&pob_app::PlannerNoteTarget::Slot {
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
    assert!(
        saved
            .borrow()
            .as_ref()
            .is_some_and(|note| note.note.contains("Storm Crown")),
        "saving persists the inserted item text"
    );
}
