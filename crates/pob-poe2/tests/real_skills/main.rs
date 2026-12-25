//! Calculations of `PoE` 2 skills with the exported game data of the workspace (`data/`). The tests
//! port the upstream `spec/System` tests of the skill rules.

mod abyssal_wasting;
mod ailments;
mod concoctions;
mod damage;
mod earthquake;
mod item_grants;
mod leech;
mod skill_functions;
mod traps;
mod triggers;
mod unarmed;

use std::fmt::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use pob_core::build_xml::BuildDocument;
use pob_core::{CalcPurpose, CalcRequest, Game};
use pob_data_gen::constants::{GameConstants, Poe2Constants};
use pob_data_gen::default_tree_version;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcResult, Poe2GameData, calculate_request};

/// The exported data of `PoE` 2.
struct RealData {
    tree: PassiveTreeData,
    data: GameDataBundle,
    constants: Poe2Constants,
    parser: pob_poe2::mod_parser::ModParser,
}

impl RealData {
    const fn game(&self) -> Poe2GameData<'_> {
        Poe2GameData {
            tree: &self.tree,
            data: &self.data,
            constants: &self.constants,
            parser: &self.parser,
            conquest_source: None,
        }
    }
}

/// The exported data, loaded once for each test process.
fn real_data() -> Result<&'static RealData, String> {
    static DATA: OnceLock<Result<RealData, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let tree = PassiveTreeData::from_path(&dir.join(format!(
            "tree-poe2-{}.json",
            default_tree_version(Game::Poe2)
        )))?;
        let data = GameDataBundle::from_path(&dir.join("game-data-poe2.json"))?;
        let GameConstants::Poe2(constants) =
            GameConstants::from_path(Game::Poe2, &dir.join("constants-poe2.json"))?
        else {
            return Err("constants-poe2.json has no PoE 2 constants".to_owned());
        };
        let trees = pob_fixtures::shipped_tree_names(Game::Poe2)?;
        let parser = pob_poe2::mod_parser::ModParser::new(
            &data,
            trees,
            pob_fixtures::cached_poe2_constants(),
        );
        Ok(RealData {
            tree,
            data,
            constants: *constants,
            parser,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A socket group of a [`Build`].
#[derive(Clone)]
struct Group {
    /// Gem names and levels, such as `("Cyclone", 20)`.
    gems: Vec<(&'static str, u32)>,
    /// The 1-based index of the main active skill of the group.
    main: usize,
    /// Full DPS includes the group.
    full_dps: bool,
    /// The number of instances of the first gem.
    count: u32,
    /// The 1-based stat set of the first gem.
    stat_set: Option<u32>,
    /// The quality of the first gem.
    quality: u32,
    /// The active stages of the first gem (`skillStageCount`).
    stages: Option<f64>,
}

impl Group {
    fn new(gems: &[(&'static str, u32)]) -> Self {
        Self {
            gems: gems.to_vec(),
            main: 1,
            full_dps: false,
            count: 1,
            stat_set: None,
            quality: 0,
            stages: None,
        }
    }

    const fn main(mut self, main: usize) -> Self {
        self.main = main;
        self
    }

    const fn in_full_dps(mut self, count: u32) -> Self {
        self.full_dps = true;
        self.count = count;
        self
    }

    const fn stat_set(mut self, stat_set: u32) -> Self {
        self.stat_set = Some(stat_set);
        self
    }

    const fn quality(mut self, quality: u32) -> Self {
        self.quality = quality;
        self
    }

    const fn stages(mut self, stages: f64) -> Self {
        self.stages = Some(stages);
        self
    }

    fn xml(&self, data: &GameDataBundle) -> Result<String, String> {
        let mut xml = format!(
            r#"<Skill mainActiveSkill="{}" enabled="true" includeInFullDPS="{}">"#,
            self.main, self.full_dps
        );
        for (index, (name, level)) in self.gems.iter().enumerate() {
            let (count, quality) = if index == 0 {
                (self.count, self.quality)
            } else {
                (1, 0)
            };
            let stages = self
                .stages
                .filter(|_| index == 0)
                .map_or_else(String::new, |stages| {
                    format!(r#" skillStageCount="{stages}""#)
                });
            let (gem_attr, skill_id, display_name) =
                if let Some(gem) = data.gems.iter().find(|gem| gem.name == *name) {
                    (
                        format!(r#" gemId="{}""#, gem.id),
                        gem.granted_effect_id.as_str(),
                        *name,
                    )
                } else if let Some(skill) = data.skills.iter().find(|s| s.id == *name) {
                    (String::new(), skill.id.as_str(), skill.name.as_str())
                } else {
                    return Err(format!("no gem or skill {name}"));
                };
            write!(
                xml,
                r#"<Gem nameSpec="{display_name}"{gem_attr} skillId="{skill_id}" level="{level}" quality="{quality}" count="{count}"{stages} enabled="true" enableGlobal1="true" enableGlobal2="true">"#,
            )
            .map_err(|err| err.to_string())?;
            if let Some(stat_set) = self.stat_set.filter(|_| index == 0) {
                write!(
                    xml,
                    r#"<StatSetIndex grantedEffect="{skill_id}" index="{stat_set}"/>"#,
                )
                .map_err(|err| err.to_string())?;
            }
            xml.push_str("</Gem>");
        }
        xml.push_str("</Skill>");
        Ok(xml)
    }
}

/// A level 1 Ranger (or chosen class) with items, socket groups, tree nodes, and configuration.
#[derive(Default)]
struct Build {
    /// Slot names and item texts, such as `("Weapon 1", "Rarity: NORMAL\nSimple Dagger")`.
    items: Vec<(&'static str, &'static str)>,
    groups: Vec<Group>,
    /// The 1-based index of the main socket group.
    main_group: usize,
    /// Passive tree node IDs to allocate.
    nodes: Vec<u32>,
    /// Class name, class ID, and ascendancy class ID.
    class: Option<(&'static str, u32, u32)>,
    /// The inputs of the configuration, as XML.
    config: String,
    /// The calculation of the Calcs tab, with breakdowns.
    calcs: bool,
}

impl Build {
    fn new(groups: &[Group]) -> Self {
        Self {
            groups: groups.to_vec(),
            main_group: 1,
            ..Self::default()
        }
    }

    fn items(mut self, items: &[(&'static str, &'static str)]) -> Self {
        self.items = items.to_vec();
        self
    }

    const fn main_group(mut self, main_group: usize) -> Self {
        self.main_group = main_group;
        self
    }

    fn nodes(mut self, nodes: &[u32]) -> Self {
        self.nodes = nodes.to_vec();
        self
    }

    const fn class(mut self, name: &'static str, class_id: u32, ascend_class_id: u32) -> Self {
        self.class = Some((name, class_id, ascend_class_id));
        self
    }

    /// Adds a configuration input such as `<Input name="monsterPower" number="10"/>`.
    fn config(mut self, input: &str) -> Self {
        self.config.push_str(input);
        self
    }

    /// Adds custom modifiers, one for each line.
    fn custom_mods(self, lines: &[&str]) -> Self {
        let text = lines.join("&#10;");
        self.config(&format!(r#"<Input name="customMods" string="{text}"/>"#))
    }

    /// Calculates with the breakdowns of the Calcs tab.
    const fn calcs(mut self) -> Self {
        self.calcs = true;
        self
    }

    fn document(&self) -> Result<BuildDocument, String> {
        let real = real_data()?;
        let mut items = String::new();
        let mut slots = String::new();
        for (index, (slot, text)) in self.items.iter().enumerate() {
            let id = index + 1;
            write!(items, r#"<Item id="{id}">{text}</Item>"#).map_err(|err| err.to_string())?;
            write!(slots, r#"<Slot name="{slot}" itemId="{id}"/>"#)
                .map_err(|err| err.to_string())?;
        }
        let groups = self
            .groups
            .iter()
            .map(|group| group.xml(&real.data))
            .collect::<Result<String, _>>()?;
        let (class_name, class_id, ascend_id) = self.class.unwrap_or(("Ranger", 1, 0));
        let nodes = self
            .nodes
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="{class_name}" mainSocketGroup="{}"/>
            <Tree activeSpec="1"><Spec classId="{class_id}" ascendClassId="{ascend_id}" nodes="{nodes}"/></Tree>
            <Items activeItemSet="1">{items}<ItemSet id="1">{slots}</ItemSet></Items>
            <Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills>
            <Config activeConfigSet="1"><ConfigSet id="1">{}</ConfigSet></Config></PathOfBuilding2>"#,
            self.main_group, self.config
        );
        BuildDocument::parse(&xml).map_err(|err| err.to_string())
    }

    fn calculate(&self) -> Result<CalcResult, String> {
        let doc = self.document()?;
        let game = real_data()?.game();
        let request = CalcRequest {
            purpose: if self.calcs {
                CalcPurpose::Calcs
            } else {
                CalcPurpose::default()
            },
            ..CalcRequest::default()
        };
        calculate_request(&doc, &game, &request).map_err(|e| e.to_string())
    }
}

/// Checks that `actual` is `expected`, up to the rounding of a different order of operations.
fn near(actual: f64, expected: f64) -> Result<(), String> {
    if (actual - expected).abs() <= expected.abs() * 1e-9 {
        Ok(())
    } else {
        Err(format!("expected {expected}, got {actual}"))
    }
}

/// The output `name` of `result`.
fn num(result: &CalcResult, name: &str) -> Result<f64, String> {
    result
        .output
        .number(name)
        .ok_or_else(|| format!("no output {name}"))
}

/// The stat `key` of the 1-based stat set `set` of the skill `id`: its constant value, or its value
/// at `level`.
fn skill_stat(id: &str, set: usize, key: &str, level: u32) -> Result<f64, String> {
    let stat_set = real_data()?
        .data
        .skills
        .iter()
        .find(|skill| skill.id == id)
        .and_then(|skill| skill.stat_sets.get(set - 1))
        .ok_or_else(|| format!("no stat set {set} of {id}"))?;
    if let Some(constant) = stat_set.constant_stats.iter().find(|stat| stat.key == key) {
        return Ok(constant.value);
    }
    let index = stat_set
        .stat_keys
        .iter()
        .position(|stat| stat == key)
        .ok_or_else(|| format!("no stat {key} of {id}"))?;
    stat_set
        .levels
        .iter()
        .find(|row| row.level == level)
        .and_then(|row| row.values.get(index).copied())
        .ok_or_else(|| format!("no level {level} of {id}"))
}
