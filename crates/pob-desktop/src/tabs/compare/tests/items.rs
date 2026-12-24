//! The Items view: the rows of both builds, the copies, the set selects, expanded mode, and the
//! hover previews of an item card with its stat changes, the stat changes of `Equip`, and the tree
//! around a jewel socket.

use std::time::Duration;

use gpui::{KeyUpEvent, Keystroke, Modifiers, TestAppContext, point, px, size};
use pob_build::ComparedItemPlace;
use pob_session::BuildView;

use super::CompareTest;
use crate::tabs::compare::CompareSubView;
use crate::tabs::compare::CompareTab;

/// A build with a ring, a second item set, and a jewel in socket 5.
const PRIMARY_XML: &str = r#"<PathOfBuilding>
  <Build targetVersion="3_0" level="50" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2,5"><Sockets>
    <Socket nodeId="5" itemId="2"/></Sockets></Spec></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength</Item>
    <Item id="2">Rarity: RARE
Ring Eye
Crimson Jewel
+5 to Strength</Item>
    <ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet>
    <ItemSet id="2" title="Other"/>
  </Items>
</PathOfBuilding>"#;

/// The tab on the Items view, with [`PRIMARY_XML`] compared with a copy that has another ring.
fn open_items<'a>(name: &str, cx: &'a mut TestAppContext) -> Option<CompareTest<'a>> {
    let mut test = CompareTest::open(name, Some(PRIMARY_XML), cx)?;
    // Tall enough for the jewel rows below the slots.
    test.cx.simulate_resize(size(px(1500.), px(1800.)));
    let compared = PRIMARY_XML.replace(
        "Doom Bite\nSteel Ring\n+10 to Strength",
        "Gale Loop\nSteel Ring\n+20 to Strength\n+5 to Dexterity",
    );
    test.compare(&compared, "Rival");
    test.show(CompareSubView::Items);
    Some(test)
}

