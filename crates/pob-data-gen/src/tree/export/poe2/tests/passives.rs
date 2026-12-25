//! Synthetic `PassiveSkills` rows for the `PoE` 2 tree exporter unit tests.

use pob_game_files::{ColumnType, DatColumn, Value};

use crate::extract::tables::test_dat_col as col;

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "test builder mirrors PassiveSkills boolean columns"
)]
struct PassiveSpec<'a> {
    id: &'a str,
    node_id: u32,
    name: &'a str,
    icon: &'a str,
    stats: Vec<usize>,
    stat1: i32,
    class_starts: Vec<usize>,
    notable: bool,
    ascendancy: Option<usize>,
    ascendancy_start: bool,
    free_allocate: bool,
    apply_to_armour: bool,
    only_weapon_set: bool,
    quest_flag: Option<usize>,
    hide_connection: bool,
    passive_points_granted: i32,
    variant_type: Option<usize>,
    constraint_nodes: Vec<usize>,
    duelist_multi_choice2: bool,
}

impl PassiveSpec<'_> {
    fn to_row(&self) -> Vec<Value> {
        vec![
            Value::String(self.id.to_owned()),
            Value::String(self.icon.to_owned()),
            Value::List(self.stats.iter().map(|&k| Value::Key(Some(k))).collect()),
            Value::Int(self.stat1),
            Value::UInt(self.node_id),
            Value::String(self.name.to_owned()),
            Value::List(
                self.class_starts
                    .iter()
                    .map(|&k| Value::Key(Some(k)))
                    .collect(),
            ),
            Value::Bool(false),
            Value::Bool(self.notable),
            Value::String(String::new()),
            Value::Bool(false),
            Value::Bool(false),
            Value::Key(self.ascendancy),
            Value::Bool(self.ascendancy_start),
            Value::Int(self.passive_points_granted),
            Value::Bool(false),
            Value::Bool(false),
            Value::Key(None),
            Value::Bool(false),
            Value::Key(None),
            Value::Int(0),
            Value::Bool(self.free_allocate),
            Value::Bool(self.apply_to_armour),
            Value::List(
                self.constraint_nodes
                    .iter()
                    .map(|&k| Value::Key(Some(k)))
                    .collect(),
            ),
            Value::Key(None),
            Value::Key(None),
            Value::Key(self.variant_type),
            Value::Bool(self.hide_connection),
            Value::Bool(self.duelist_multi_choice2),
            Value::Bool(self.only_weapon_set),
            Value::Key(self.quest_flag),
        ]
    }
}

pub(super) fn passive_columns() -> Vec<DatColumn> {
    vec![
        col("Id", ColumnType::String, false),
        col("Icon", ColumnType::String, false),
        col("Stats", ColumnType::Key, true),
        col("Stat1", ColumnType::Int, false),
        col("PassiveSkillNodeId", ColumnType::UInt16, false),
        col("Name", ColumnType::String, false),
        col("ClassStart", ColumnType::Key, true),
        col("Keystone", ColumnType::Bool, false),
        col("Notable", ColumnType::Bool, false),
        col("FlavourText", ColumnType::String, false),
        col("IsOnlyImage", ColumnType::Bool, false),
        col("JewelSocket", ColumnType::Bool, false),
        col("Ascendancy", ColumnType::Key, false),
        col("AscendancyStart", ColumnType::Bool, false),
        col("PassivePointsGranted", ColumnType::Int, false),
        col("MultipleChoice", ColumnType::Bool, false),
        col("MultipleChoiceOption", ColumnType::Bool, false),
        col("MasteryGroup", ColumnType::Key, false),
        col("Attribute", ColumnType::Bool, false),
        col("GrantedSkill", ColumnType::Key, false),
        col("WeaponPointsGranted", ColumnType::Int, false),
        col("FreeAllocate", ColumnType::Bool, false),
        col("ApplyToArmour?", ColumnType::Bool, false),
        col("ConstraintNode", ColumnType::ShortKey, true),
        col("AscendancyUnlock", ColumnType::Key, false),
        col("FrameArt", ColumnType::Key, false),
        col("VariantType", ColumnType::Key, false),
        col("DuelistMultiChoice", ColumnType::Bool, false),
        col("DuelistMultiChoice2", ColumnType::Bool, false),
        col("onlyWeaponSet", ColumnType::Bool, false),
        col("QuestFlag", ColumnType::Key, false),
    ]
}

fn main_and_quest_passives() -> Vec<Vec<Value>> {
    vec![
        PassiveSpec {
            id: "start_dex_int",
            node_id: 100,
            name: "Start",
            class_starts: vec![0, 1],
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "notable_switch",
            node_id: 200,
            name: "Base Notable",
            icon: "Art/Base.dds",
            stats: vec![0],
            stat1: 10,
            notable: true,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "quest_life",
            node_id: 300,
            name: "Candlemass' Essence",
            stats: vec![0],
            stat1: 20,
            free_allocate: true,
            ..PassiveSpec::default()
        }
        .to_row(),
    ]
}

fn ascendancy_and_override_passives() -> Vec<Vec<Value>> {
    vec![
        PassiveSpec {
            id: "asc_start",
            node_id: 400,
            name: "Master of the Elements",
            ascendancy: Some(0),
            ascendancy_start: true,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "lessons_in_war",
            node_id: 635,
            name: "Lessons in War",
            notable: true,
            ascendancy: Some(0),
            variant_type: Some(0),
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "variant_redblade",
            node_id: 501,
            name: "Redblade",
            icon: "Art/Redblade.dds",
            stats: vec![0],
            stat1: 30,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "AscendancyDuelist1BlankNotable1",
            node_id: 402,
            name: "Blank Notable",
            notable: true,
            ascendancy: Some(0),
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "warband_notable",
            node_id: 403,
            name: "Warband Notable",
            notable: true,
            ascendancy: Some(0),
            constraint_nodes: vec![5],
            duelist_multi_choice2: true,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "weapon_mastery_malice",
            node_id: 404,
            name: "Weapon Mastery: Malice",
            notable: true,
            ascendancy: Some(0),
            free_allocate: true,
            apply_to_armour: true,
            only_weapon_set: true,
            quest_flag: Some(0),
            hide_connection: true,
            passive_points_granted: 1,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "shadow_override",
            node_id: 601,
            name: "Shadow Edge",
            stats: vec![0],
            stat1: 15,
            ..PassiveSpec::default()
        }
        .to_row(),
        PassiveSpec {
            id: "monk_override",
            node_id: 602,
            name: "Monk Focus",
            stats: vec![0],
            stat1: 25,
            ..PassiveSpec::default()
        }
        .to_row(),
    ]
}

pub(super) fn sample_passives() -> Vec<Vec<Value>> {
    let mut rows = main_and_quest_passives();
    rows.extend(ascendancy_and_override_passives());
    rows
}
