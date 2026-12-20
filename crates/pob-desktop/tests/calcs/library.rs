//! The Calcs minion library buttons open the shared monster library modal.

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{DesktopFixture, complete_game_data, desktop_tree};
use pob_session::{BuildSession, SessionKind, Sessions};
use serde_json::json;

use super::{LIFE_OVERLAY_TOTAL, TestResult, check, gem, open_calcs_shell, spell};

fn monster_session(
    fixture: &DesktopFixture,
    game: Game,
) -> Result<BuildSession, Box<dyn std::error::Error>> {
    let (tag, class, name) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "Raise Spectre"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "Companion: Wolf"),
    };
    let mut skill = spell("Summon", 0.0);
    skill["name"] = json!(name);
    if game == Game::Poe1 {
        skill["stat_sets"][0]["base_flags"] = json!(["spectre"]);
    }
    let data: GameDataBundle = serde_json::from_value(complete_game_data(json!({
        "game": game, "upstream_commit": "test", "skills": [skill], "gems": [gem("Summon")],
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [],
                           "nodes": [{"id": 1, "index": 0, "size": 0}]},
    })))?;
    let tree = desktop_tree(game)?;
    let data_dir = fixture.write_game_data_with_tree("data", &tree, &data)?;
    let root = fixture.root();
    let sessions = Sessions::new(root, pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data_dir));
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    assert!(
        session
            .status()?
            .session_status
            .loaded_games
            .contains(&game)
    );
    session.import_build(&format!(
        r#"<{tag}><Build level="30" className="{class}" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="{}" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true"><Gem nameSpec="Summon" skillId="Summon" level="1"/></Skill>
</SkillSet></Skills></{tag}>"#,
        tree.tree_version
    ))?;
    Ok(session)
}

#[gpui::test]
fn calcs_minion_buttons_open_the_monster_library(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        for game in [Game::Poe1, Game::Poe2] {
            let fixture = DesktopFixture::new("calcs_monster_library")?;
            let session = monster_session(&fixture, game)?;
            let mut shell = open_calcs_shell(session, cx)?;
            assert!(
                !shell
                    .app
                    .read_with(shell.visual, |app, _| app.is_monster_library_open())
            );
            shell.click("calcs-manage-monsters")?;
            assert!(
                shell
                    .app
                    .read_with(shell.visual, |app, _| app.is_monster_library_open())
            );
            assert!(shell.bounds("monster-library-save-btn").is_some());
            shell.visual.simulate_keystrokes("escape");
            shell.settle();
            assert!(
                !shell
                    .app
                    .read_with(shell.visual, |app, _| app.is_monster_library_open())
            );
        }
        Ok(())
    })());
}

#[gpui::test]
fn the_monster_library_takes_input_over_a_floating_calcs_panel(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_library_overlap")?;
        let mut shell = open_calcs_shell(monster_session(&fixture, Game::Poe1)?, cx)?;
        let save_button = "monster-library-save-btn";
        shell.click("calcs-manage-monsters")?;
        let save = shell.bounds(save_button).ok_or("no Save button")?.center();
        shell.visual.simulate_keystrokes("escape");
        shell.settle();

        shell.pop_out_life()?;
        let grip = shell.bounds("overlay-Life-grip").ok_or("no grip")?.center();
        let cell = shell.bounds(LIFE_OVERLAY_TOTAL).ok_or("no Life cell")?;
        let target = grip + (save - cell.center());
        let button = MouseButton::Left;
        let modifiers = Modifiers::default();
        shell.visual.simulate_mouse_down(grip, button, modifiers);
        shell.visual.simulate_mouse_move(target, button, modifiers);
        shell.visual.simulate_mouse_up(target, button, modifiers);
        shell.settle();
        let overlap = shell
            .bounds(LIFE_OVERLAY_TOTAL)
            .ok_or("no moved Life cell")?;
        assert!(overlap.contains(&save));

        shell.click("calcs-manage-monsters")?;
        shell.click(save_button)?;
        assert!(
            !shell
                .app
                .read_with(shell.visual, |app, _| app.is_monster_library_open()),
            "Save receives the click at the overlap"
        );
        assert_eq!(shell.bounds(LIFE_OVERLAY_TOTAL), Some(overlap));
        shell.click(LIFE_OVERLAY_TOTAL)?;
        assert!(shell.bounds("calcs-cell-breakdown").is_some());
        Ok(())
    })());
}
