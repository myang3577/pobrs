//! The display item: Create custom..., Edit..., Add to build or Save, and Cancel.

use gpui::{Entity, TestAppContext, Window, px, size};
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
fn no_open_item_offers_create_custom_the_tip_and_the_shared_items(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_empty", ITEMS_XML, cx) else {
        return;
    };
    assert!(painted(&mut shell, "display-create"));
    assert!(painted(&mut shell, "shared-items"));
    assert!(!painted(&mut shell, "display-save"));
}

#[gpui::test]
fn a_created_item_joins_the_build_only_with_add_to_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_create", ITEMS_XML, cx) else {
        return;
    };
    shell.click("display-create");
    set_text(&mut shell, "Storm Loop\nCoral Ring\n+30 to maximum Life");
    shell.click("item-text-submit");
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.as_ref().is_some_and(|item| item.saved_id.is_none()));
    assert!(
        display_raw(&mut shell).is_some_and(|raw| raw.starts_with("Rarity: RARE\nStorm Loop")),
        "the dialog adds the chosen rarity"
    );
    assert!(painted(&mut shell, "display-edit"));
    assert!(!painted(&mut shell, "shared-items"));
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
    shell.hover("slot-select-Ring 1");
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

    shell.hover("slot-select-Ring 1");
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
    shell.click("display-create");
    assert!(text_area(&mut shell).is_some());
    set_text(&mut shell, "  ");
    shell.click("item-text-submit");
    assert!(text_area(&mut shell).is_some(), "Create needs item text");
    shell.click("item-text-cancel");
    assert!(text_area(&mut shell).is_none());

    shell.click("display-create");
    shell.keys("escape");
    assert!(text_area(&mut shell).is_none());
    assert!(display_raw(&mut shell).is_none());
}

#[gpui::test]
fn opening_and_closing_the_display_item_snaps_the_visible_columns(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_snap", ITEMS_XML, cx) else {
        return;
    };
    shell.cx.simulate_resize(size(px(1150.), px(827.)));
    let initial_left = shell.bounds("slot-select-Ring 1").left();
    shell.hover("slot-select-Ring 1");
    shell.keys("e");
    assert!(shell.cx.update(Window::simulate_next_frame) > 0);
    let viewport = shell.bounds("items-scroll");
    let controls = shell.bounds("item-controls");
    assert!(
        shell.bounds("slot-select-Ring 1").left() < initial_left,
        "viewport {viewport:?}, controls {controls:?}, initial slot left {initial_left:?}"
    );
    assert!(controls.right() <= viewport.right());
    shell.click("display-cancel");
    assert!(shell.cx.update(Window::simulate_next_frame) > 0);
    assert_eq!(shell.bounds("slot-select-Ring 1").left(), initial_left);
    assert!(painted(&mut shell, "display-craft"));
}
