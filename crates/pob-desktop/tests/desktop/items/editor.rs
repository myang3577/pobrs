//! The editor: an item written by hand, Edit text, Add to build or Save, and Cancel.

use gpui::{Entity, TestAppContext, px, size};
use pob_desktop::tabs::items::dialogs::ItemTextDialog;
use rubigo::TextArea;

use super::{ITEMS_XML, ItemsShell, open_items};

/// The text area of the open item text dialog.
fn text_area(shell: &mut ItemsShell<'_>) -> Option<Entity<TextArea>> {
    let tab = shell.tab();
    let dialog = tab.read_with(shell.cx, |tab, _| tab.dialog().cloned())?;
    let dialog = dialog.downcast::<ItemTextDialog>().ok()?;
    Some(dialog.read_with(shell.cx, |dialog, _| dialog.text().clone()))
}

/// Replaces the text of the open item text dialog.
fn set_text(shell: &mut ItemsShell<'_>, text: &str) {
    let area = text_area(shell);
    assert!(area.is_some(), "the item text dialog is open");
    if let Some(area) = area {
        area.update(shell.cx, |area, cx| area.set_text(text.to_owned(), cx));
    }
    shell.cx.run_until_parked();
}

fn display_raw(shell: &mut ItemsShell<'_>) -> Option<String> {
    shell
        .build()
        .and_then(|build| build.display_item)
        .map(|item| item.raw)
}

fn item_raw(shell: &mut ItemsShell<'_>, id: u32) -> Option<String> {
    shell.build().and_then(|build| {
        build
            .all_items
            .into_iter()
            .find(|item| item.id == id)
            .map(|item| item.raw)
    })
}

fn painted(shell: &mut ItemsShell<'_>, selector: &'static str) -> bool {
    shell.cx.run_until_parked();
    shell.cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn the_page_of_a_slot_offers_a_new_item_and_the_upgrades(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_empty", ITEMS_XML, cx) else {
        return;
    };
    assert!(painted(&mut shell, "add-item"));
    assert!(painted(&mut shell, "upgrade-search"));
    assert!(!painted(&mut shell, "display-save"));
}

#[gpui::test]
fn a_created_item_joins_the_build_only_with_add_to_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_create", ITEMS_XML, cx) else {
        return;
    };
    shell.add_item("Write one by hand");
    set_text(&mut shell, "Storm Loop\nCoral Ring\n+30 to maximum Life");
    shell.click("item-text-submit");
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.as_ref().is_some_and(|item| item.saved_id.is_none()));
    assert!(
        display_raw(&mut shell).is_some_and(|raw| raw.starts_with("Rarity: RARE\nStorm Loop")),
        "the dialog adds the chosen rarity"
    );
    assert!(painted(&mut shell, "display-edit"));
    assert!(!painted(&mut shell, "upgrade-search"));
    let in_build = |shell: &mut ItemsShell<'_>| {
        shell.build().is_some_and(|build| {
            build
                .all_items
                .iter()
                .any(|item| item.raw.contains("Storm Loop"))
        })
    };
    assert!(!in_build(&mut shell));

    shell.click("display-save");
    assert!(display_raw(&mut shell).is_none());
    assert!(in_build(&mut shell));
}

#[gpui::test]
fn edit_changes_the_open_copy_and_save_writes_it_to_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_edit", ITEMS_XML, cx) else {
        return;
    };
    let original = item_raw(&mut shell, 1);
    shell.hover("slot-Ring 1");
    shell.keys("e");
    shell.click("display-edit");
    let area = text_area(&mut shell);
    let shown = area.map(|area| area.read_with(shell.cx, |area, _| area.text().to_string()));
    assert_eq!(
        shown.as_deref(),
        Some("Doom Bite\nSteel Ring\n+10 to Strength"),
        "the dialog shows the text without its rarity line"
    );
    set_text(&mut shell, "Doom Grip\nSteel Ring\n+20 to Strength");
    shell.click("item-text-submit");
    assert!(display_raw(&mut shell).is_some_and(|raw| raw.contains("Doom Grip")));
    assert_eq!(
        item_raw(&mut shell, 1),
        original,
        "the build keeps its item"
    );

    shell.click("display-cancel");
    assert!(display_raw(&mut shell).is_none());
    assert_eq!(item_raw(&mut shell, 1), original);

    shell.hover("slot-Ring 1");
    shell.keys("e");
    shell.click("display-edit");
    set_text(&mut shell, "Doom Grip\nSteel Ring\n+20 to Strength");
    shell.click("item-text-submit");
    shell.click("display-save");
    assert!(display_raw(&mut shell).is_none());
    assert_eq!(
        item_raw(&mut shell, 1).as_deref(),
        Some("Rarity: RARE\nDoom Grip\nSteel Ring\n+20 to Strength")
    );
}

#[gpui::test]
fn cancel_and_escape_close_the_item_text_dialog_without_a_change(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_cancel", ITEMS_XML, cx) else {
        return;
    };
    shell.add_item("Write one by hand");
    assert!(text_area(&mut shell).is_some());
    set_text(&mut shell, "  ");
    shell.click("item-text-submit");
    assert!(text_area(&mut shell).is_some(), "Create needs item text");
    shell.click("item-text-cancel");
    assert!(text_area(&mut shell).is_none());

    shell.add_item("Write one by hand");
    shell.keys("escape");
    assert!(text_area(&mut shell).is_none());
    assert!(display_raw(&mut shell).is_none());
}

/// The buttons of the editor stay in the window at each width of the page, also with content that
/// is higher than the page.
#[gpui::test]
fn the_editor_keeps_its_buttons_in_reach(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_editor_buttons", ITEMS_XML, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.double_click("upgrade-row-Gale Coil, Iron Ring");
    for (width, height) in [(1920., 700.), (1280., 600.), (900., 500.)] {
        shell.cx.simulate_resize(size(px(width), px(height)));
        shell.cx.run_until_parked();
        let page = shell.bounds("items-tab");
        for button in ["display-save", "display-cancel"] {
            let bounds = shell.bounds(button);
            assert!(
                page.contains(&bounds.origin) && page.contains(&bounds.bottom_right()),
                "{button} {bounds:?} is in the page {page:?} at {width}"
            );
        }
    }
    shell.click("display-cancel");
    assert_eq!(display_raw(&mut shell), None);
    assert!(painted(&mut shell, "add-item"));
}
