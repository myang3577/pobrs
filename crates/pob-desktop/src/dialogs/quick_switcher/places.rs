//! The Window and Build groups: the other windows of the app, the most recently used first, and
//! the saved builds of the user folder, from the build list of the Builds home page.

use gpui::{App, WindowId};
use pob_build::{SavedBuildEntry, SavedBuildList};

use super::rows::{SwitcherGroup, SwitcherRow, SwitcherTarget};
use crate::DesktopApp;
use crate::header::game_metadata::game_label;
use crate::home::builds::rules::character_text;

/// The rows of the windows other than `current`, with their titles, the most recently used first
/// where the platform gives that order.
#[must_use]
pub fn window_rows(current: WindowId, cx: &App) -> Vec<SwitcherRow> {
    cx.window_stack()
        .unwrap_or_else(|| cx.windows())
        .into_iter()
        .filter(|handle| handle.window_id() != current)
        .filter_map(|handle| {
            let title = handle
                .downcast::<DesktopApp>()?
                .read(cx)
                .ok()?
                .window_title()
                .to_owned();
            Some(SwitcherRow {
                key: format!("window:{}", handle.window_id().as_u64()).into(),
                title: title.into(),
                detail: None,
                keys: None,
                art: None,
                group: SwitcherGroup::Window,
                target: SwitcherTarget::Window(handle),
            })
        })
        .collect()
}

/// The rows of the saved builds of `list`, by path.
#[must_use]
pub fn build_rows(list: &SavedBuildList) -> Vec<SwitcherRow> {
    list.builds.iter().map(build_row).collect()
}

fn build_row(build: &SavedBuildEntry) -> SwitcherRow {
    let detail = build.game.map_or_else(
        || character_text(build),
        |game| format!("{} · {}", game_label(game), character_text(build)),
    );
    SwitcherRow {
        key: format!("build:{}", build.path).into(),
        title: build.path.clone().into(),
        detail: Some(detail.into()),
        keys: None,
        art: None,
        group: SwitcherGroup::Build,
        target: SwitcherTarget::Build(build.path.clone()),
    }
}

#[cfg(test)]
mod tests {
    use pob_build::{SavedBuildEntry, SavedBuildList};
    use pob_core::Game;

    use super::build_rows;

    #[test]
    fn a_build_row_names_its_path_game_level_and_class() {
        let list = SavedBuildList {
            builds: vec![SavedBuildEntry {
                path: "Leveling/Boneshatter".to_owned(),
                game: Some(Game::Poe1),
                level: Some(92),
                class_name: Some("Marauder".to_owned()),
                ascend_class_name: Some("Juggernaut".to_owned()),
                modified: None,
            }],
            ..SavedBuildList::default()
        };
        let rows = build_rows(&list);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title.as_ref(), "Leveling/Boneshatter");
        assert_eq!(
            rows[0].detail.as_deref(),
            Some("PoE 1 · Level 92 Juggernaut")
        );
    }
}
