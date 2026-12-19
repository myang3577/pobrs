//! The send of the groups to their config set.

use pob_build::CustomModifierInput;
use pob_fixtures::DesktopFixture;
use pob_workbench::Workbench;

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

fn titles(workbench: &Workbench) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let view = workbench.build_view()?.ok_or("no build")?;
    Ok(view
        .custom_mod_blocks
        .into_iter()
        .map(|b| b.title)
        .collect())
}

#[test]
fn a_send_for_another_config_set_changes_nothing() -> TestResult {
    let fixture = DesktopFixture::new("config_custom_send")?;
    let workbench = Workbench::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    );
    workbench.import_build(TWO_SETS_XML)?;
    workbench.set_active_config_set(2)?;

    let stale = GroupsSend {
        config_set: 1,
        groups: vec![group("One", "+10 to Strength x")],
    };
    send_groups(&workbench, stale)?;
    assert_eq!(titles(&workbench)?, ["Two"]);

    let current = GroupsSend {
        config_set: 2,
        groups: vec![group("Two", "+10 to Dexterity"), group("Three", "")],
    };
    send_groups(&workbench, current)?;
    assert_eq!(titles(&workbench)?, ["Two", "Three"]);
    workbench.set_active_config_set(1)?;
    assert_eq!(titles(&workbench)?, ["One"]);
    Ok(())
}
