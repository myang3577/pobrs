//! GPUI tests for the builds of both games in the `Saved builds` list: the game filter, the game
//! badge, and the sort mode that the user folder remembers.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::dialogs::builds::BuildsModal;
use pob_session::settings::BuildSort;

use crate::support::new_fixture;
use crate::{open_shell, write_both_games};

const POE1_BUILD: &str =
    "<PathOfBuilding><Build level=\"1\" className=\"Scion\"/></PathOfBuilding>";
const POE2_BUILD: &str =
    "<PathOfBuilding2><Build level=\"5\" className=\"Warrior\"/></PathOfBuilding2>";

#[gpui::test]
fn the_list_filters_by_game_and_remembers_the_sort(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_user_folder") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let builds = fixture.root().join("builds");
    for (name, xml) in [("A-high", POE2_BUILD), ("B-low", POE1_BUILD)] {
        let written = std::fs::create_dir_all(&builds)
            .and_then(|()| std::fs::write(builds.join(format!("{name}.xml")), xml));
        assert!(written.is_ok(), "write {name}: {written:?}");
    }
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    let open = |visual: &mut VisualTestContext| {
        app.update_in(visual, |a, window, cx| {
            a.open_builds_dialog(None, window, cx);
        });
        visual.run_until_parked();
        let modal = app.read_with(visual, |a, _| a.builds_modal());
        assert!(modal.is_some(), "the Builds dialog opens");
        modal
    };
    let Some(modal) = open(visual) else {
        return;
    };
    let paths = |modal: &Entity<BuildsModal>, visual: &mut VisualTestContext| {
        modal.read_with(visual, |m, _| {
            m.visible_rows()
                .into_iter()
                .map(|row| (row.path, row.build.and_then(|build| build.game)))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        paths(&modal, visual),
        [
            ("A-high".to_owned(), Some(Game::Poe2)),
            ("B-low".to_owned(), Some(Game::Poe1)),
        ]
    );

    modal.update(visual, |m, cx| m.set_game_filter(Some(Game::Poe2), cx));
    assert_eq!(
        paths(&modal, visual),
        [("A-high".to_owned(), Some(Game::Poe2))]
    );
    modal.update(visual, |m, cx| {
        m.set_game_filter(None, cx);
        m.set_sort(BuildSort::Level, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |s, _| s.build_session().build_sort()),
        BuildSort::Level
    );
    let settings = std::fs::read_to_string(fixture.root().join("settings.json"));
    assert!(
        settings
            .as_deref()
            .is_ok_and(|text| text.contains("\"build_sort\": \"level\"")),
        "{settings:?}"
    );

    let Some(reopened) = open(visual) else {
        return;
    };
    let names: Vec<String> = paths(&reopened, visual)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(names, ["B-low", "A-high"], "the sort by level stays");
}
