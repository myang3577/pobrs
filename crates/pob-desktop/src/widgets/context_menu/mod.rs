//! The right-click menus of the objects of a build, and the entries that many menus share.
//!
//! Each entry shows the key of its shortcut, so the menus teach the keys. Destructive entries come
//! last, in the danger style.

#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod wiki;

use gpui::{App, ClipboardItem, Context, ElementId, IntoElement, SharedString, WeakEntity, Window};
use pob_core::Game;
use pob_session::database::wiki::wiki_url;
use pob_session::views::items::BuildItemView;
use rubigo::{ContextMenu, IconName, MenuItem};

use crate::widgets::input::pointer;

/// Wraps `child` so a right click (or Shift+F10) opens the menu that `build_items` makes.
///
/// A macOS Ctrl+click arrives as a right click, but pobrs gives Ctrl+click its own actions, so no
/// menu opens while Ctrl is down.
pub(crate) fn object_menu(
    id: impl Into<ElementId>,
    child: impl IntoElement,
    build_items: impl Fn(&mut Window, &mut App) -> Vec<MenuItem> + 'static,
) -> ContextMenu {
    ContextMenu::new(id, child, move |window, cx| {
        if pointer::control_held(cx) {
            Vec::new()
        } else {
            build_items(window, cx)
        }
    })
}

/// An entry that runs `run` on `view`, while the view exists.
pub(crate) fn view_action<T: 'static>(
    label: impl Into<SharedString>,
    view: &WeakEntity<T>,
    run: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> MenuItem {
    let view = view.clone();
    MenuItem::action(label, move |window, cx| {
        let _ = view.update(cx, |view, cx| run(view, window, cx));
    })
}

/// A [`view_action`] with `icon`.
pub(crate) fn view_entry<T: 'static>(
    label: impl Into<SharedString>,
    icon: IconName,
    view: &WeakEntity<T>,
    run: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> MenuItem {
    view_action(label, view, run).icon(icon)
}

/// The label of the Mod+`key` shortcut: Cmd on macOS, Ctrl elsewhere.
#[must_use]
pub(crate) fn mod_key(key: &str) -> SharedString {
    platform_keys(&format!("Mod+{key}"))
}

/// The label of the Delete key, which deletes the selected entry.
#[must_use]
pub(crate) const fn delete_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌫"
    } else {
        "Del"
    }
}

/// `text` with the keys of this platform in place of each `Mod+` and `Mod+Shift+`: `⌘` and `⇧⌘` on
/// macOS, `Ctrl+` and `Ctrl+Shift+` elsewhere.
#[must_use]
pub(crate) fn platform_keys(text: &str) -> SharedString {
    if cfg!(target_os = "macos") {
        text.replace("Mod+Shift+", "⇧⌘").replace("Mod+", "⌘").into()
    } else {
        text.replace("Mod+", "Ctrl+").into()
    }
}

/// "Copy" on `view`, with the Mod+C key.
pub(crate) fn copy_entry<T: 'static>(
    view: &WeakEntity<T>,
    run: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> MenuItem {
    view_entry("Copy", IconName::Copy, view, run).shortcut(mod_key("C"))
}

/// "Duplicate" on `view`.
pub(crate) fn duplicate_entry<T: 'static>(
    view: &WeakEntity<T>,
    run: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> MenuItem {
    view_entry("Duplicate", IconName::CopyPlus, view, run)
}

/// A destructive entry on `view`, such as "Delete" or "Remove", for the end of a menu.
pub(crate) fn danger_entry<T: 'static>(
    label: &'static str,
    view: &WeakEntity<T>,
    run: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> MenuItem {
    view_entry(label, IconName::Trash2, view, run).danger()
}

/// The menu of a stat: "Show breakdown" with `show_breakdown`, and "Copy value", which copies
/// `value`.
pub(crate) fn stat_menu(
    show_breakdown: Option<impl Fn(&mut Window, &mut App) + 'static>,
    value: &str,
) -> Vec<MenuItem> {
    let value = value.to_owned();
    let copy = MenuItem::action("Copy value", move |_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
    })
    .icon(IconName::Copy);
    let show = show_breakdown
        .map(|show| MenuItem::action("Show breakdown", show).icon(IconName::ListTree));
    join_groups([show.into_iter().collect(), vec![copy]])
}

/// "Open wiki page" for the wiki page `name` of `game`, in the browser of the system.
pub(crate) fn wiki_entry(game: Game, name: &str) -> MenuItem {
    let url = wiki_url(game, name);
    MenuItem::action("Open wiki page", move |_, cx| cx.open_url(&url)).icon(IconName::ExternalLink)
}

/// "Open wiki page" of the build item `item`.
pub(crate) fn item_wiki_entry(game: Game, item: &BuildItemView) -> MenuItem {
    wiki_entry(
        game,
        wiki::item_page(&item.raw, &item.craft_state.base_name),
    )
}

/// The entries of `groups` with a divider between groups. Empty groups add nothing.
pub(crate) fn join_groups(groups: impl IntoIterator<Item = Vec<MenuItem>>) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !items.is_empty() {
            items.push(MenuItem::separator());
        }
        items.extend(group);
    }
    items
}
