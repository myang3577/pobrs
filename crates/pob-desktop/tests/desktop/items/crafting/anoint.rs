//! Keyboard selection of manual and ranked anoints, and the pointed anoint.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{ClipboardItem, KeyUpEvent, Keystroke, TestAppContext};
use pob_core::Game;
use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use pob_desktop::tabs::items::dialogs::AnointDialog;
use pob_fixtures::{DesktopFixture, desktop_tree};

use super::{CRAFT_XML, craft_data, dialog_is, open, open_slot, painted};
use crate::items::{ItemsShell, open_items_with};

/// Platform Mod+C keystroke for clipboard copy.
const COPY_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};

fn select_first_result(shell: &mut ItemsShell<'_>) {
    shell.click("anoint-search");
    let search = shell.cx.update(|window, cx| window.focused(cx));
    shell.keys("tab");
    let tabbed = shell.cx.update(|window, cx| window.focused(cx));
    assert_ne!(search, tabbed, "Tab moves focus from the anoint search");
    shell.keys("enter");
    let keystroke = Keystroke::parse("enter");
    assert!(keystroke.is_ok(), "parse enter");
    if let Ok(keystroke) = keystroke {
        shell.cx.simulate_event(KeyUpEvent { keystroke });
    }
}

#[gpui::test]
fn anoint_anoints_the_amulet_and_removes_the_anoint(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_craft_anoint", cx) else {
        return;
    };
    open_slot(&mut shell, "Amulet");
    shell.click("display-dialog-Anoint...");
    assert!(dialog_is::<AnointDialog>(&mut shell));
    assert!(
        painted(&mut shell, "anoint-rank"),
        "the equipped amulet ranks anoints"
    );
    select_first_result(&mut shell);
    shell.click("anoint-apply");
    assert!(!dialog_is::<AnointDialog>(&mut shell));
    assert!(shell.display_raw().contains("Allocates Brute"));

    shell.click("display-dialog-Anoint...");
    shell.click("anoint-apply");
    assert!(!shell.display_raw().contains("Allocates Brute"));
}

#[gpui::test]
fn a_ranked_anoint_accepts_keyboard_selection_after_a_stat_change(cx: &mut TestAppContext) {
    let xml = CRAFT_XML.replace("nodes=\"1,2\"", "nodes=\"1\"");
    let Some(mut shell) = open_items_with("items_ranked_anoint", &xml, craft_data, cx) else {
        return;
    };
    open_slot(&mut shell, "Amulet");
    shell.click("display-dialog-Anoint...");
    shell.click("anoint-rank");
    shell.click("anoint-search");
    shell.cx.simulate_input("bru");
    shell.pick("anoint-stat", "life");
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(250));
    assert!(painted(&mut shell, "anoint-ranked-options"));
    assert!(painted(&mut shell, "anoint-option-Brute"));
    select_first_result(&mut shell);
    shell.click("anoint-apply");
    assert!(shell.display_raw().contains("Allocates Brute"));
}

/// The craft data with the test passive tree changed by `edit`.
fn edited_tree(fixture: &DesktopFixture, edit: impl FnOnce(&mut PassiveTreeData)) -> PathBuf {
    let data = craft_data(fixture);
    let tree = desktop_tree(Game::Poe1);
    assert!(tree.is_ok(), "the test tree loads");
    let Ok(mut tree) = tree else {
        return data;
    };
    edit(&mut tree);
    let path = data.join(format!("tree-poe1-{}.json", tree.tree_version));
    assert!(std::fs::write(path, serde_json::to_vec(&tree).unwrap_or_default()).is_ok());
    data
}

/// The craft data with the Brute notable changed by `edit`.
fn edited_brute(fixture: &DesktopFixture, edit: impl FnOnce(&mut TreeNode)) -> PathBuf {
    edited_tree(fixture, |tree| {
        let notable = tree.nodes.iter_mut().find(|node| node.name == "Brute");
        assert!(notable.is_some(), "the test tree has the Brute notable");
        if let Some(notable) = notable {
            edit(notable);
        }
    })
}

