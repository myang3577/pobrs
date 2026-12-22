//! The class and ascendancy drop-downs list the classes of the tree of the active spec.

use gpui::{AppContext, Context, Entity, IntoElement, Render, TestAppContext, Window, div};
use pob_build::ClassPick;
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_fixtures::{DesktopFixture, desktop_game_data};
use pob_session::settings::bundled_data::development_data_dir;
use pob_session::{BuildView, SessionKind, Sessions};

use super::ClassSelects;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Host {
    selects: ClassSelects,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A new `PoE` 2 build on the committed tree `1_0`.
fn poe2_build() -> Result<BuildView, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("header_class_selects")?;
    let tree = PassiveTreeData::from_path(&development_data_dir().join("tree-poe2-1_0.json"))?;
    let data = fixture.write_game_data_with_tree("data", &tree, &desktop_game_data(Game::Poe2)?)?;
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data));
    let session = sessions.open(SessionKind::Window, Game::Poe2).1;
    Ok(session.new_build(Game::Poe2)?)
}

fn names(values: &[(u32, String)]) -> Vec<String> {
    values.iter().map(|(_, name)| name.clone()).collect()
}

/// The entry names of both drop-downs and their selected labels.
fn shown(host: &Entity<Host>, cx: &mut TestAppContext) -> [(Vec<String>, Option<String>); 2] {
    host.read_with(cx, |host, cx| {
        let selects = &host.selects;
        let selected =
            |select: &Entity<rubigo::Select>| select.read(cx).selected_label().map(str::to_owned);
        [
            (
                names(&selects.class_values),
                selected(&selects.class_select),
            ),
            (
                names(&selects.ascendancy_values),
                selected(&selects.ascendancy_select),
            ),
        ]
    })
}

#[gpui::test]
fn the_class_select_lists_the_classes_of_the_tree(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        cx.update(rubigo::init)?;
        let mut build = poe2_build()?;
        let host = cx.new(|cx| Host {
            selects: ClassSelects::new(cx, |_, _, _| {}, |_, _, _| {}, |_, _, _| {}),
        });
        host.update(cx, |host, cx| host.selects.sync(&build, &[], cx));
        let [(classes, _), _] = shown(&host, cx);
        assert!(classes.iter().any(|name| name == "Shadow"), "{classes:?}");
        assert!(classes.iter().any(|name| name == "Duelist"), "{classes:?}");

        build.class = Some(ClassPick {
            class_id: 4,
            ascend_class_id: 2,
        });
        host.update(cx, |host, cx| host.selects.sync(&build, &[], cx));
        let [(_, class), (ascendancies, ascendancy)] = shown(&host, cx);
        assert_eq!(class.as_deref(), Some("Shadow"));
        assert_eq!(ascendancies, ["None", "Assassin", "Infiltrator"]);
        assert_eq!(ascendancy.as_deref(), Some("Infiltrator"));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
