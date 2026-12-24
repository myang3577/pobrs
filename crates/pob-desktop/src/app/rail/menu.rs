//! Right-click context menu of the rail items of the tools.

use gpui::{App, WeakEntity};
use rubigo::{IconName, MenuItem};

use super::ToolId;
use crate::app::DesktopApp;
use crate::widgets::context_menu::{join_groups, mod_key, view_entry};
use crate::widgets::document_list::rules::compare_natural;
use crate::windows;

/// Maximum number of recent documents listed in a rail item's context menu.
pub(crate) const MAX_RECENT_DOCUMENTS: usize = 3;

/// Returns up to [`MAX_RECENT_DOCUMENTS`] of the saved document `(path, modified)` pairs, from the
/// most recently modified to the oldest, breaking ties by natural path order.
#[must_use]
pub(crate) fn recent_paths<'a>(
    documents: impl IntoIterator<Item = (&'a str, Option<u64>)>,
) -> Vec<String> {
    let mut sorted: Vec<(&str, Option<u64>)> = documents.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| compare_natural(a.0, b.0)));
    sorted
        .into_iter()
        .take(MAX_RECENT_DOCUMENTS)
        .map(|(path, _)| path.to_owned())
        .collect()
}

/// Builds the right-click context menu items for `tool` on the rail.
#[must_use]
pub(crate) fn rail_item_menu(
    tool: ToolId,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> Vec<MenuItem> {
    let open_window = MenuItem::action("Open in new window", move |_, cx| {
        windows::open_new_window_for_tool(tool, cx);
    })
    .icon(IconName::ExternalLink);
    let home = view_entry(
        tool.home_label(),
        tool.home_icon(),
        app,
        move |app, window, cx| {
            app.open_tool_home(tool, window, cx);
        },
    )
    .shortcut(mod_key("O"));
    if tool == ToolId::Crafting {
        return join_groups([vec![home], vec![open_window]]);
    }

    let new_doc = view_entry(
        tool.new_document_label(),
        IconName::FilePlus,
        app,
        move |app, window, cx| app.new_document_for_tool(tool, window, cx),
    )
    .shortcut(mod_key("N"));

    let recent_group = recent_menu_group(tool, app, cx);

    join_groups([vec![new_doc, home], recent_group, vec![open_window]])
}

fn recent_menu_group(tool: ToolId, app: &WeakEntity<DesktopApp>, cx: &App) -> Vec<MenuItem> {
    let paths = app.upgrade().map_or_default(|entity| match tool {
        ToolId::Builds => entity.read(cx).recent_build_paths(cx),
        ToolId::Atlas => entity.read(cx).recent_atlas_paths(cx),
        ToolId::Crafting => Vec::new(),
    });
    if paths.is_empty() {
        return Vec::new();
    }
    let mut group = Vec::with_capacity(paths.len() + 1);
    group.push(MenuItem::action("Recent", |_, _| {}).disabled(true));
    for path in paths {
        let label = path.clone();
        group.push(view_entry(
            label,
            tool.icon(),
            app,
            move |app, window, cx| match tool {
                ToolId::Builds => app.open_recent_build(path.clone(), window, cx),
                ToolId::Atlas => app.open_recent_atlas_tree(path.clone(), window, cx),
                ToolId::Crafting => {}
            },
        ));
    }
    group
}
