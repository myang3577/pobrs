//! The shortcuts of the Items tab: copy and paste of item text, `E` over a slot, and `Ctrl+D`.

use gpui::{ClipboardItem, TestAppContext};

use gpui::{Entity, VisualTestContext};
use pob_desktop::tabs::items::ItemsTab;

use super::{ITEMS_XML, open_items};

fn clipboard_status(tab: &Entity<ItemsTab>, cx: &mut VisualTestContext) -> Option<String> {
    tab.read_with(cx, |tab, _| tab.clipboard_status().map(str::to_owned))
}

#[gpui::test]
fn ctrl_c_copies_the_hovered_pool_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_copy", ITEMS_XML, cx) else {
        return;
    };
    shell.hover("pool-row-3");
    shell.keys("ctrl-c");
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert!(copied.is_some_and(|text| text.contains("Gale Coil")));
    let tab = shell.tab();
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(status.as_deref(), Some("Copied item: Gale Coil"));
}

#[gpui::test]
fn ctrl_v_opens_pasted_item_text_and_rejects_other_text(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_paste", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    shell
        .cx
        .write_to_clipboard(ClipboardItem::new_string("just some words".to_owned()));
    shell.keys("ctrl-v");
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(
        status.as_deref(),
        Some("Pasted text is not a Path of Exile item.")
    );
    assert!(shell.build().and_then(|build| build.display_item).is_none());

    shell.cx.write_to_clipboard(ClipboardItem::new_string(
        "Rarity: RARE\r\nStorm Loop\r\nCoral Ring\r\n--------\r\n+30 to maximum Life".to_owned(),
    ));
    shell.keys("ctrl-v");
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(status.as_deref(), Some("Pasted item: Storm Loop"));
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.is_some_and(|item| !item.raw.contains('\r')));
}

#[gpui::test]
fn e_opens_the_item_of_the_slot_under_the_pointer(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_open_key", ITEMS_XML, cx) else {
        return;
    };
    shell.hover("slot-select-Ring 2");
    shell.keys("e");
    assert!(
        shell.build().and_then(|build| build.display_item).is_none(),
        "an empty slot opens nothing"
    );

    shell.hover("slot-select-Ring 1");
    shell.keys("e");
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.is_some_and(|item| item.saved_id == Some(1)));
}

#[gpui::test]
fn ctrl_d_hides_and_shows_the_item_stat_changes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_diffs", ITEMS_XML, cx) else {
        return;
    };
    let shown = |shell: &mut super::ItemsShell<'_>| {
        shell
            .build()
            .is_some_and(|build| build.view_state.show_item_stat_differences)
    };
    assert!(shown(&mut shell));
    shell.press("ctrl-d");
    assert!(!shown(&mut shell));
    shell.press("ctrl-d");
    assert!(shown(&mut shell));
}
