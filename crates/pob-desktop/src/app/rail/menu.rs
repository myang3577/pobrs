//! Right-click context menu for tool rail items.

use gpui::{App, WeakEntity};
use pob_build::SavedBuildEntry;
use rubigo::{IconName, MenuItem};

use super::ToolId;
use crate::app::DesktopApp;
use crate::widgets::context_menu::{join_groups, mod_key, view_entry};
use crate::widgets::document_list::rules::compare_natural;
use crate::windows;

/// Maximum number of recent documents listed in a rail item's context menu.
pub(crate) const MAX_RECENT_DOCUMENTS: usize = 3;

/// Returns up to [`MAX_RECENT_DOCUMENTS`] saved build paths ordered from most recently modified
/// to oldest, breaking ties by natural path order.
#[must_use]
pub(crate) fn recent_build_paths(builds: &[SavedBuildEntry]) -> Vec<String> {
    let mut sorted: Vec<&SavedBuildEntry> = builds.iter().collect();
    sorted.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| compare_natural(&a.path, &b.path))
    });
    sorted
        .into_iter()
        .take(MAX_RECENT_DOCUMENTS)
        .map(|entry| entry.path.clone())
        .collect()
}

/// Builds the right-click context menu items for `tool` on the rail.
#[must_use]
pub(crate) fn rail_item_menu(
    tool: ToolId,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> Vec<MenuItem> {
    let new_doc = match tool {
        ToolId::Builds => view_entry(
            tool.new_document_label(),
            IconName::FilePlus,
            app,
            |app, window, cx| {
                app.new_document_for_tool(ToolId::Builds, window, cx);
            },
        )
        .shortcut(mod_key("N")),
        ToolId::Atlas => MenuItem::action(tool.new_document_label(), |_, _| {})
            .icon(IconName::FilePlus)
            .shortcut(mod_key("N"))
            .disabled(true),
    };

    let home = view_entry(
        tool.home_label(),
        IconName::FolderOpen,
        app,
        move |app, window, cx| {
            app.open_tool_home(tool, window, cx);
        },
    )
    .shortcut(mod_key("O"));

    let recent_group = recent_menu_group(tool, app, cx);

    let open_window = MenuItem::action("Open in new window", move |_, cx| {
        windows::open_new_window_for_tool(tool, cx);
    })
    .icon(IconName::ExternalLink);

    join_groups([vec![new_doc, home], recent_group, vec![open_window]])
}

fn recent_menu_group(tool: ToolId, app: &WeakEntity<DesktopApp>, cx: &App) -> Vec<MenuItem> {
    if tool != ToolId::Builds {
        return Vec::new();
    }
    let paths = app
        .upgrade()
        .map_or_default(|entity| entity.read(cx).recent_build_paths(cx));
    if paths.is_empty() {
        return Vec::new();
    }
    let mut group = Vec::with_capacity(paths.len() + 1);
    group.push(MenuItem::action("Recent", |_, _| {}).disabled(true));
    for path in paths {
        let label = path.clone();
        group.push(view_entry(
            label,
            IconName::Swords,
            app,
            move |app, window, cx| {
                app.open_recent_build(path.clone(), window, cx);
            },
        ));
    }
    group
}
