//! The Calcs minion library buttons open the shared monster library modal.

use gpui::TestAppContext;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{DesktopFixture, complete_game_data, desktop_tree};
use pob_workbench::Workbench;
use serde_json::json;

use super::{TestResult, check, gem, open_calcs_shell, spell};

fn monster_workbench(
    fixture: &DesktopFixture,
    game: Game,
) -> Result<Workbench, Box<dyn std::error::Error>> {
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
    let data_dir = fixture.write_bundle("data", &tree, &data)?;
    let root = fixture.root();
    let workbench = Workbench::new(root.join("builds"), root.join("settings.json"));
    workbench.load_game_data(game, &data_dir)?;
    workbench.import_build(&format!(
        r#"<{tag}><Build level="30" className="{class}" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="{}" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true"><Gem nameSpec="Summon" skillId="Summon" level="1"/></Skill>
</SkillSet></Skills></{tag}>"#,
        tree.tree_version
    ))?;
    Ok(workbench)
}

#[gpui::test]
fn calcs_minion_buttons_open_the_monster_library(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        for game in [Game::Poe1, Game::Poe2] {
            let fixture = DesktopFixture::new("calcs_monster_library")?;
            let workbench = monster_workbench(&fixture, game)?;
            let mut shell = open_calcs_shell(workbench, cx)?;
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