impl CompareTest<'_> {
    fn build(&mut self) -> Option<BuildView> {
        self.session
            .read_with(self.cx, |session, _| session.build().cloned())
    }

    fn compared(&mut self) -> Option<BuildView> {
        let model = self.model();
        model.read_with(self.cx, |model, _| model.compared().cloned())
    }

    fn ring_title(&mut self) -> Option<String> {
        self.build()?
            .items
            .into_iter()
            .find(|item| item.slot == "Ring 1")
            .map(|item| item.title)
    }

    fn item_count(&mut self) -> usize {
        self.build().map_or(0, |build| build.all_items.len())
    }

    fn hover(&mut self, selector: &str) {
        if let Some(bounds) = self.bounds(selector) {
            self.cx
                .simulate_mouse_move(bounds.center(), None, Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    fn leave(&mut self) {
        self.cx
            .simulate_mouse_move(point(px(5.), px(1795.)), None, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Copies the compared ring to the active build, without the button.
    fn copy_ring(&mut self) {
        let ring = ComparedItemPlace::Slot("Ring 1".to_owned());
        let rival = self.shown_index();
        self.session.update(self.cx, |session, cx| {
            session.run_edit(
                move |session| session.copy_compared_item(rival, &ring, false),
                cx,
            );
        });
        self.cx.run_until_parked();
    }

    /// Presses and releases Enter, which clicks the focused button.
    fn press_enter(&mut self) {
        self.cx.simulate_keystrokes("enter");
        let keystroke = Keystroke::parse("enter");
        assert!(keystroke.is_ok(), "parse enter");
        if let Ok(keystroke) = keystroke {
            self.cx.simulate_event(KeyUpEvent { keystroke });
        }
        self.cx.run_until_parked();
    }

    /// Picks the next option of the select `selector`.
    fn pick_next(&mut self, selector: &str) {
        self.click(selector);
        self.cx.simulate_keystrokes("down enter");
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn the_menu_of_a_row_copies_and_equips_the_compared_item(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_menu", cx) else {
        return;
    };
    let count = test.item_count();
    // Copy to my build | Equip
    test.choose_in_menu("compare-row-ring-1", "down enter");
    assert_eq!(test.item_count(), count + 1);
    assert_eq!(test.ring_title().as_deref(), Some("Doom Bite — Steel Ring"));
    test.choose_in_menu("compare-row-ring-1", "down down enter");
    assert_eq!(test.ring_title().as_deref(), Some("Gale Loop — Steel Ring"));
}

#[gpui::test]
fn each_slot_shows_the_item_of_each_build(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_rows", cx) else {
        return;
    };
    for selector in [
        "compare-items-equipment",
        "compare-row-helmet",
        "compare-item-ring-1-primary",
        "compare-item-ring-1-compared",
        "compare-equip-ring-1",
        "compare-items-jewels",
        "compare-socket-label-5",
    ] {
        assert!(test.shows(selector), "{selector} shows");
    }
    let ring = test.bounds("compare-row-ring-1");
    let copy = test.bounds("compare-copy-ring-1");
    assert!(
        ring.zip(copy)
            .is_some_and(|(ring, copy)| ring.contains(&copy.center())),
        "the copies sit in the row"
    );
}

#[gpui::test]
fn buy_opens_buy_similar_of_the_compared_item(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_buy", cx) else {
        return;
    };
    let tab = test.tab.clone();
    assert!(!tab.read_with(test.cx, CompareTab::has_open_modal));
    test.click("compare-buy-ring-1");
    assert!(tab.read_with(test.cx, CompareTab::has_open_modal));
    assert!(tab.read_with(test.cx, |tab, _| tab.dialog().is_some()));
}

#[gpui::test]
fn copies_a_compared_item_and_equips_it_with_equip(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_copy", cx) else {
        return;
    };
    let before = test.item_count();
    test.click("compare-copy-ring-1");
    assert_eq!(test.item_count(), before + 1);
    assert_eq!(test.ring_title().as_deref(), Some("Doom Bite — Steel Ring"));
    test.click("compare-equip-ring-1");
    assert_eq!(test.ring_title().as_deref(), Some("Gale Loop — Steel Ring"));
    assert_eq!(test.item_count(), before + 2);
}

#[gpui::test]
fn selects_the_item_set_of_each_build(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_sets", cx) else {
        return;
    };
    assert!(test.shows("compare-items-tree-set-primary"));
    assert!(test.shows("compare-items-tree-set-compared"));
    test.pick_next("compare-items-item-set-compared");
    assert_eq!(test.compared().map(|b| b.sets.active_item_set), Some(2));
    assert_eq!(test.build().map(|b| b.sets.active_item_set), Some(1));
    test.pick_next("compare-items-item-set-primary");
    assert_eq!(test.build().map(|b| b.sets.active_item_set), Some(2));
}

#[gpui::test]
fn expanded_mode_shows_the_modifiers_with_the_copies_over_the_compared_item(
    cx: &mut TestAppContext,
) {
    let Some(mut test) = open_items("compare_items_expanded", cx) else {
        return;
    };
    assert!(!test.shows("compare-mods-ring-1-primary"));
    test.click("compare-items-expanded");
    let other = test.bounds("compare-mods-ring-1-compared");
    let copy = test.bounds("compare-copy-ring-1");
    assert!(test.shows("compare-mods-ring-1-primary"));
    assert!(
        other
            .zip(copy)
            .is_some_and(|(other, copy)| copy.left() >= other.left()),
        "Copy sits over the compared item"
    );
    assert!(!test.shows("compare-row-ring-1"));
}

#[gpui::test]
fn the_card_of_an_item_shows_beside_its_name(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_card", cx) else {
        return;
    };
    test.hover("compare-item-ring-1-compared");
    let name = test.bounds("compare-item-ring-1-compared");
    let card = test.bounds("compare-item-preview");
    assert!(
        name.zip(card)
            .is_some_and(|(name, card)| card.left() >= name.right() || card.right() <= name.left()),
        "the card floats beside the name"
    );
    test.leave();
    assert!(!test.shows("compare-item-preview"));
}

#[gpui::test]
fn the_card_of_an_item_shows_the_stat_changes_of_its_build(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_card_changes", cx) else {
        return;
    };
    let removes = "compare-item-card: Remove from Ring 1";
    for side in ["compared", "primary"] {
        test.hover(&format!("compare-item-ring-1-{side}"));
        test.cx
            .background_executor
            .advance_clock(Duration::from_millis(200));
        test.cx.run_until_parked();
        // Each build wears its own ring, so its card shows taking the ring off.
        assert!(
            test.shows(removes),
            "the {side} card shows its stat changes"
        );
        test.leave();
    }
}

