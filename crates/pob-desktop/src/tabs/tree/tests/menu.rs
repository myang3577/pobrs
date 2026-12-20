//! GPUI tests for the context menu of a passive tree node.

use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use pob_core::Game;
use pob_session::edit::tree_choices::TreeChoice;
use rubigo::MenuItem;

use super::{Opened, TestResult, allocated, click_node, open_rich, settle};
use crate::tabs::tree::TreeTabEvent;
use crate::widgets::context_menu::test_support::{entry, labels, run};

const JEWEL: &str =
    "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel\n--------\n+5% to maximum Life\n";

fn menu(opened: &mut Opened<'_>, id: u32) -> Vec<MenuItem> {
    opened.tab.update(opened.cx, |tab, cx| {
        tab.node_menu(id, point(px(0.), px(0.)), cx)
    })
}

fn allocate(opened: &mut Opened<'_>, ids: &'static [u32]) {
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(move |session| session.allocate_passive_nodes(ids, 0), cx);
    });
    settle(opened.cx);
}

#[gpui::test]
fn a_notable_menu_allocates_copies_its_name_and_opens_its_wiki_page(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let items = menu(&mut opened, 2);
        assert_eq!(
            labels(&items),
            ["Allocate", "|", "Copy name", "|", "Open wiki page"]
        );

        run(&items, "Allocate", opened.cx)?;
        assert!(allocated(&opened).contains(&2));
        assert_eq!(labels(&menu(&mut opened, 2))[0], "Unallocate");

        run(&items, "Copy name", opened.cx)?;
        let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("Brute"));

        run(&items, "Open wiki page", opened.cx)?;
        assert_eq!(
            opened.cx.opened_url().as_deref(),
            Some("https://www.poewiki.net/wiki/Brute")
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_right_click_opens_the_menu_and_ctrl_right_click_does_not(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        // The first entry of the menu allocates the node.
        click_node(&mut opened, 2, MouseButton::Right, Modifiers::none())?;
        opened.cx.simulate_keystrokes("down enter");
        settle(opened.cx);
        assert!(allocated(&opened).contains(&2));

        opened.cx.simulate_modifiers_change(Modifiers::control());
        click_node(&mut opened, 3, MouseButton::Right, Modifiers::control())?;
        opened.cx.simulate_modifiers_change(Modifiers::none());
        opened.cx.simulate_keystrokes("down enter");
        settle(opened.cx);
        assert!(
            !allocated(&opened).contains(&3),
            "Ctrl+right click zooms only"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn an_allocated_mastery_menu_chooses_its_effect(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        assert!(!labels(&menu(&mut opened, 6)).contains(&"Choose effect..."));
        allocate(&mut opened, &[2, 6]);

        run(&menu(&mut opened, 6), "Choose effect...", opened.cx)?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.mastery.is_open())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_poe2_attribute_menu_checks_and_chooses_the_attribute(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let items = menu(&mut opened, 4);
        assert_eq!(
            labels(&items),
            [
                "Allocate",
                "|",
                "Strength",
                "Dexterity",
                "Intelligence",
                "|",
                "Add note...",
                "|",
                "Copy name",
                "|",
                "Open wiki page"
            ]
        );
        assert_eq!(entry(&items, "Dexterity")?.check_state(), Some(false));

        run(&items, "Dexterity", opened.cx)?;
        assert!(allocated(&opened).contains(&4));
        let items = menu(&mut opened, 4);
        assert_eq!(entry(&items, "Dexterity")?.check_state(), Some(true));
        assert_eq!(entry(&items, "Strength")?.check_state(), Some(false));

        run(&items, "Intelligence", opened.cx)?;
        let items = menu(&mut opened, 4);
        assert_eq!(entry(&items, "Intelligence")?.check_state(), Some(true));

        run(&items, "Open wiki page", opened.cx)?;
        assert_eq!(
            opened.cx.opened_url().as_deref(),
            Some("https://www.poe2wiki.net/wiki/Intelligence")
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_socket_menu_edits_and_removes_its_jewel(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        allocate(&mut opened, &[2, 5]);
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.add_item(JEWEL), cx);
        });
        settle(opened.cx);
        let item_id = opened
            .session
            .read_with(opened.cx, |session, _| {
                session
                    .build()
                    .and_then(|b| b.all_items.first().map(|i| i.id))
            })
            .ok_or("the build has no jewel")?;
        opened.session.update(opened.cx, |session, cx| {
            let choice = TreeChoice::Jewel {
                node_id: 5,
                item_id: Some(item_id),
            };
            session.make_tree_choice(choice, cx);
        });
        settle(opened.cx);

        let items = menu(&mut opened, 5);
        assert_eq!(
            labels(&items),
            [
                "Unallocate",
                "|",
                "Choose jewel...",
                "Edit jewel",
                "|",
                "Copy name",
                "|",
                "Open wiki page",
                "|",
                "Remove jewel"
            ]
        );
        assert!(entry(&items, "Remove jewel")?.is_danger());

        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = events.clone();
        let _subscription = opened.cx.update(|_, cx| {
            cx.subscribe(&opened.tab, move |_, event: &TreeTabEvent, _| {
                if let TreeTabEvent::EditItem(id) = event {
                    seen.borrow_mut().push(*id);
                }
            })
        });
        run(&items, "Edit jewel", opened.cx)?;
        assert_eq!(*events.borrow(), [item_id]);

        run(&items, "Open wiki page", opened.cx)?;
        assert_eq!(
            opened.cx.opened_url().as_deref(),
            Some("https://www.poewiki.net/wiki/Watcher's_Eye")
        );

        run(&items, "Remove jewel", opened.cx)?;
        let socketed = opened.session.read_with(opened.cx, |session, _| {
            session.build().and_then(|b| {
                b.jewel_sockets
                    .iter()
                    .find(|socket| socket.node_id == 5)
                    .and_then(|socket| socket.item_id)
            })
        });
        assert_eq!(socketed, None);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
