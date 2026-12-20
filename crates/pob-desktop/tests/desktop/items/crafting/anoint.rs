//! Keyboard selection of manual and ranked anoints.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{KeyUpEvent, Keystroke, TestAppContext};
use pob_core::Game;
use pob_desktop::tabs::items::dialogs::AnointDialog;
use pob_fixtures::{DesktopFixture, desktop_tree};

use super::{CRAFT_XML, craft_data, dialog_is, open, open_slot, painted};
use crate::items::{ItemsShell, open_items_with};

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

fn wrapping_notable(fixture: &DesktopFixture) -> PathBuf {
    let data = craft_data(fixture);
    let tree = desktop_tree(Game::Poe1);
    assert!(tree.is_ok(), "the test tree loads");
    let Ok(mut tree) = tree else {
        return data;
    };
    let notable = tree.nodes.iter_mut().find(|node| node.name == "Brute");
    assert!(notable.is_some(), "the test tree has the Brute notable");
    if let Some(notable) = notable {
        notable.recipe = ["Clear Oil", "Golden Oil", "Silver Oil"]
            .map(str::to_owned)
            .to_vec();
        notable.stats = vec!["10% increased Damage".to_owned(); 7];
    }
    let path = data.join(format!("tree-poe1-{}.json", tree.tree_version));
    assert!(std::fs::write(path, serde_json::to_vec(&tree).unwrap_or_default()).is_ok());
    data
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
