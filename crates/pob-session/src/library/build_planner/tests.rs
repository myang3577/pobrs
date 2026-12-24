use pob_build::BuildError;
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::*;
use crate::tests::{test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const FIRST_SETS: PlannerExportKind = PlannerExportKind::Sets(BuildPlannerSets {
    tree_spec: 1,
    skill_set: 1,
    item_set: 1,
});

fn planner_text() -> BuildPlannerText {
    BuildPlannerText {
        name: "Test".to_owned(),
        author: String::new(),
        description: String::new(),
        generated_item_text: false,
    }
}

/// An export of `{}` to each of `names` in `folder`.
fn export(folder: &Path, names: &[&str]) -> PlannerExport {
    let file = |name: &&str| BuildPlannerFile {
        path: folder.join(name).to_string_lossy().into_owned(),
        text: "{}".to_owned(),
    };
    PlannerExport {
        folder: folder.to_owned(),
        files: names.iter().map(file).collect(),
    }
}

#[test]
fn existing_files_stop_an_export_until_the_user_approves_them() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_existing")?;
    let export = export(fixture.root(), &["a.build"]);
    assert!(matches!(
        export.write(&[]),
        BuildPlannerWrite::Written { files, errors } if files.len() == 1 && errors.is_empty()
    ));
    let BuildPlannerWrite::Existing(existing) = export.write(&[]) else {
        return Err("expected a conflict".into());
    };
    assert_eq!(existing, [export.files[0].path.clone()]);
    assert!(matches!(
        export.write(&existing),
        BuildPlannerWrite::Written { .. }
    ));
    Ok(())
}

#[test]
fn a_missing_folder_is_not_created() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_missing")?;
    let folder = fixture.root().join("missing");
    assert!(matches!(
        export(&folder, &["a.build"]).write(&[]),
        BuildPlannerWrite::NoFolder
    ));
    assert!(!folder.exists());
    Ok(())
}

#[test]
fn a_batch_writes_the_other_files_when_one_file_fails() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_batch")?;
    let export = export(fixture.root(), &["gone/one.build", "two.build"]);
    let BuildPlannerWrite::Written { files, errors } = export.write(&[]) else {
        return Err("expected written results".into());
    };
    assert_eq!(files, [export.files[1].path.clone()]);
    let [error] = errors.as_slice() else {
        return Err("expected one write failure".into());
    };
    assert_eq!(error.path, fixture.root().join("gone/one.build"));
    assert_eq!(error.source.kind(), io::ErrorKind::NotFound);
    assert_eq!(std::fs::read_to_string(&files[0])?, "{}");
    Ok(())
}

#[test]
fn a_new_conflict_after_approval_requires_its_own_confirmation() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_scope")?;
    let [a, b] = ["a.build", "b.build"].map(|name| fixture.root().join(name));
    std::fs::write(&a, "original A")?;
    let export = export(fixture.root(), &["a.build", "b.build"]);
    let BuildPlannerWrite::Existing(conflicts) = export.write(&[]) else {
        return Err("expected a conflict for A".into());
    };
    assert_eq!(conflicts, [export.files[0].path.clone()]);

    std::fs::write(&b, "new B")?;
    assert!(matches!(
        export.write(&conflicts),
        BuildPlannerWrite::Existing(files) if files == [export.files[1].path.clone()]
    ));
    assert_eq!(std::fs::read_to_string(a)?, "original A");
    assert_eq!(std::fs::read_to_string(b)?, "new B");
    Ok(())
}

#[test]
fn a_file_has_the_name_of_the_build_and_the_version_of_its_tree() -> TestResult {
    let state = test_state();
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe2)?);
    state.import_build(
        r#"<PathOfBuilding2><Build className="Witch"/><Tree activeSpec="1">
        <Spec treeVersion="1_0" classId="1"/></Tree>
        <Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
        <Items activeItemSet="1"><ItemSet id="1"/></Items>
        <Config activeConfigSet="1"><ConfigSet id="1" title="Default"/></Config></PathOfBuilding2>"#,
    )?;
    for (kind, path) in [
        (FIRST_SETS, "/planner/Test [1.0].build"),
        (
            PlannerExportKind::Loadouts,
            "/planner/Test - Default [1.0].build",
        ),
    ] {
        let export = state.planner_export("/planner/", &planner_text(), kind)?;
        let paths: Vec<_> = export.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, [path]);
        assert!(export.files[0].text.contains("\"Test"));
    }
    Ok(())
}

#[test]
fn an_export_without_game_data_returns_a_typed_error() -> TestResult {
    let state = test_state();
    state.import_build(r#"<PathOfBuilding2><Build className="Witch"/></PathOfBuilding2>"#)?;
    for kind in [FIRST_SETS, PlannerExportKind::Loadouts] {
        let result = state.planner_export("/planner/", &planner_text(), kind);
        assert!(
            matches!(
                result,
                Err(SessionError::Build(BuildError::GameDataNotLoaded(
                    Game::Poe2
                )))
            ),
            "{result:?}"
        );
    }
    Ok(())
}
