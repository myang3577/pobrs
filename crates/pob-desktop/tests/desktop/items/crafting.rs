//! The crafting controls and dialogs of the display item: Craft item..., the affix slots, the
//! property controls, the custom modifiers, Add modifier..., Anoint..., the modifier range, and
//! the variants.

mod anoint;
mod catalyst;
mod crucible;
mod drafts;
mod sockets;

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Modifiers, TestAppContext, point};

use pob_core::Game;
use pob_desktop::tabs::items::dialogs::{AddModifierDialog, CraftItemDialog, ItemTextDialog};
use pob_fixtures::DesktopFixture;
use serde_json::{Value, json};

use super::{ItemsShell, open_items_with, write_tables};

/// A rare ring with a crafted and a custom modifier, a unique ring with variants and a roll, and a
/// rare amulet.
const CRAFT_XML: &str = r#"<PathOfBuilding>
  <Build targetVersion="3_0" level="85" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
Implicits: 0
+10 to Strength
{crafted}+20 to Dexterity
{custom}+5% to Fire Resistance</Item>
    <Item id="2">Rarity: UNIQUE
Ring of Tests
Steel Ring
Variant: Old
Variant: New
Selected Variant: 1
Implicits: 0
{variant:1}+(10-20) to Strength
{variant:2}+(30-40) to Strength</Item>
    <Item id="3">Rarity: RARE
Glyph Charm
Onyx Amulet
Implicits: 0
+10 to Intelligence</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1"/>
      <Slot name="Ring 2" itemId="2"/>
      <Slot name="Amulet" itemId="3"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

/// A build with the item `raw` in `slot`.
pub(crate) fn item_build(game: Game, slot: &str, raw: &str) -> String {
    let tree = pob_data_gen::default_tree_version(game);
    let (root, class, target) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "3_0"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "0_1"),
    };
    format!(
        r#"<{root}>
  <Build targetVersion="{target}" level="85" className="{class}"/>
  <Tree activeSpec="1"><Spec treeVersion="{tree}" classId="1" nodes="1"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">{raw}</Item>
    <ItemSet id="1"><Slot name="{slot}" itemId="1"/></ItemSet>
  </Items>
</{root}>"#
    )
}

/// A base of the game data.
pub(crate) fn base(name: &str, item_type: &str, tag: &str) -> Value {
    json!({
        "name": name, "item_type": item_type, "sub_type": null,
        "tags": [tag, "default"], "implicit_mod_types": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
        "hidden": false, "granted_skills_have_no_reservation": false
    })
}

/// A modifier that rings and amulets roll.
pub(crate) fn affix(id: &str, kind: (&str, &str), line: &str, group: &str, level: u32) -> Value {
    json!({
        "id": id, "affix_type": kind.0, "source": kind.1, "affix_name": id, "lines": [line],
        "level": level, "group": group, "mod_tags": [], "stat_order": [100.0],
        "weight_keys": ["ring", "amulet", "default"], "weight_vals": [100, 100, 0]
    })
}

/// `PoE` 1 game data with ring and amulet bases, life prefixes, a strength suffix, and a bench
/// craft.
fn craft_data(fixture: &DesktopFixture) -> PathBuf {
    write_tables(
        fixture,
        Game::Poe1,
        json!({
            "bases": [base("Steel Ring", "Ring", "ring"), base("Onyx Amulet", "Amulet", "amulet")],
        "item_affixes": [
            affix("Life1", ("prefix", "explicit"), "+(70-79) to maximum Life", "Life", 1),
            affix("Life2", ("prefix", "explicit"), "+(100-109) to maximum Life", "Life", 2),
            affix("Str1", ("suffix", "explicit"), "+(13-17) to Strength", "Strength", 1),
            affix("BenchLife", ("prefix", "master"), "+(45-55) to maximum Life", "Life", 1),
        ]
        }),
    )
}

fn open<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<ItemsShell<'a>> {
    open_items_with(label, CRAFT_XML, craft_data, cx)
}

/// Opens the item of `slot` as the display item.
fn open_slot(shell: &mut ItemsShell<'_>, slot: &str) {
    shell.hover(&format!("slot-{slot}"));
    shell.keys("e");
}

/// Whether the open dialog is a `D`.
fn dialog_is<D: 'static>(shell: &mut ItemsShell<'_>) -> bool {
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned());
    dialog.is_some_and(|dialog| dialog.downcast::<D>().is_ok())
}

fn painted(shell: &mut ItemsShell<'_>, selector: &str) -> bool {
    shell.cx.run_until_parked();
    let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
    shell.cx.debug_bounds(selector).is_some()
}

/// Clicks the slider `selector` at `fraction` of its width.
fn slide(shell: &mut ItemsShell<'_>, selector: &str, fraction: f32) {
    let bounds = shell.bounds(selector);
    let at = point(
        bounds.left() + bounds.size.width * fraction,
        bounds.center().y,
    );
    shell.cx.simulate_click(at, Modifiers::default());
    shell.cx.run_until_parked();
}

fn revision(shell: &mut ItemsShell<'_>) -> u64 {
    shell
        .session
        .read_with(shell.cx, |session, _| session.build_revision())
}

