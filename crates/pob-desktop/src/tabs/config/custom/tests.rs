//! The send of the groups to their config set.

use pob_build::CustomModifierInput;
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{BuildSession, SessionKind, Sessions};

use super::{GroupsSend, send_groups};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TWO_SETS_XML: &str = r#"<PathOfBuilding><Build level="90" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree><Config activeConfigSet="1"><ConfigSet id="1"><CustomModifierBlock title="One" enabled="true">+10 to Strength</CustomModifierBlock></ConfigSet><ConfigSet id="2" title="Other"><CustomModifierBlock title="Two" enabled="true">+10 to Dexterity</CustomModifierBlock></ConfigSet></Config></PathOfBuilding>"#;

fn group(title: &str, text: &str) -> CustomModifierInput {
    CustomModifierInput {
        title: title.to_owned(),
        enabled: true,
        text: text.to_owned(),
    }
}

fn titles(session: &BuildSession) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let view = session.build_view()?.ok_or("no build")?;
    Ok(view
        .custom_mod_blocks
        .into_iter()
        .map(|b| b.title)
        .collect())
}

#[test]
fn a_send_for_another_config_set_changes_nothing() -> TestResult {
    let fixture = DesktopFixture::new("config_custom_send")?;
    let session = Sessions::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    )
    .open(SessionKind::Window, Game::Poe1)
    .1;
    session.import_build(TWO_SETS_XML)?;
    session.set_active_config_set(2)?;

    let stale = GroupsSend {
        config_set: 1,
        groups: vec![group("One", "+10 to Strength x")],
    };
    send_groups(&session, stale)?;
    assert_eq!(titles(&session)?, ["Two"]);

    let current = GroupsSend {
        config_set: 2,
        groups: vec![group("Two", "+10 to Dexterity"), group("Three", "")],
    };
    send_groups(&session, current)?;
    assert_eq!(titles(&session)?, ["Two", "Three"]);
    session.set_active_config_set(1)?;
    assert_eq!(titles(&session)?, ["One"]);
    Ok(())
}
