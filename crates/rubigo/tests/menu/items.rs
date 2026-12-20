//! The read access to the entries of a menu, and running an entry outside an open menu.

use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;
use rubigo::{IconName, MenuItem};

#[gpui::test]
fn reads_the_entries_and_runs_only_enabled_actions(cx: &mut TestAppContext) {
    let runs = Rc::new(Cell::new(0));
    let (enabled_runs, disabled_runs) = (Rc::clone(&runs), Rc::clone(&runs));
    let items = [
        MenuItem::action("Copy", move |_, _| enabled_runs.set(enabled_runs.get() + 1))
            .icon(IconName::Copy)
            .shortcut("Ctrl+C")
            .checked(true),
        MenuItem::separator(),
        MenuItem::action("Delete", move |_, _| {
            disabled_runs.set(disabled_runs.get() + 10);
        })
        .danger()
        .disabled(true),
    ];
    assert_eq!(items[0].label(), Some("Copy"));
    assert_eq!(items[0].icon_name(), Some(IconName::Copy));
    assert_eq!(items[0].shortcut_label(), Some("Ctrl+C"));
    assert_eq!(items[0].check_state(), Some(true));
    assert!(!items[0].is_danger() && !items[0].is_disabled());
    assert_eq!(items[1].label(), None);
    assert!(items[1].is_disabled(), "a separator cannot be activated");
    assert_eq!(items[2].check_state(), None);
    assert!(items[2].is_danger() && items[2].is_disabled());

    let window = cx.add_empty_window();
    for item in &items {
        window.update(|window, cx| item.run(window, cx));
    }
    assert_eq!(runs.get(), 1, "only the enabled action runs");
}
