//! `list_sessions`, `open_session`, and `close_session`.

use pob_core::Game;
use pob_session::{ChangeSource, SessionChange, SessionKind};

use super::{Fixture, POE1_XML, TestResult};
use crate::tools::sessions::BuildSource;
use crate::tools::{GameName, ToolError};

#[test]
fn the_list_shows_each_session_and_its_build() -> TestResult {
    let fixture = Fixture::new("mcp_list")?;
    let window = fixture.open_window_build()?;
    let (s1, _) = fixture.sessions.open(SessionKind::Windowless, Game::Poe2);
    fixture.sessions.set_window_focused(window.parse()?);

    let list = fixture.tools.list_sessions().sessions;
    let ids: Vec<_> = list.iter().map(|entry| entry.session.as_str()).collect();
    assert_eq!(ids, ["w1", s1.to_string().as_str()]);
    let w1 = &list[0];
    assert!(w1.has_window && w1.focused && !w1.unsaved_changes);
    assert_eq!(w1.game, GameName::Poe1);
    assert_eq!(w1.class.as_deref(), Some("Marauder"));
    assert_eq!(w1.ascendancy.as_deref(), Some("Juggernaut"));
    assert_eq!(w1.level, Some(30));
    let s1 = &list[1];
    assert!(!s1.has_window && !s1.focused);
    assert_eq!(s1.game, GameName::Poe2);
    Ok(())
}

#[test]
fn a_session_opens_from_a_code_xml_a_saved_build_or_a_new_build() -> TestResult {
    let fixture = Fixture::new("mcp_open")?;
    let window = fixture.open_window_build()?;
    let code = fixture.tools.export_build(&window)?.data.share_code;
    let session = fixture
        .sessions
        .get(&window.parse()?)
        .ok_or("missing session")?;
    session.library().create_saved_folder("Folder")?;
    session.save_build("Folder/Saved")?;

    let sources = [
        BuildSource::Code(code),
        BuildSource::Xml(POE1_XML.to_owned()),
        BuildSource::SavedBuild("Folder/Saved".to_owned()),
    ];
    for (source, id) in sources.iter().zip(["s1", "s2", "s3"]) {
        let opened = fixture.tools.open_session(source)?;
        assert_eq!(opened.session, id);
        assert!(!opened.has_window);
        assert_eq!(opened.class.as_deref(), Some("Marauder"), "{source:?}");
    }
    let saved = fixture.tools.list_sessions().sessions;
    assert_eq!(saved[3].build_name.as_deref(), Some("Folder/Saved"));

    let new = fixture
        .tools
        .open_session(&BuildSource::New(GameName::Poe2))?;
    assert_eq!((new.session.as_str(), new.game), ("s4", GameName::Poe2));
    assert!(!new.unsaved_changes);
    Ok(())
}

#[test]
fn an_opened_build_is_a_change_of_the_new_session() -> TestResult {
    let fixture = Fixture::new("mcp_open_change")?;
    let changes = fixture.sessions.changes();
    let opened = fixture
        .tools
        .open_session(&BuildSource::Xml(POE1_XML.to_owned()))?;
    let id = opened.session.parse()?;
    assert_eq!(changes.try_recv()?, SessionChange::Opened(id));
    assert_eq!(
        changes.try_recv()?,
        SessionChange::Build {
            id,
            source: ChangeSource::Agent {
                label: "open_session".to_owned(),
                changes: Vec::new(),
            },
        }
    );

    fixture
        .tools
        .open_session(&BuildSource::New(GameName::Poe2))?;
    assert!(matches!(changes.try_recv()?, SessionChange::Opened(_)));
    assert!(
        changes.try_recv().is_err(),
        "a new build is the build of the opened session"
    );
    Ok(())
}

#[test]
fn a_session_does_not_open_from_a_link_or_a_wrong_input() -> TestResult {
    let fixture = Fixture::new("mcp_open_errors")?;
    let sources = [
        BuildSource::Code("https://pobb.in/abc".to_owned()),
        BuildSource::Code(POE1_XML.to_owned()),
        BuildSource::Xml("not a build".to_owned()),
        BuildSource::SavedBuild("Missing".to_owned()),
        BuildSource::SavedBuild("../outside".to_owned()),
    ];
    for source in &sources {
        assert!(fixture.tools.open_session(source).is_err(), "{source:?}");
    }
    let link = fixture
        .tools
        .open_session(&sources[0])
        .err()
        .ok_or("the link opened")?;
    assert!(
        link.to_string()
            .contains("URLs aren't fetched automatically"),
        "{link}"
    );
    assert!(
        fixture.tools.list_sessions().sessions.is_empty(),
        "a session that does not open is closed"
    );
    Ok(())
}

#[test]
fn only_a_session_without_a_window_closes() -> TestResult {
    let fixture = Fixture::new("mcp_close")?;
    let window = fixture.open_window_build()?;
    let opened = fixture
        .tools
        .open_session(&BuildSource::New(GameName::Poe1))?;

    let error = fixture.tools.close_session(&window).err().ok_or("closed")?;
    assert!(matches!(error, ToolError::Invalid(_)), "{error}");
    assert_eq!(
        fixture.tools.close_session(&opened.session)?.session,
        opened.session
    );
    assert!(matches!(
        fixture.tools.close_session(&opened.session),
        Err(ToolError::UnknownSession(_))
    ));
    assert!(matches!(
        fixture.tools.close_session("window 1"),
        Err(ToolError::SessionId(_))
    ));
    let ids: Vec<_> = fixture
        .tools
        .list_sessions()
        .sessions
        .into_iter()
        .map(|entry| entry.session)
        .collect();
    assert_eq!(ids, [window]);
    Ok(())
}