#[gpui::test]
fn craft_item_creates_a_rare_with_affix_slots_and_keeps_the_choice(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_rare", cx) else {
        return;
    };
    assert!(painted(&mut shell, "display-create"));
    shell.click("display-craft");
    assert!(dialog_is::<CraftItemDialog>(&mut shell));
    assert!(painted(&mut shell, "craft-name"), "a rare item has a name");
    shell.pick("craft-type", "r");
    shell.click("craft-create");
    assert!(!dialog_is::<CraftItemDialog>(&mut shell));
    assert!(
        shell
            .display_raw()
            .starts_with("Rarity: RARE\nNew Item\nSteel Ring\nCrafted: true")
    );
    assert!(painted(&mut shell, "affix-Prefix-1"));
    assert!(painted(&mut shell, "affix-Suffix-3"));
    assert!(!painted(&mut shell, "affix-Prefix-1-roll"));

    shell.pick("affix-Prefix-1", "+");
    assert!(shell.display_raw().contains("to maximum Life"));
    let before = shell.display_raw();
    slide(&mut shell, "affix-Prefix-1-roll", 0.98);
    assert_ne!(
        shell.display_raw(),
        before,
        "the Roll: slider edits the item"
    );
    let prefix = shell
        .build()
        .and_then(|build| build.display_item)
        .and_then(|item| item.craft_state.affix_slots.into_iter().next());
    assert!(prefix.is_some_and(|slot| {
        slot.affix_id.as_deref() == Some("Life2")
            && slot
                .ranges
                .first()
                .is_some_and(|range| (range - 0.96).abs() < 0.001)
    }));

    shell.click("display-cancel");
    shell.click("display-craft");
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned());
    let kept = dialog
        .and_then(|dialog| dialog.downcast::<CraftItemDialog>().ok())
        .map(|dialog| dialog.read_with(shell.cx, |dialog, _| dialog.choice().clone()));
    assert!(kept.is_some_and(|kept| kept.item_type == "Ring" && kept.name.is_empty()));
}

/// The highlighted option of an affix drop-down shows the lines of its modifier
/// (`ItemsTabClass:AddModComparisonTooltip`).
#[gpui::test]
fn an_affix_option_shows_the_lines_of_its_modifier(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_affix_option_tooltip", cx) else {
        return;
    };
    shell.click("display-craft");
    shell.pick("craft-type", "r");
    shell.click("craft-create");
    assert!(!painted(&mut shell, "option-modifier-tooltip"));
    shell.click("affix-Prefix-1");
    shell.keys("+");
    assert!(painted(&mut shell, "option-modifier-tooltip"));
}

#[gpui::test]
fn a_new_unique_opens_its_text_for_an_edit(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_unique", cx) else {
        return;
    };
    shell.click("display-craft");
    shell.pick("craft-rarity", "u");
    shell.click("craft-create");
    assert!(
        shell
            .display_raw()
            .starts_with("Rarity: UNIQUE\nNew Item\nOnyx Amulet")
    );
    assert!(dialog_is::<ItemTextDialog>(&mut shell));
}

#[gpui::test]
fn the_quality_and_influence_controls_edit_the_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_properties", cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 1");
    shell.click("item-quality");
    shell.keys("secondary-a");
    shell.cx.simulate_input("12.8");
    shell.keys("enter");
    let raw = shell.display_raw();
    assert!(raw.contains("Quality: +12%"), "{raw}");

    shell.pick("item-catalyst", "fertile");
    shell.click("catalyst-quality");
    shell.keys("secondary-a");
    shell.cx.simulate_input("12.8");
    shell.keys("enter");
    let craft = shell.build().and_then(|build| build.display_item);
    assert!(craft.is_some_and(|item| item.craft_state.catalyst_quality == Some(12)));

    shell.pick("item-influence-0", "s");
    assert!(shell.display_raw().contains("Shaper Item"));
    shell.click("item-influence-1");
    shell.keys("down down enter");
    let raw = shell.display_raw();
    assert!(
        raw.contains("Shaper Item") && raw.contains("Elder Item"),
        "{raw}"
    );
}

#[gpui::test]
fn the_custom_modifiers_remove_and_add_modifier_adds(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_custom", cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 1");
    assert!(painted(&mut shell, "remove-modifier-1"));
    shell.click("remove-modifier-1");
    assert!(!shell.display_raw().contains("+20 to Dexterity"));

    shell.click("add-modifier");
    assert!(dialog_is::<AddModifierDialog>(&mut shell));
    shell.click("modifier-add");
    assert!(!dialog_is::<AddModifierDialog>(&mut shell));
    assert!(
        shell
            .display_raw()
            .contains("{crafted}+(45-55) to maximum Life")
    );

    shell.click("add-modifier");
    shell.pick("modifier-source", "cus");
    shell.click("modifier-custom");
    shell.cx.simulate_input("+5 to Dexterity");
    shell.click("modifier-add");
    assert!(shell.display_raw().contains("{custom}+5 to Dexterity"));
}

#[gpui::test]
fn the_roll_slider_applies_once_when_let_go(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_roll", cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 2");
    assert!(painted(&mut shell, "modifier-roll"));
    let before = revision(&mut shell);
    slide(&mut shell, "modifier-roll", 0.9);
    assert_eq!(
        revision(&mut shell),
        before + 1,
        "the release applies the roll"
    );
    shell.keys("tab");
    assert_eq!(
        revision(&mut shell),
        before + 1,
        "the blur sends no second edit"
    );
    assert_ne!(shell.display_raw(), "");
}

#[gpui::test]
fn the_variant_drop_down_switches_the_variant(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_variant", cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 2");
    shell.pick("item-variant-0", "n");
    assert!(shell.display_raw().contains("Selected Variant: 2"));
}

#[gpui::test]
fn add_modifier_compares_only_the_edited_ring_slot(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_preview_slot", cx) else {
        return;
    };
    open_slot(&mut shell, "Ring 1");
    shell.click("add-modifier");
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(200));
    assert!(painted(
        &mut shell,
        "item-dialog-card: Equip in Ring 1 (replacing Doom Bite)"
    ));
    assert!(!painted(
        &mut shell,
        "item-dialog-card: Equip in Ring 2 (replacing Ring of Tests)"
    ));
}
