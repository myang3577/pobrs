//! Tests of batches of build edits.

use serde_json::json;

use super::{BuildEdit, GroupRef, NodeRef};
use crate::tests::loaded_state;
use crate::{BuildSession, SessionError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn main_group() -> GroupRef {
    GroupRef {
        index: 1,
        label: "Main".to_owned(),
    }
}

/// The level, the allocated nodes, and the notes of the build of `session`.
fn level_nodes_notes(session: &BuildSession) -> Result<(u32, Vec<u32>, String), SessionError> {
    let view = session
        .build_view()?
        .ok_or(pob_build::BuildError::NoActiveBuild)?;
    Ok((view.level, view.allocated_nodes, view.notes))
}

#[test]
fn applied_edits_are_one_undo_step() -> TestResult {
    let session = loaded_state()?;
    let before = level_nodes_notes(&session)?;
    let expected = session.revision()?;

    let edited = session.apply_edits(
        &[
            BuildEdit::SetLevel { level: 40 },
            BuildEdit::DeallocateNodes {
                nodes: vec![NodeRef::Name("brute".to_owned())],
            },
            BuildEdit::SetNotes {
                notes: "Agent notes".to_owned(),
            },
        ],
        expected,
    )?;
    assert_eq!(edited.revision, session.revision()?);
    assert_ne!(edited.revision, expected);
    assert!(
        edited.changes.iter().any(|change| change.delta != 0.0),
        "{:?}",
        edited.changes
    );
    assert_eq!(
        level_nodes_notes(&session)?,
        (40, vec![1], "Agent notes".to_owned())
    );

    session.undo_build()?;
    assert_eq!(level_nodes_notes(&session)?, before);
    assert!(!session.can_undo());
    Ok(())
}

#[test]
fn a_failed_edit_leaves_the_build_and_its_history_unchanged() -> TestResult {
    let session = loaded_state()?;
    let before = level_nodes_notes(&session)?;
    let expected = session.revision()?;

    let result = session.apply_edits(
        &[
            BuildEdit::SetLevel { level: 40 },
            BuildEdit::AddGem {
                group: main_group(),
                gem: "Cleave".to_owned(),
            },
            BuildEdit::RemoveGem {
                group: main_group(),
                gem: 9,
            },
        ],
        expected,
    );
    assert!(
        matches!(
            result,
            Err(SessionError::BuildEdit {
                number: 3,
                op: "remove_gem",
                ..
            })
        ),
        "{result:?}"
    );
    assert_eq!(level_nodes_notes(&session)?, before);
    assert_eq!(session.revision()?, expected);
    assert!(!session.can_undo());
    Ok(())
}

#[test]
fn edits_of_an_older_version_are_a_conflict() -> TestResult {
    let session = loaded_state()?;
    let expected = session.revision()?;
    session.update_notes("The user types".to_owned())?;
    let current = session.revision()?;
    assert_ne!(current, expected, "a notes edit changes the version");

    let result = session.apply_edits(&[BuildEdit::SetLevel { level: 40 }], expected);
    assert!(
        matches!(result, Err(SessionError::BuildChanged { current: found, .. }) if found == current),
        "{result:?}"
    );
    assert_eq!(level_nodes_notes(&session)?.0, 30);
    Ok(())
}

#[test]
fn evaluated_edits_leave_the_session_unchanged() -> TestResult {
    let session = loaded_state()?;
    let before = level_nodes_notes(&session)?;
    let revision = session.revision()?;

    let evaluated = session.evaluate_edits(&[BuildEdit::DeallocateNodes {
        nodes: vec![NodeRef::Id(2)],
    }])?;
    assert_eq!(evaluated.revision, revision);
    assert!(
        evaluated.changes.iter().any(|change| change.delta < 0.0),
        "{:?}",
        evaluated.changes
    );
    assert_eq!(level_nodes_notes(&session)?, before);
    assert_eq!(session.revision()?, revision);
    assert!(!session.can_undo());
    Ok(())
}

#[test]
fn a_group_with_another_label_fails() -> TestResult {
    let session = loaded_state()?;
    let result = session.evaluate_edits(&[BuildEdit::AddGem {
        group: GroupRef {
            index: 1,
            label: "Other".to_owned(),
        },
        gem: "Cleave".to_owned(),
    }]);
    let message = result.err().map(|error| error.to_string());
    assert!(
        message
            .as_deref()
            .is_some_and(|message| message.contains("is `Main`, not `Other`")),
        "{message:?}"
    );
    Ok(())
}

#[test]
fn nodes_resolve_by_name_and_must_be_allocated_to_deallocate() -> TestResult {
    let session = loaded_state()?;
    let unknown = session.evaluate_edits(&[BuildEdit::AllocateNodes {
        nodes: vec![NodeRef::Name("Nowhere".to_owned())],
    }]);
    assert!(unknown.is_err_and(|error| error.to_string().contains("no passive node is named")));
    let not_allocated = session.evaluate_edits(&[BuildEdit::DeallocateNodes {
        nodes: vec![NodeRef::Id(3)],
    }]);
    assert!(not_allocated.is_err_and(|error| error.to_string().contains("3 is not allocated")));

    let expected = session.revision()?;
    session.apply_edits(
        &[BuildEdit::AllocateNodes {
            nodes: vec![NodeRef::Name("Proxy".to_owned())],
        }],
        expected,
    )?;
    assert_eq!(level_nodes_notes(&session)?.1, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn edits_read_from_json_by_op() -> TestResult {
    let edits: Vec<BuildEdit> = serde_json::from_value(json!([
        {"op": "allocate_nodes", "nodes": ["Brute", 3]},
        {"op": "set_gem", "group": {"index": 1, "label": "Main"}, "gem": 1, "level": 21},
        {"op": "set_config", "key": "usePowerCharges", "value": false},
        {"op": "set_config", "key": "enemyIsBoss", "value": null},
    ]))?;
    assert_eq!(
        edits.iter().map(BuildEdit::op).collect::<Vec<_>>(),
        ["allocate_nodes", "set_gem", "set_config", "set_config"]
    );
    assert_eq!(
        edits[0],
        BuildEdit::AllocateNodes {
            nodes: vec![NodeRef::Name("Brute".to_owned()), NodeRef::Id(3)]
        }
    );
    let typo = serde_json::from_value::<BuildEdit>(json!({"op": "set_level", "lvl": 40}));
    assert!(typo.is_err());

    let session = loaded_state()?;
    let expected = session.revision()?;
    session.apply_edits(&edits[1..], expected)?;
    let view = session.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.skills[0].gems[0].level, Some(21));
    assert!(view.config.iter().all(|input| input.name != "enemyIsBoss"));
    Ok(())
}