fn two_notables(fixture: &DesktopFixture) -> PathBuf {
    edited_tree(fixture, |tree| {
        let next_id = tree.nodes.iter().map(|node| node.id).max().unwrap_or(0) + 1;
        let brute = tree.nodes.iter().find(|node| node.name == "Brute").cloned();
        assert!(brute.is_some(), "the test tree has the Brute notable");
        if let Some(mut alpha) = brute {
            alpha.id = next_id;
            "Alpha".clone_into(&mut alpha.name);
            tree.nodes.push(alpha);
        }
    })
}

fn wrapping_notable(fixture: &DesktopFixture) -> PathBuf {
    edited_brute(fixture, |notable| {
        notable.recipe = ["Clear Oil", "Golden Oil", "Silver Oil"]
            .map(str::to_owned)
            .to_vec();
        notable.stats = vec!["10% increased Damage".to_owned(); 7];
    })
}

#[gpui::test]
fn anoint_stats_wrap_back_to_the_start_of_the_result(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_anoint_wrap", CRAFT_XML, wrapping_notable, cx)
    else {
        return;
    };
    open_slot(&mut shell, "Amulet");
    shell.click("display-dialog-Anoint...");
    let row = shell.bounds("anoint-option-Brute");
    let stats_start = shell.bounds("anoint-stat-Brute-0");
    let wrapped = (1..29)
        .map(|index| shell.bounds(&format!("anoint-stat-Brute-{index}")))
        .find(|word| word.center().y > stats_start.center().y + gpui::px(4.));
    assert!(wrapped.is_some_and(
        |word| word.left() < stats_start.left() && word.left() - row.left() < gpui::px(16.)
    ));
}

#[gpui::test]
fn a_pointed_anoint_shows_the_anointed_item_and_ctrl_c_copies_its_name(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_anoint_hover", cx) else {
        return;
    };
    open_slot(&mut shell, "Amulet");
    shell.click("display-dialog-Anoint...");
    shell.click("anoint-search");
    shell.cx.simulate_input("(bru|xyz) -name:zzz");
    assert!(painted(&mut shell, "anoint-option-Brute"));
    let card = "anoint-preview-card";
    assert!(!painted(&mut shell, card));
    shell.hover("anoint-option-Brute");
    // The preview asks for the item, then waits a moment before it compares the stats.
    shell.cx.run_until_parked();
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(200));
    assert!(
        painted(&mut shell, card),
        "the pointed notable shows the item with its anoint"
    );
    // The card makes the list narrower, so the row moves.
    shell.hover("anoint-option-Brute");
    assert!(
        painted(&mut shell, card),
        "the card stays while the list moves"
    );
    shell.keys(COPY_KEY);
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Brute"));

    // Selecting text in the focused search field copies that text instead of the pointed notable.
    shell.keys("secondary-a");
    shell.keys(COPY_KEY);
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("(bru|xyz) -name:zzz"));

    // Outside the search field, Mod+C copies the selected notable even when no row is pointed.
    shell
        .cx
        .write_to_clipboard(ClipboardItem::new_string(String::new()));
    shell.hover("anoint-apply");
    select_first_result(&mut shell);
    shell.keys(COPY_KEY);
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Brute"));
}

#[gpui::test]
fn moving_pointer_down_between_rows_and_filtering_updates_hovered_anoint(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_anoint_hover_move", CRAFT_XML, two_notables, cx)
    else {
        return;
    };
    open_slot(&mut shell, "Amulet");
    shell.click("display-dialog-Anoint...");
    shell.click("anoint-search");

    // Verify Alpha is painted above Brute, then move pointer directly down from Alpha onto Brute.
    let alpha = shell.bounds("anoint-option-Alpha");
    let brute = shell.bounds("anoint-option-Brute");
    assert!(
        alpha.center().y < brute.center().y,
        "Alpha is above Brute in the list"
    );
    shell.hover("anoint-option-Alpha");
    shell.hover("anoint-option-Brute");
    shell
        .cx
        .write_to_clipboard(ClipboardItem::new_string(String::new()));
    shell.keys(COPY_KEY);
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Brute"));

    // Editing the search text so the pointed row disappears clears the hovered state.
    shell
        .cx
        .write_to_clipboard(ClipboardItem::new_string("unchanged".to_owned()));
    shell.cx.simulate_input("zzzzzz");
    shell.cx.run_until_parked();
    assert!(!painted(&mut shell, "anoint-option-Brute"));
    shell.keys(COPY_KEY);
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("unchanged"));
}
