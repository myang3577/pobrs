//! Socket count input for a `PoE` 2 item.

use gpui::TestAppContext;
use pob_core::Game;

use super::{item_build, open_slot, revision};
use crate::items::open_items;

const BODY: &str = "Rarity: RARE
Storm Guard
Plate Vest
Sockets: S";

#[gpui::test]
fn poe2_socket_count_rejects_a_fraction_and_accepts_an_integer(cx: &mut TestAppContext) {
    let xml = item_build(Game::Poe2, "Body Armour", BODY);
    let Some(mut shell) = open_items("items_socket_count", &xml, cx) else {
        return;
    };
    open_slot(&mut shell, "Body Armour");
    let before = revision(&mut shell);
    shell.click("sockets-S");
    shell.keys("secondary-a");
    shell.cx.simulate_input("2.8");
    shell.keys("enter");
    assert_eq!(revision(&mut shell), before);
    assert!(shell.display_raw().contains("Sockets: S"));
    shell.keys("secondary-a 2 enter");
    assert_eq!(revision(&mut shell), before + 1);
    assert!(shell.display_raw().contains("Sockets: S S"));
}
