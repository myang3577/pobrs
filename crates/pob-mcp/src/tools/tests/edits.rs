//! `evaluate_edits`, `apply_edits`, `undo`, `redo`, `import_build`, and `save_build`.

use crate::tools::sessions::BuildSource;
use pob_core::Game;
use pob_session::edit::build_edits::{BuildEdit, NodeRef};
use pob_session::{ChangeSource, SessionChange};
use serde_json::json;

use super::{Fixture, POE1_XML, TestResult, no_tables};
use crate::tools::ToolError;
use crate::tools::edits::{ApplyEditsParams, ExpectedVersion};
use crate::tools::writes::{BuildText, ImportBuildParams, SaveBuildParams};

fn deallocate_brute() -> Vec<BuildEdit> {
    vec![BuildEdit::DeallocateNodes {
        nodes: vec![NodeRef::Name("Brute".to_owned())],
    }]
}

/// The arguments of `apply_edits` for the version `(generation, revision)`.
fn apply(window: &str, edits: Vec<BuildEdit>, version: (u64, u64)) -> ApplyEditsParams {
    ApplyEditsParams {
        session: window.to_owned(),
        edits,
        expected: ExpectedVersion {
            generation: version.0,
            revision: version.1,
        },
        label: "Drop Brute".to_owned(),
    }
}

#[test]
fn evaluated_edits_return_the_stat_changes_and_leave_the_build() -> TestResult {
    let fixture = Fixture::new("mcp_evaluate_edits")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    let before = fixture.tools.get_tree(&window)?;

    let evaluated = fixture.tools.evaluate_edits(&window, &deallocate_brute())?;
    assert_eq!(
        (evaluated.generation, evaluated.revision),
        (before.generation, before.revision)
    );
    assert!(!evaluated.data.changes.is_empty());
    let after = fixture.tools.get_tree(&window)?;
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.data.nodes.len(), before.data.nodes.len());
    Ok(())
}

#[test]
fn applied_edits_need_the_current_version_and_tell_the_window() -> TestResult {
    let fixture = Fixture::new("mcp_apply_edits")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    let changes = fixture.sessions.changes();
    let read = fixture.tools.get_summary(&window)?;
    let version = (read.generation, read.revision);

    let applied = fixture
        .tools
        .apply_edits(&apply(&window, deallocate_brute(), version))?;
    assert!(applied.revision > read.revision);
    assert!(!applied.data.changes.is_empty());
    let received = changes.try_recv()?;
    let SessionChange::Build {
        id,
        source:
            ChangeSource::Agent {
                label,
                changes: stat_changes,
            },
    } = received
    else {
        return Err(format!("expected an agent build change, got {received:?}").into());
    };
    assert_eq!(id, window.parse()?);
    assert_eq!(label, "Drop Brute");
    assert_ne!(stat_changes, [] as [pob_build::PreviewStatDelta; 0]);

    let stale = fixture.tools.apply_edits(&apply(
        &window,
        vec![BuildEdit::SetLevel { level: 50 }],
        version,
    ));
    let Err(ToolError::Conflict(_, current)) = stale else {
        return Err(format!("expected a conflict, got {stale:?}").into());
    };
    assert_eq!(current.revision, applied.revision);
    assert!(
        stale_message(&window, version, &fixture)?.contains(&format!(
            "currently generation {}, revision {}",
            current.generation, current.revision
        ))
    );
    assert!(changes.try_recv().is_err(), "a conflict changes nothing");
    Ok(())
}

fn stale_message(
    window: &str,
    version: (u64, u64),
    fixture: &Fixture,
) -> Result<String, Box<dyn std::error::Error>> {
    let result = fixture
        .tools
        .apply_edits(&apply(window, Vec::new(), version));
    Ok(result.err().ok_or("no conflict")?.to_string())
}

#[test]
fn undo_and_redo_step_through_the_applied_edits() -> TestResult {
    let fixture = Fixture::new("mcp_undo_redo")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    let read = fixture.tools.get_summary(&window)?;
    fixture.tools.apply_edits(&apply(
        &window,
        serde_json::from_value(json!([
            {"op": "set_level", "level": 40},
            {"op": "set_notes", "notes": "Agent notes"},
        ]))?,
        (read.generation, read.revision),
    ))?;
    assert_eq!(fixture.tools.get_summary(&window)?.data.level, 40);

    let undone = fixture.tools.undo(&window)?;
    assert!(!undone.data.can_undo && undone.data.can_redo);
    assert_eq!(fixture.tools.get_summary(&window)?.data.level, 30);
    assert!(fixture.tools.undo(&window).is_err());
    let redone = fixture.tools.redo(&window)?;
    assert!(redone.data.can_undo && !redone.data.can_redo);
    assert_eq!(fixture.tools.get_summary(&window)?.data.level, 40);
    Ok(())
}

