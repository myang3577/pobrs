use pob_build::BuildError;
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::*;
use crate::tests::{test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn planner_text() -> BuildPlannerText {
    BuildPlannerText {
        name: "Test".to_owned(),
        author: String::new(),
        description: String::new(),
        generated_item_text: false,
    }
}

#[test]
fn existing_files_stop_an_export_that_does_not_overwrite() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_existing")?;
    let path = fixture
        .root()
        .join("a.build")
        .to_string_lossy()
        .into_owned();
    let files = [BuildPlannerFile {
        path: path.clone(),
        text: "{}".to_owned(),
    }];
    let first = write_files(&files, |_| false, "/none/");
    assert!(
        matches!(&first, BuildPlannerWrite::Written { files, errors }
        if files.len() == 1 && errors.is_empty())
    );
    let second = write_files(&files, |_| false, "/none/");
    assert!(matches!(&second, BuildPlannerWrite::Existing { files } if files[0].path == path));
    let third = write_files(&files, |_| true, "/none/");
    assert!(matches!(third, BuildPlannerWrite::Written { .. }));
    Ok(())
}

#[test]
fn batch_writes_keep_the_path_and_io_error_of_each_failed_file() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_batch")?;
    let blocked = fixture.root().join("blocked");
    std::fs::write(&blocked, "")?;
    let paths = [
        blocked.join("one.build"),
        fixture.root().join("two.build"),
        blocked.join("three.build"),
    ];
    let input = paths.each_ref().map(|path| BuildPlannerFile {
        path: path.to_string_lossy().into_owned(),
        text: "{}".to_owned(),
    });
    let BuildPlannerWrite::Written { files, errors } = write_files(&input, |_| true, "/none/")
    else {
        return Err("expected written results".into());
    };
    let [written] = files.as_slice() else {
        return Err("expected one written file".into());
    };
    let [one, three] = errors.as_slice() else {
        return Err("expected two write failures".into());
    };
    assert_eq!(one.path, paths[0]);
    assert_eq!(written.path, input[1].path);
    assert_eq!(three.path, paths[2]);
    assert_eq!(std::fs::read_to_string(&paths[1])?, "{}");
    let expected = std::fs::File::create(blocked.join("probe"))
        .err()
        .ok_or("expected I/O failure")?;
    assert_eq!(one.source.kind(), expected.kind());
    assert_eq!(three.source.kind(), expected.kind());
    Ok(())
}

#[test]
fn single_export_returns_a_typed_write_error() -> TestResult {
    let state = test_state();
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe2)?);
    state.import_build(
        r#"<PathOfBuilding2><Build className="Witch"/><Tree activeSpec="1">
        <Spec treeVersion="1_0" classId="1"/></Tree></PathOfBuilding2>"#,
    )?;
    let fixture = DesktopFixture::new("build_planner_single")?;
    let blocked = fixture.root().join("blocked");
    std::fs::write(&blocked, "")?;
    let path = blocked.join("build.build");
    let result = state.export_build_planner_file(
        "/none/",
        path.to_string_lossy().into_owned(),
        &planner_text(),
        BuildPlannerSets {
            tree_spec: 1,
            skill_set: 1,
            item_set: 1,
        },
        true,
    );
    let Err(SessionError::PlannerWrite(err)) = result else {
        return Err(format!("expected a planner write error, got {result:?}").into());
    };
    assert_eq!(err.path, path);
    let expected = std::fs::File::create(blocked.join("probe"))
        .err()
        .ok_or("expected I/O failure")?;
    assert_eq!(err.source.kind(), expected.kind());
    Ok(())
}

#[test]
fn batch_export_propagates_a_typed_generation_error() -> TestResult {
    let state = test_state();
    state.import_build(r#"<PathOfBuilding2><Build className="Witch"/></PathOfBuilding2>"#)?;
    let result =
        state.export_build_planner_loadouts("/none/", "build.build", &planner_text(), false);
    assert!(
        matches!(
            result,
            Err(SessionError::Build(BuildError::GameDataNotLoaded(
                Game::Poe2
            )))
        ),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn a_new_conflict_after_approval_requires_its_own_confirmation() -> TestResult {
    let fixture = DesktopFixture::new("build_planner_scope")?;
    let a = fixture.root().join("a.build");
    let b = fixture.root().join("b.build");
    std::fs::write(&a, "original A")?;
    let files = [&a, &b].map(|path| BuildPlannerFile {
        path: path.to_string_lossy().into_owned(),
        text: "{}".to_owned(),
    });
    let BuildPlannerWrite::Existing { files: conflicts } = write_files(&files, |_| false, "/none/")
    else {
        return Err("expected a conflict for A".into());
    };
    assert_eq!(conflicts.len(), 1);

    std::fs::write(&b, "new B")?;
    let retry = write_files(
        &files,
        |path| conflicts.iter().any(|file| file.path == path),
        "/none/",
    );
    assert!(
        matches!(retry, BuildPlannerWrite::Existing { files } if files.len() == 1 && files[0].path == b.to_string_lossy())
    );
    assert_eq!(std::fs::read_to_string(a)?, "original A");
    assert_eq!(std::fs::read_to_string(b)?, "new B");
    Ok(())
}
