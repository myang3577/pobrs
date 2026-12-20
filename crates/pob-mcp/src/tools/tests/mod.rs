//! Tests of the tools on fixture builds and fixture game data.

mod analysis;
mod edits;
mod number_format;
mod reads;
mod search;
mod sessions;

use std::path::PathBuf;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{SessionKind, Sessions};
use serde_json::{Value, json};

use pob_format::NumberLocale;

use super::{NumberFormat, Tools};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A `PoE` 1 build with an allocated notable, a skill group, a ring, and two config options.
const POE1_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    ascendClassName=\"Juggernaut\" mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" \
    slot=\"Weapon 1\" label=\"Main\"><Gem nameSpec=\"Cleave\" level=\"20\" \
    quality=\"5\" enabled=\"true\" count=\"1\"/></Skill></SkillSet></Skills>\
    <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nDoom Bite\nSteel Ring\n\
    +10 to Strength</Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/>\
    </ItemSet></Items>\
    <Config><Input name=\"enemyIsBoss\" string=\"Pinnacle\"/>\
    <Input name=\"usePowerCharges\" boolean=\"true\"/></Config></PathOfBuilding>";

/// Sessions over a temporary build library and their tools.
struct Fixture {
    files: DesktopFixture,
    sessions: Sessions,
    tools: Tools,
}

impl Fixture {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_locale(label, &NumberLocale::default())
    }

    /// Sessions whose number text uses `locale`.
    fn with_locale(label: &str, locale: &NumberLocale) -> Result<Self, Box<dyn std::error::Error>> {
        let files = DesktopFixture::new(label)?;
        let root = files.root();
        let sessions = Sessions::new(root, pob_session::assets::AssetStore::default());
        let tools = Tools::new(sessions.clone(), NumberFormat::from(locale));
        Ok(Self {
            files,
            sessions,
            tools,
        })
    }

    /// Loads the fixture game data of `PoE` 1 with the extra tables `tables`.
    fn load_poe1_data(&self, tables: Value) -> TestResult {
        let dir = self.write_poe1_data(tables)?;
        self.sessions.load_game_data(&Ok(dir));
        Ok(())
    }

    fn write_poe1_data(&self, tables: Value) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let mut data = serde_json::to_value(pob_fixtures::desktop_game_data(Game::Poe1)?)?;
        if let (Some(data), Value::Object(tables)) = (data.as_object_mut(), tables) {
            data.extend(tables);
        }
        let data = serde_json::from_value(pob_fixtures::complete_game_data(data))?;
        let tree = pob_fixtures::desktop_tree(Game::Poe1)?;
        self.files.write_game_data_with_tree("data", &tree, &data)
    }

    /// Opens a window session with [`POE1_XML`] and returns its ID.
    fn open_window_build(&self) -> Result<String, Box<dyn std::error::Error>> {
        let (id, session) = self.sessions.open(SessionKind::Window, Game::Poe1);
        session.import_build(POE1_XML)?;
        Ok(id.to_string())
    }
}

/// No extra game data tables.
fn no_tables() -> Value {
    json!({})
}