#[gpui::test]
fn equip_shows_the_stat_changes_left_of_the_button(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_equip_preview", cx) else {
        return;
    };
    test.hover("compare-equip-ring-1");
    let equip = test.bounds("compare-equip-ring-1");
    let preview = test.bounds("compare-equip-preview");
    assert!(
        equip
            .zip(preview)
            .is_some_and(|(equip, preview)| preview.right() <= equip.left()),
        "the stat changes float left of Equip"
    );
    assert!(
        !test.shows("compare-equip-calculating"),
        "the stat changes are calculated"
    );
    test.leave();
    assert!(!test.shows("compare-equip-preview"));
}

#[gpui::test]
fn the_stat_changes_of_equip_calculate_again_after_a_build_change(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_equip_again", cx) else {
        return;
    };
    // The first edit ends the notice of the import above the tab, which moves the rows.
    test.copy_ring();
    test.hover("compare-equip-ring-1");
    assert!(!test.shows("compare-equip-calculating"));
    let equip = test.bounds("compare-equip-ring-1");
    let before = test.item_count();
    test.copy_ring();
    assert_eq!(test.item_count(), before + 1);
    assert_eq!(test.bounds("compare-equip-ring-1"), equip, "Equip stays");
    assert!(
        test.shows("compare-equip-preview"),
        "the pointer is on Equip"
    );
    assert!(
        !test.shows("compare-equip-calculating"),
        "the stat changes of the edited build are calculated"
    );
}

#[gpui::test]
fn the_stat_changes_of_equip_calculate_again_after_enter_on_equip(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_equip_enter", cx) else {
        return;
    };
    let items = test.tab.read_with(test.cx, |tab, _| tab.items.clone());
    let name = items.read_with(test.cx, |items, _| {
        items.focus_handle("compare-item-ring-1-compared")
    });
    test.focus(name);
    // Copy, then Equip.
    test.tab();
    test.tab();
    assert!(test.shows("compare-equip-preview"));
    test.press_enter();
    assert_eq!(test.ring_title().as_deref(), Some("Gale Loop — Steel Ring"));
    assert!(test.shows("compare-equip-preview"), "Equip keeps the focus");
    assert!(
        !test.shows("compare-equip-calculating"),
        "the stat changes of the edited build are calculated"
    );
}

#[gpui::test]
fn a_jewel_socket_label_shows_the_tree_around_the_socket_above_it(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_socket", cx) else {
        return;
    };
    test.hover("compare-socket-label-5");
    let label = test.bounds("compare-socket-label-5");
    let preview = test.bounds("compare-socket-preview");
    assert!(
        label
            .zip(preview)
            .is_some_and(|(label, preview)| preview.bottom() <= label.top() + px(1.)),
        "the tree floats above the label"
    );
    test.leave();
    assert!(!test.shows("compare-socket-preview"));
}

#[gpui::test]
fn the_focus_shows_the_previews_that_the_hover_shows(cx: &mut TestAppContext) {
    let Some(mut test) = open_items("compare_items_focus", cx) else {
        return;
    };
    let items = test.tab.read_with(test.cx, |tab, _| tab.items.clone());
    let handle = |test: &mut CompareTest<'_>, selector: &str| {
        items.read_with(test.cx, |items, _| items.focus_handle(selector))
    };

    let name = handle(&mut test, "compare-item-ring-1-compared");
    test.focus(name);
    assert!(test.shows("compare-item-preview"));
    // Copy, then Equip.
    test.tab();
    assert!(!test.shows("compare-item-preview"));
    test.tab();
    assert!(test.shows("compare-equip-preview"));
    test.blur();
    assert!(!test.shows("compare-equip-preview"));

    let socket = handle(&mut test, "compare-socket-label-5");
    test.focus(socket);
    assert!(test.shows("compare-socket-preview"));
    test.blur();
    assert!(!test.shows("compare-socket-preview"));
}
