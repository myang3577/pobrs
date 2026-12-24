//! The Enchant Item, Corrupt Item, and Add Implicit dialogs of the display item.

use std::path::PathBuf;

use gpui::TestAppContext;

use pob_core::Game;
use pob_desktop::tabs::items::dialogs::{CorruptDialog, EnchantDialog, ImplicitDialog};
use pob_fixtures::DesktopFixture;
use serde_json::{Value, json};

use super::{ItemsShell, open_items_with, write_tables};

/// A rare Searing Exarch helmet in the Helmet slot.
const HELMET_XML: &str = r#"<PathOfBuilding>
  <Build targetVersion="3_0" level="90" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Mind Crown
Hubris Circlet
Searing Exarch Item
Implicits: 1
+5 to Intelligence</Item>
    <ItemSet id="1">
      <Slot name="Helmet" itemId="1"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

fn affix(id: &str, kind: (&str, &str), line: &str, group: (&str, &str)) -> Value {
    json!({
        "id": id, "affix_type": kind.0, "source": kind.1, "affix_name": "", "lines": [line],
        "level": 1, "group": group.0, "mod_tags": [group.1], "stat_order": [100.0],
        "weight_keys": ["helmet", "default"], "weight_vals": [100, 0]
    })
}

/// `PoE` 1 game data with a helmet base, helmet enchantments, and corrupted and Searing Exarch
/// modifiers.
fn helmet_data(fixture: &DesktopFixture) -> PathBuf {
    write_tables(
        fixture,
        Game::Poe1,
        json!({
            "bases": [{
            "name": "Hubris Circlet", "item_type": "Helmet", "sub_type": null,
            "tags": ["helmet", "armour", "default"], "implicit_mod_types": [],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false
        }],
        "enchantments": {
            "sources": [
                {"id": "MERCILESS", "label": "Merciless Labyrinth"},
                {"id": "ENDGAME", "label": "Eternal Labyrinth"}
            ],
            "helmet": {
                "Fireball": {
                    "ENDGAME": ["40% increased Fireball Damage"],
                    "MERCILESS": ["25% increased Fireball Damage"]
                },
                "Spark": {"MERCILESS": ["Spark fires 1 additional Projectile"]}
            },
            "by_type": {}
        },
        "item_affixes": [
            affix("CorruptLife", ("corrupted", "corrupted"), "+(20-30) to maximum Life",
                ("IncreasedLife", "life")),
            affix("CorruptRes", ("corrupted", "corrupted"), "+10% to all Elemental Resistances",
                ("AllResistances", "resistance")),
            affix("ExarchFire1", ("exarch", "eldritch"), "+(10-12)% to Fire Resistance",
                ("FireRes", "fire")),
        ]
        }),
    )
}

/// Opens the helmet as the display item and clicks its dialog button `label`.
fn open_dialog(shell: &mut ItemsShell<'_>, label: &str) {
    shell.hover("slot-Helmet");
    shell.keys("e");
    shell.click(&format!("display-dialog-{label}"));
}

fn has_dialog(shell: &mut ItemsShell<'_>) -> bool {
    let tab = shell.tab();
    tab.read_with(shell.cx, |tab, _| tab.dialog().is_some())
}

#[gpui::test]
fn the_enchant_dialog_applies_and_removes_a_helmet_enchantment(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_enchant", HELMET_XML, helmet_data, cx) else {
        return;
    };
    open_dialog(&mut shell, "Change enchantment...");
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned());
    assert!(dialog.is_some_and(|dialog| dialog.downcast::<EnchantDialog>().is_ok()));

    shell.pick("enchant-skill", "fire");
    shell.pick("enchant-source", "merc");
    shell.click("enchant-apply");
    assert!(!has_dialog(&mut shell), "Enchant closes the dialog");
    assert!(
        shell
            .display_raw()
            .contains("25% increased Fireball Damage")
    );

    shell.click("display-dialog-Change enchantment...");
    shell.click("enchant-remove");
    assert!(!has_dialog(&mut shell));
    assert!(!shell.display_raw().contains("Fireball Damage"));
}

#[gpui::test]
fn the_corrupt_dialog_replaces_the_implicits(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_corrupt", HELMET_XML, helmet_data, cx) else {
        return;
    };
    open_dialog(&mut shell, "Corrupt...");
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned());
    assert!(dialog.is_some_and(|dialog| dialog.downcast::<CorruptDialog>().is_ok()));

    shell.pick("corrupt-slot-0", "+(");
    shell.click("corrupt-apply");
    assert!(!has_dialog(&mut shell));
    let raw = shell.display_raw();
    assert!(raw.contains("Corrupted"));
    assert!(raw.contains("+(20-30) to maximum Life"));
    assert!(!raw.contains("+5 to Intelligence"));
}

#[gpui::test]
fn the_add_implicit_dialog_adds_an_eldritch_and_a_custom_implicit(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_implicit", HELMET_XML, helmet_data, cx) else {
        return;
    };
    open_dialog(&mut shell, "Add implicit...");
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned());
    assert!(dialog.is_some_and(|dialog| dialog.downcast::<ImplicitDialog>().is_ok()));

    shell.click("implicit-add");
    assert!(!has_dialog(&mut shell));
    assert!(shell.display_raw().contains("+(10-12)% to Fire Resistance"));

    shell.click("display-dialog-Add implicit...");
    shell.pick("implicit-source", "cus");
    shell.click("implicit-custom");
    shell.cx.simulate_input("+10 to all Attributes");
    shell.click("implicit-add");
    assert!(!has_dialog(&mut shell));
    assert!(
        shell
            .display_raw()
            .contains("{custom}+10 to all Attributes")
    );
}

#[gpui::test]
fn escape_closes_a_modifier_dialog_without_a_change(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_dialog_escape", HELMET_XML, helmet_data, cx)
    else {
        return;
    };
    open_dialog(&mut shell, "Corrupt...");
    let before = shell.display_raw();
    assert!(has_dialog(&mut shell));
    shell.keys("escape");
    assert!(!has_dialog(&mut shell));
    assert_eq!(shell.display_raw(), before);
}

/// A drop-down is as wide as its widest option whatever it shows, so Sort by moves below Source,
/// and the custom implicit field is 20 characters wide.
#[gpui::test]
fn the_modifier_dialogs_size_their_controls_as_native_controls(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_dialog_widths", HELMET_XML, helmet_data, cx)
    else {
        return;
    };
    open_dialog(&mut shell, "Corrupt...");
    let source = shell.bounds("corrupt-source");
    let sort = shell.bounds("corrupt-sort");
    assert!(sort.top() >= source.bottom(), "Sort by wraps below Source");
    let default_width = f32::from(sort.size.width);
    assert!(
        default_width > 150.,
        "Sort by fits its widest stat: {default_width}"
    );
    shell.pick("corrupt-sort", "l");
    let width = f32::from(shell.bounds("corrupt-sort").size.width);
    assert!(
        (width - default_width).abs() < 1.,
        "{width} != {default_width}"
    );
    shell.keys("escape");

    shell.click("display-dialog-Add implicit...");
    shell.pick("implicit-source", "cus");
    let field = f32::from(shell.bounds("implicit-custom").size.width);
    assert!(
        (field - 180.).abs() < 1.,
        "custom implicit field width {field}"
    );
}
