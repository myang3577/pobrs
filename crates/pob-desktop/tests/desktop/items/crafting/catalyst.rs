//! Saved over-cap catalyst quality behavior in the `PoE` 2 crafting controls.

use gpui::TestAppContext;
use pob_core::Game;

use super::{item_build, open_slot, revision};
use crate::items::open_items;

const OVER_CAP_RING: &str = "Item Class: Rings
Rarity: RARE
Loop
Breach Ring
Catalyst: Flesh
CatalystQuality: 50
Implicits: 1
+20% to Maximum Quality";

#[gpui::test]
fn poe2_over_cap_catalyst_quality_stays_on_blur_and_catalyst_switch(cx: &mut TestAppContext) {
    let xml = item_build(Game::Poe2, "Ring 1", OVER_CAP_RING);
    let Some(mut shell) = open_items("items_poe2_over_cap_catalyst", &xml, cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 1");
    assert!(
        shell
            .build()
            .and_then(|build| build.display_item)
            .is_some_and(|item| {
                item.craft_state.catalyst.as_deref() == Some("Flesh")
                    && item.craft_state.catalyst_quality == Some(50)
                    && item.craft_state.max_catalyst_quality == 40
            })
    );

    let before = revision(&mut shell);
    shell.click("catalyst-quality");
    shell.keys("enter");
    shell.keys("tab");
    assert_eq!(revision(&mut shell), before);
    assert!(shell.display_raw().contains("CatalystQuality: 50"));

    shell.pick("item-catalyst", "neural");
    assert!(
        shell
            .display_raw()
            .contains("Catalyst: Neural\nCatalystQuality: 50")
    );
    assert!(
        shell
            .build()
            .and_then(|build| build.display_item)
            .is_some_and(|item| {
                item.craft_state.catalyst.as_deref() == Some("Neural")
                    && item.craft_state.catalyst_quality == Some(50)
            })
    );

    shell.click("catalyst-quality");
    shell.keys("secondary-a");
    shell.cx.simulate_input("50");
    shell.keys("enter");
    assert!(shell.display_raw().contains("CatalystQuality: 40"));

    shell.pick("item-catalyst", "cat");
    assert!(!shell.display_raw().contains("Catalyst:"));
    shell.pick("item-catalyst", "flesh");
    assert!(
        shell
            .display_raw()
            .contains("Catalyst: Flesh\nCatalystQuality: 40")
    );
}
