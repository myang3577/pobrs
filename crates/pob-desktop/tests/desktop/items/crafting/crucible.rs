//! The saved Crucible nodes of a display item.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
};
use pob_core::Game;
use pob_desktop::tabs::items::dialogs::CrucibleDialog;
use pob_fixtures::DesktopFixture;
use serde_json::json;

use super::{base, dialog_is, item_build, open_slot, painted, revision};
use crate::items::{ItemsShell, open_items_with, write_tables};

const SHIELD: &str = "Rarity: RARE
Stone Wall
Splintered Tower Shield
Implicits: 0
+10 to maximum Life
{crucible}+20 to maximum Life
{crucible}+2% Chance to Block";

const SWORD_ONE: &str = "Rarity: RARE
Blade One
Rusted Sword
Implicits: 0
+10 to maximum Life";

const SWORD_TWO: &str = "Rarity: RARE
Blade Two
Rusted Sword
Implicits: 0
+50 to maximum Life";

fn data(fixture: &DesktopFixture) -> PathBuf {
    let mut sword = base("Rusted Sword", "One Handed Sword", "sword");
    sword["weapon"] = json!({
        "phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0,
        "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
        "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 11, "reload_time_base": null,
    });
    write_tables(
        fixture,
        Game::Poe1,
        json!({
            "bases": [base("Splintered Tower Shield", "Shield", "shield"), sword],
            "crucible": {
                "caster_uniques": [], "minion_uniques": [],
                "mods": [{
                    "id": "WeaponTreeLocalArmourLocalBlock1", "tier": 1, "locations": [1],
                    "lines": ["+20 to maximum Life", "+2% Chance to Block"], "tags": [],
                    "weights": [["shield", 500], ["sword", 500], ["default", 0]],
                }],
            },
        }),
    )
}

/// Dispatches a click before the test executor can finish the dialog's background load.
fn click_before_loading(shell: &mut ItemsShell<'_>, position: Point<Pixels>) {
    shell.cx.update(|window, cx| {
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::none(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    });
}

#[gpui::test]
fn crucible_waits_for_saved_nodes_before_allowing_add(cx: &mut TestAppContext) {
    let xml = item_build(Game::Poe1, "Weapon 2", SHIELD);
    let Some(mut shell) = open_items_with("items_crucible_load", &xml, data, cx) else {
        return;
    };
    open_slot(&mut shell, "Weapon 2");
    let before = shell.display_raw();
    assert!(before.contains("{crucible}+20 to maximum Life"));
    let revision_before = revision(&mut shell);
    let button = shell.bounds("add-crucible").center();
    click_before_loading(&mut shell, button);
    assert!(dialog_is::<CrucibleDialog>(&mut shell));
    assert!(shell.cx.debug_bounds("crucible-node-0").is_none());
    let add = shell.cx.debug_bounds("crucible-add");
    assert!(
        add.is_some(),
        "the Add button is painted while the draft loads"
    );
    if let Some(add) = add {
        click_before_loading(&mut shell, add.center());
    }

    shell.cx.run_until_parked();
    assert!(dialog_is::<CrucibleDialog>(&mut shell));
    assert_eq!(shell.display_raw(), before);
    assert_eq!(revision(&mut shell), revision_before);
    assert!(shell.cx.debug_bounds("crucible-node-0").is_some());

    shell.pick("crucible-node-0", "none");
    shell.hover("crucible-add");
    shell.click("crucible-add");
    assert!(
        !dialog_is::<CrucibleDialog>(&mut shell),
        "the loaded draft can be submitted"
    );
    assert!(
        !shell
            .display_raw()
            .contains("{crucible}+20 to maximum Life")
    );
}

#[gpui::test]
fn crucible_hover_compares_the_edited_slot(cx: &mut TestAppContext) {
    let xml = format!(
        r#"<PathOfBuilding>
  <Build targetVersion="3_0" level="85" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">{SWORD_ONE}</Item>
    <Item id="2">{SWORD_TWO}</Item>
    <ItemSet id="1">
      <Slot name="Weapon 1" itemId="1"/>
      <Slot name="Weapon 2" itemId="2"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#
    );
    let Some(mut shell) = open_items_with("items_crucible_preview", &xml, data, cx) else {
        return;
    };
    open_slot(&mut shell, "Weapon 1");
    shell.click("add-crucible");
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(200));
    shell.cx.run_until_parked();
    shell.pick("crucible-node-0", "+20");
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(200));
    assert!(painted(
        &mut shell,
        "item-dialog-card: Equip in Weapon 1 (replacing Blade One)"
    ));
    assert!(!painted(
        &mut shell,
        "item-dialog-card: Equip in Weapon 2 (replacing Blade Two)"
    ));
}
