//! Many sessions in one process: IDs, shared game data, and the shared build library.

use std::sync::Arc;

use pob_build::SavedKind;
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::{SessionKind, Sessions};
use crate::BuildSession;
use crate::tests::POE1_XML;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sessions(fixture: &DesktopFixture) -> Sessions {
    let root = fixture.root();
    Sessions::new(root.join("builds"), root.join("settings.json"))
}

fn ids(sessions: &Sessions) -> Vec<String> {
    sessions
        .list()
        .iter()
        .map(|entry| entry.id.to_string())
        .collect()
}

fn build_name(session: &BuildSession) -> Result<Option<String>, Box<dyn std::error::Error>> {
    Ok(session
        .build_view()?
        .ok_or("missing view")?
        .session
        .active_build_name)
}

#[test]
fn ids_count_each_kind_and_are_never_reused() -> TestResult {
    let fixture = DesktopFixture::new("session_ids")?;
    let sessions = sessions(&fixture);
    let (w1, _) = sessions.open(SessionKind::Window, Game::Poe1);
    let (w2, _) = sessions.open(SessionKind::Window, Game::Poe1);
    let (s1, _) = sessions.open(SessionKind::Windowless, Game::Poe1);
    assert_eq!([w1, w2, s1].map(|id| id.to_string()), ["w1", "w2", "s1"]);
    assert_eq!(s1.kind(), SessionKind::Windowless);

    assert!(sessions.close(&w2));
    assert!(!sessions.close(&w2), "a closed session closes once");
    assert!(sessions.get(&w2).is_none());
    let (w3, _) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(w3.to_string(), "w3");
    assert_eq!(ids(&sessions), ["w1", "s1", "w3"]);
    assert!(sessions.get(&s1).is_some());
    Ok(())
}

#[test]
fn a_session_opens_with_a_clean_build_of_its_game() -> TestResult {
    let fixture = DesktopFixture::new("session_open_game")?;
    let data = fixture.write_game_data(Game::Poe2, "data")?;
    let sessions = sessions(&fixture);
    let (_, before) = sessions.open(SessionKind::Window, Game::Poe2);
    sessions.load_game_data(&Ok(data));
    let (_, after) = sessions.open(SessionKind::Window, Game::Poe2);
    for session in [&before, &after] {
        let view = session.build_view()?.ok_or("missing view")?;
        assert_eq!(view.game, Game::Poe2);
        assert!(view.evaluated, "the blank build gets the loaded data");
        assert!(!view.session.is_dirty);
    }
    Ok(())
}

#[test]
fn sessions_share_one_copy_of_the_game_data() -> TestResult {
    let fixture = DesktopFixture::new("shared_game_data")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    let sessions = sessions(&fixture);
    let (_, before) = sessions.open(SessionKind::Window, Game::Poe1);
    let blank = before.build_view()?.ok_or("missing view")?;
    assert_eq!(blank.allocated_nodes, Vec::<u32>::new());

    sessions.load_game_data(&Ok(data.clone()));
    let first = before
        .lock()?
        .game_data_shared(Game::Poe1)
        .ok_or("the first load did not reach the open session")?;
    sessions.clone().load_game_data(&Ok(data));
    let (_, after) = sessions.open(SessionKind::Windowless, Game::Poe1);
    for session in [&before, &after] {
        let view = session.build_view()?.ok_or("missing view")?;
        assert!(view.evaluated);
        assert_eq!(view.allocated_nodes, vec![1], "class start from data");
        assert!(!view.session.is_dirty);
        let current = session
            .lock()?
            .game_data_shared(Game::Poe1)
            .ok_or("session has no game data")?;
        assert!(Arc::ptr_eq(&first, &current));
    }
    Ok(())
}

#[test]
fn renaming_or_deleting_a_saved_build_updates_every_session() -> TestResult {
    let fixture = DesktopFixture::new("shared_saved_build")?;
    let sessions = sessions(&fixture);
    let (_, first) = sessions.open(SessionKind::Window, Game::Poe1);
    let (other_id, other) = sessions.open(SessionKind::Window, Game::Poe1);
    first.import_build(POE1_XML)?;
    first.save_build("Alpha")?;
    other.load_saved_build("Alpha")?;

    first.rename_saved(SavedKind::Build, "Alpha", "Beta")?;
    assert_eq!(build_name(&first)?.as_deref(), Some("Beta"));
    assert_eq!(build_name(&other)?.as_deref(), Some("Beta"));
    let entry = sessions
        .list()
        .into_iter()
        .find(|entry| entry.id == other_id)
        .ok_or("missing entry")?;
    assert_eq!(entry.build_name.as_deref(), Some("Beta"));

    first.delete_saved(SavedKind::Build, "Beta")?;
    assert_eq!(build_name(&first)?, None);
    assert_eq!(build_name(&other)?, None);
    Ok(())
}

#[test]
fn concurrent_shared_item_writes_keep_every_item() -> TestResult {
    const ITEMS: usize = 10;
    let fixture = DesktopFixture::new("shared_item_race")?;
    let sessions = sessions(&fixture);
    let writers: Vec<_> = (0..2)
        .map(|writer| {
            let (_, session) = sessions.open(SessionKind::Windowless, Game::Poe1);
            std::thread::spawn(move || {
                for item in 0..ITEMS {
                    let text = format!("Rarity: NORMAL\nItem {writer}-{item}\nIron Ring");
                    session.share_item_text(&text).map(drop)?;
                }
                Ok::<(), crate::SessionError>(())
            })
        })
        .collect();
    for writer in writers {
        writer.join().map_err(|_| "writer panicked")??;
    }
    let (_, reader) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(reader.list_shared_items()?.len(), 2 * ITEMS);
    Ok(())
}

#[test]
fn revision_counts_edits_and_build_replacements() -> TestResult {
    let fixture = DesktopFixture::new("session_revision")?;
    let (_, session) = sessions(&fixture).open(SessionKind::Window, Game::Poe1);
    let start = session.revision()?;

    session.set_build_header(Some(10), "Marauder", None, None)?;
    let edited = session.revision()?;
    assert_eq!(edited.generation, start.generation);
    assert!(edited.revision > start.revision);

    session.new_build(Game::Poe1)?;
    let replaced = session.revision()?;
    assert!(replaced.generation > edited.generation);
    assert!(replaced.revision > edited.revision);
    Ok(())
}
