//! The shared items: queued changes keep each other on disk.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, TestAppContext};
use pob_desktop::WorkbenchStore;
use pob_desktop::workbench::SharedItemList;

use crate::{ITEMS_XML, ItemsShell, open_items};

type Results = Rc<RefCell<Vec<Result<SharedItemList, String>>>>;
type Change = Box<dyn FnOnce(&mut WorkbenchStore, Results, &mut Context<WorkbenchStore>)>;

/// Queues `changes` in one update of the store, lets them run, and returns the item names that
/// each change returns.
fn run_back_to_back(shell: &mut ItemsShell<'_>, changes: Vec<Change>) -> Vec<Vec<String>> {
    let results: Results = Rc::default();
    let queued = Rc::clone(&results);
    shell.store.update(shell.cx, move |store, cx| {
        for change in changes {
            change(store, Rc::clone(&queued), cx);
        }
    });
    shell.cx.run_until_parked();
    results
        .take()
        .into_iter()
        .map(|result| {
            assert!(result.is_ok(), "{result:?}");
            result.map_or_default(|list| list.into_iter().map(|(item, _)| item.name).collect())
        })
        .collect()
}

fn push(results: Results) -> impl FnOnce(Result<SharedItemList, String>, &mut gpui::App) {
    move |result, _| results.borrow_mut().push(result)
}

fn share_text(raw: &'static str) -> Change {
    Box::new(move |store, results, cx| {
        store.share_item_text(raw.to_owned(), Vec::new(), push(results), cx);
    })
}

#[gpui::test]
fn queued_shared_item_changes_keep_each_other(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_shared_queue", ITEMS_XML, cx) else {
        return;
    };
    let lists = run_back_to_back(
        &mut shell,
        vec![
            share_text("Rarity: RARE\nStorm Loop\nCoral Ring"),
            Box::new(|store, results, cx| store.share_item(3, Vec::new(), push(results), cx)),
        ],
    );
    assert_eq!(
        lists,
        [
            vec!["Storm Loop, Coral Ring"],
            vec!["Storm Loop, Coral Ring", "Gale Coil, Iron Ring"],
        ]
    );

    // The shared items file numbers its items from 1.
    let lists = run_back_to_back(
        &mut shell,
        vec![
            Box::new(|store, results, cx| {
                store.delete_shared_item(1, Vec::new(), push(results), cx);
            }),
            share_text("Rarity: RARE\nDoom Bite\nSteel Ring"),
            Box::new(|store, results, cx| store.list_shared_items(Vec::new(), push(results), cx)),
        ],
    );
    assert_eq!(
        lists.last().cloned().unwrap_or_default(),
        ["Gale Coil, Iron Ring", "Doom Bite, Steel Ring"]
    );
}