#[test]
fn an_import_replaces_the_build_and_a_save_keeps_other_saved_builds() -> TestResult {
    let fixture = Fixture::new("mcp_import_save")?;
    let (id, _) = fixture
        .sessions
        .open(pob_session::SessionKind::Window, Game::Poe1);
    let window = id.to_string();
    let before = fixture.tools.list_sessions().sessions[0].generation;

    let wrong_kind = fixture.tools.import_build(&ImportBuildParams {
        session: window.clone(),
        build: BuildText::Code(POE1_XML.to_owned()),
        replace_unsaved: false,
    });
    assert!(wrong_kind.is_err_and(|error| error.to_string().contains("pass it as `xml`")));
    let imported = fixture.tools.import_build(&ImportBuildParams {
        session: window.clone(),
        build: BuildText::Xml(POE1_XML.to_owned()),
        replace_unsaved: false,
    })?;
    assert!(imported.generation > before);
    assert_eq!(imported.level, Some(30));

    let save = |name: Option<&str>| {
        fixture.tools.save_build(&SaveBuildParams {
            session: window.clone(),
            name: name.map(str::to_owned),
        })
    };
    assert!(save(None).is_err_and(|error| error.to_string().contains("Give `name`")));
    let saved = save(Some("Agent Build"))?;
    assert_eq!(saved.build_name.as_deref(), Some("Agent Build"));
    assert!(!saved.unsaved_changes);
    assert!(save(None).is_ok());

    fixture.open_window_build()?;
    let other = fixture.tools.save_build(&SaveBuildParams {
        session: "w2".to_owned(),
        name: Some("Agent Build".to_owned()),
    });
    assert!(
        other.is_err(),
        "a save does not replace another saved build"
    );
    Ok(())
}

const POE2_XML: &str = r#"<PathOfBuilding2><Build level="40" targetVersion="0_1" className="Witch"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="3"/></Tree></PathOfBuilding2>"#;

#[test]
fn import_build_never_replaces_an_unsaved_hidden_build() -> TestResult {
    let fixture = Fixture::new("mcp_import_hidden_build")?;
    let window = fixture.open_window_build()?;
    let (_, session) = fixture.tools.session(&window)?;
    let changes = fixture.sessions.changes();
    let import = |xml: &str| {
        fixture.tools.import_build(&ImportBuildParams {
            session: window.clone(),
            build: BuildText::Xml(xml.to_owned()),
            replace_unsaved: false,
        })
    };

    // The present build stays open, so an import of the other game can hide it.
    let switched = import(POE2_XML)?;
    assert_eq!(switched.game, crate::tools::GameName::Poe2);
    assert!(changes.try_recv().is_ok());

    let refused = import(POE1_XML);
    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.to_string().contains("that it does not show")),
        "{refused:?}"
    );
    assert_eq!(session.active_game(), Game::Poe2);
    assert!(changes.try_recv().is_err(), "a refusal emits no change");

    // A saved hidden build can be replaced.
    session.save_kept_build(Some("Hidden"))?;
    assert_eq!(import(POE1_XML)?.game, crate::tools::GameName::Poe1);
    Ok(())
}

#[test]
fn import_build_replaces_the_unsaved_shown_build_only_on_request() -> TestResult {
    let fixture = Fixture::new("mcp_import_shown_build")?;
    let window = fixture.open_window_build()?;
    let (_, session) = fixture.tools.session(&window)?;
    let import = |replace_unsaved: bool| {
        fixture.tools.import_build(&ImportBuildParams {
            session: window.clone(),
            build: BuildText::Xml(POE1_XML.to_owned()),
            replace_unsaved,
        })
    };
    let generation = session.revision()?.generation;
    let refused = import(false);
    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.to_string().contains("set `replace_unsaved`")),
        "{refused:?}"
    );
    assert_eq!(session.revision()?.generation, generation);
    assert!(import(true)?.generation > generation);

    session.save_build("Shown")?;
    import(false)?;
    Ok(())
}

/// A session without a window has no user who can save the hidden build.
#[test]
fn import_build_replaces_the_hidden_build_of_a_windowless_session() -> TestResult {
    let fixture = Fixture::new("mcp_import_windowless")?;
    let opened = fixture
        .tools
        .open_session(&BuildSource::Xml(POE1_XML.to_owned()))?;
    for (xml, game) in [
        (POE2_XML, crate::tools::GameName::Poe2),
        (POE1_XML, crate::tools::GameName::Poe1),
    ] {
        let imported = fixture.tools.import_build(&ImportBuildParams {
            session: opened.session.clone(),
            build: BuildText::Xml(xml.to_owned()),
            replace_unsaved: false,
        })?;
        assert_eq!(imported.game, game);
    }
    Ok(())
}

#[test]
fn an_edit_from_before_a_game_switch_changes_no_build() -> TestResult {
    let fixture = Fixture::new("mcp_switch_edit")?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    let (_, session) = fixture.tools.session(&window)?;
    let read = fixture.tools.get_tree(&window)?;
    let stale = apply(
        &window,
        deallocate_brute(),
        (read.generation, read.revision),
    );

    session.switch_game(Game::Poe2)?;
    let shown = fixture.tools.get_summary(&window);
    assert!(shown.is_err() || shown.is_ok_and(|shown| shown.generation != read.generation));
    assert!(fixture.tools.apply_edits(&stale).is_err());

    session.switch_game(Game::Poe1)?;
    assert!(fixture.tools.apply_edits(&stale).is_err());
    let after = fixture.tools.get_tree(&window)?;
    assert_ne!(after.generation, read.generation);
    assert_eq!(after.data.nodes.len(), read.data.nodes.len());
    Ok(())
}
