//! Many sessions in one process: IDs, shared game data, and the shared build library.

use std::sync::Arc;

use pob_build::{OldVersion, SavedKind};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::{ChangeSource, SessionChange, SessionId, SessionKind, Sessions};
use crate::BuildSession;
use crate::tests::POE1_XML;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sessions(fixture: &DesktopFixture) -> Sessions {
    let root = fixture.root();
    Sessions::new(root, crate::assets::AssetStore::default())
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
    other.load_saved_build("Alpha", OldVersion::Convert)?;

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

#[test]
fn session_ids_parse_from_their_text() {
    for text in ["w1", "s12"] {
        assert_eq!(
            text.parse::<SessionId>().map(|id| id.to_string()),
            Ok(text.to_owned())
        );
    }
    for text in ["", "w", "x1", "w-1", "w+1", "s1a", "W1"] {
        assert!(text.parse::<SessionId>().is_err(), "{text}");
    }
}

#[test]
fn the_list_shows_the_build_and_the_active_window() -> TestResult {
    let fixture = DesktopFixture::new("session_list")?;
    let sessions = sessions(&fixture);
    let (w1, window) = sessions.open(SessionKind::Window, Game::Poe1);
    let (w2, _) = sessions.open(SessionKind::Window, Game::Poe1);
    let (s1, _) = sessions.open(SessionKind::Windowless, Game::Poe2);
    window.import_build(POE1_XML)?;

    sessions.set_window_focused(w1);
    sessions.set_window_focused(w2);
    let list = sessions.list();
    let focused: Vec<_> = list.iter().map(|entry| entry.focused).collect();
    assert_eq!(focused, [false, true, false]);
    let first = list.first().ok_or("missing entry")?;
    assert_eq!(first.class_name.as_deref(), Some("Marauder"));
    assert_eq!(first.level, Some(30));
    assert_eq!(first.revision, window.revision()?);
    let windowless = list.last().ok_or("missing entry")?;
    assert_eq!((windowless.id, windowless.game), (s1, Game::Poe2));

    assert!(sessions.list().iter().any(|entry| entry.focused));
    assert!(sessions.close(&w2));
    assert!(sessions.list().iter().all(|entry| !entry.focused));
    Ok(())
}

#[test]
fn only_a_window_session_sets_the_build_of_the_next_launch() -> TestResult {
    let fixture = DesktopFixture::new("windowless_last_build")?;
    let sessions = sessions(&fixture);
    let (_, window) = sessions.open(SessionKind::Window, Game::Poe1);
    window.import_build(POE1_XML)?;
    window.save_build("Alpha")?;
    let (_, windowless) = sessions.open(SessionKind::Windowless, Game::Poe1);
    windowless.import_build(POE1_XML)?;
    windowless.new_build(Game::Poe2)?;

    let (_, next) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(next.reopen_last_build(), None);
    assert_eq!(build_name(&next)?.as_deref(), Some("Alpha"));
    Ok(())
}

#[test]
fn the_receivers_get_each_open_close_and_build_change() -> TestResult {
    let fixture = DesktopFixture::new("session_changes")?;
    let sessions = sessions(&fixture);
    let changes = sessions.changes();
    let (w1, window) = sessions.open(SessionKind::Window, Game::Poe1);
    let (s1, _) = sessions.open(SessionKind::Windowless, Game::Poe1);
    assert_eq!(window.id(), w1);
    window.notify_change(ChangeSource::User);
    assert!(sessions.close(&s1));
    assert!(!sessions.close(&s1), "a closed session sends no change");

    let received: Vec<_> = std::iter::from_fn(|| changes.try_recv().ok()).collect();
    assert_eq!(
        received,
        [
            SessionChange::Opened(w1),
            SessionChange::Opened(s1),
            SessionChange::Build {
                id: w1,
                source: ChangeSource::User,
            },
            SessionChange::Closed(s1),
        ]
    );
    Ok(())
}
