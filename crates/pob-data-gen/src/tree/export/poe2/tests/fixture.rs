//! Synthetic `PoE` 2 game-file install fixture for testing the passive tree exporter.

use pob_game_files::{
    ColumnType, DatColumn, GameFiles, GraphConnection, GraphGroup, GraphNode, SpecSchema, Value,
    testing,
};

use super::super::build_from_files;
use super::passives::{passive_columns, sample_passives};
use crate::extract::tables::{encode_utf16_le as encode_utf16_le_shared, test_dat_col as col};
use crate::tree::PassiveTreeData;

pub(super) fn encode_utf16_le(text: &str) -> Vec<u8> {
    encode_utf16_le_shared(text)
}

fn encode_psg(version: u8, roots: &[u64], groups: &[GraphGroup]) -> Vec<u8> {
    let mut out = vec![version, 0, 0];
    out.extend_from_slice(&u32::try_from(roots.len()).unwrap_or(0).to_le_bytes());
    for &root in roots {
        out.extend_from_slice(&root.to_le_bytes());
    }
    out.extend_from_slice(&u32::try_from(groups.len()).unwrap_or(0).to_le_bytes());
    for group in groups {
        out.extend_from_slice(&group.x.to_le_bytes());
        out.extend_from_slice(&group.y.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.push(u8::from(group.is_proxy));
        out.extend_from_slice(&u32::try_from(group.nodes.len()).unwrap_or(0).to_le_bytes());
        for passive in &group.nodes {
            out.extend_from_slice(&passive.id.to_le_bytes());
            out.extend_from_slice(&passive.orbit.to_le_bytes());
            out.extend_from_slice(&passive.orbit_index.to_le_bytes());
            out.extend_from_slice(
                &u32::try_from(passive.connections.len())
                    .unwrap_or(0)
                    .to_le_bytes(),
            );
            for conn in &passive.connections {
                out.extend_from_slice(&conn.to.to_le_bytes());
                out.extend_from_slice(&conn.orbit.to_le_bytes());
            }
        }
    }
    out
}

fn sample_psg() -> Vec<u8> {
    let passive = |id, orbit, orbit_index, connections| GraphNode {
        id,
        orbit,
        orbit_index,
        connections,
    };
    let conn = |to, orbit| GraphConnection { to, orbit };
    encode_psg(
        3,
        &[100],
        &[
            GraphGroup {
                x: 100.0,
                y: 0.0,
                is_proxy: false,
                nodes: vec![
                    passive(100, 0, 0, vec![conn(200, 0), conn(9999, 0)]),
                    passive(200, 1, 0, vec![]),
                ],
            },
            GraphGroup {
                x: 500.0,
                y: 0.0,
                is_proxy: false,
                nodes: vec![passive(300, 0, 0, vec![])],
            },
            GraphGroup {
                x: 200.0,
                y: 200.0,
                is_proxy: false,
                nodes: vec![
                    passive(400, 0, 0, vec![conn(635, 0)]),
                    passive(635, 1, 0, vec![conn(402, 0), conn(403, -2), conn(404, 0)]),
                    passive(402, 1, 1, vec![]),
                    passive(403, 1, 2, vec![]),
                    passive(404, 1, 3, vec![]),
                ],
            },
        ],
    )
}

type SyntheticTable = (&'static str, Vec<DatColumn>, Vec<u8>);

fn table(
    name: &'static str,
    cols: Vec<DatColumn>,
    rows: &[Vec<Value>],
) -> Result<SyntheticTable, String> {
    let bytes = testing::datc64(&cols, rows)?;
    Ok((name, cols, bytes))
}

fn core_tables() -> Result<Vec<SyntheticTable>, String> {
    Ok(vec![
        table(
            "PassiveSkillTrees",
            vec![
                col("Id", ColumnType::String, false),
                col("PassiveSkillGraph", ColumnType::String, false),
            ],
            &[vec![
                Value::String("Default".to_owned()),
                Value::String("Metadata/PassiveSkillGraph".to_owned()),
            ]],
        )?,
        table("PassiveSkills", passive_columns(), &sample_passives())?,
        table(
            "Characters",
            vec![
                col("Name", ColumnType::String, false),
                col("IntegerId", ColumnType::Int, false),
                col("BaseStrength", ColumnType::Int, false),
                col("BaseDexterity", ColumnType::Int, false),
                col("BaseIntelligence", ColumnType::Int, false),
            ],
            &[
                vec![
                    Value::String("Shadow".to_owned()),
                    Value::Int(4),
                    Value::Int(7),
                    Value::Int(11),
                    Value::Int(11),
                ],
                vec![
                    Value::String("Monk".to_owned()),
                    Value::Int(10),
                    Value::Int(7),
                    Value::Int(11),
                    Value::Int(11),
                ],
            ],
        )?,
        table(
            "Ascendancy",
            vec![
                col("Id", ColumnType::String, false),
                col("Class", ColumnType::Key, false),
                col("Name", ColumnType::String, false),
                col("distanceTree", ColumnType::Int, false),
                col("isDisabled", ColumnType::Bool, false),
                col("Replace", ColumnType::ShortKey, false),
                col("UIArt", ColumnType::Key, false),
                col("FlavourRect", ColumnType::String, false),
                col("FlavourColour", ColumnType::String, false),
                col("Flavour", ColumnType::String, false),
            ],
            &[
                vec![
                    Value::String("Monk1".to_owned()),
                    Value::Key(Some(1)),
                    Value::String("Invoker".to_owned()),
                    Value::Int(1332),
                    Value::Bool(false),
                    Value::Key(None),
                    Value::Key(None),
                    Value::String("-50, -600, 1000, 500".to_owned()),
                    Value::String("206,205,255".to_owned()),
                    Value::String("Seek the storm.\r\nBe the storm.".to_owned()),
                ],
                vec![
                    Value::String("Shadow1".to_owned()),
                    Value::Key(Some(0)),
                    Value::String("Assassin".to_owned()),
                    Value::Int(1332),
                    Value::Bool(false),
                    Value::Key(None),
                    Value::Key(None),
                    Value::String(String::new()),
                    Value::String(String::new()),
                    Value::String(String::new()),
                ],
            ],
        )?,
    ])
}

fn override_and_art_tables() -> Result<Vec<SyntheticTable>, String> {
    Ok(vec![
        table(
            "PassiveSkillQuestStaticRewards",
            vec![
                col("PassiveSkill", ColumnType::Key, false),
                col("Icon", ColumnType::String, false),
            ],
            &[vec![
                Value::Key(Some(2)),
                Value::String("Art/BonusIcon".to_owned()),
            ]],
        )?,
        table(
            "PassiveSkillTreeNodeFrameArt",
            vec![
                col("Id", ColumnType::String, false),
                col("Normal", ColumnType::String, false),
                col("CanAllocate", ColumnType::String, false),
                col("Active", ColumnType::String, false),
            ],
            &[vec![
                Value::String("Bonus".to_owned()),
                Value::String("Art/BonusNormal".to_owned()),
                Value::String("Art/BonusCan".to_owned()),
                Value::String("Art/BonusActive".to_owned()),
            ]],
        )?,
        table(
            "PassiveSkillTreeUIArt",
            vec![col("JewelFrame", ColumnType::Key, false)],
            &[],
        )?,
        table(
            "PassiveSkillVariants",
            vec![
                col("Type", ColumnType::Key, false),
                col("Variant", ColumnType::Key, false),
            ],
            &[vec![Value::Key(Some(0)), Value::Key(Some(5))]],
        )?,
        table(
            "ClassPassiveSkillOverrides",
            vec![
                col("Character", ColumnType::Key, false),
                col("OriginalNode", ColumnType::Key, false),
                col("SwitchedNode", ColumnType::Key, false),
            ],
            &[
                vec![
                    Value::Key(Some(0)),
                    Value::Key(Some(1)),
                    Value::Key(Some(9)),
                ],
                vec![
                    Value::Key(Some(1)),
                    Value::Key(Some(1)),
                    Value::Key(Some(10)),
                ],
            ],
        )?,
        table(
            "AscendancyPassiveSkillOverrides",
            vec![
                col("OriginalNode", ColumnType::Key, false),
                col("SwitchedNode", ColumnType::Key, false),
            ],
            &[],
        )?,
    ])
}

fn recipe_and_stat_tables() -> Result<Vec<SyntheticTable>, String> {
    Ok(vec![
        table(
            "BlightCraftingResults",
            vec![col("PassiveSkillsKey", ColumnType::Key, false)],
            &[vec![Value::Key(Some(1))]],
        )?,
        table(
            "BlightCraftingRecipes",
            vec![
                col("BlightCraftingResultsKey", ColumnType::Key, false),
                col("Recipe", ColumnType::Key, true),
            ],
            &[vec![
                Value::Key(Some(0)),
                Value::List(vec![Value::Key(Some(0)), Value::Key(Some(1))]),
            ]],
        )?,
        table(
            "BlightCraftingItems",
            vec![col("NameShort", ColumnType::String, false)],
            &[
                vec![Value::String("Paranoia".to_owned())],
                vec![Value::String("Greed".to_owned())],
            ],
        )?,
        table(
            "PassiveSkillMasteryGroups",
            vec![col("MasteryArt", ColumnType::Key, false)],
            &[],
        )?,
        table(
            "PassiveSkillTreeMasteryArt",
            vec![col("Effect", ColumnType::String, false)],
            &[],
        )?,
        table(
            "SkillGems",
            vec![
                col("BaseItemType", ColumnType::Key, false),
                col("GemEffects", ColumnType::Key, true),
            ],
            &[],
        )?,
        table(
            "BaseItemTypes",
            vec![col("Name", ColumnType::String, false)],
            &[],
        )?,
        table(
            "Stats",
            vec![col("Id", ColumnType::String, false)],
            &[vec![Value::String("base_maximum_life".to_owned())]],
        )?,
    ])
}

pub(super) fn build_synthetic_tree() -> Result<PassiveTreeData, String> {
    let mut tables_data = core_tables()?;
    tables_data.extend(override_and_art_tables()?);
    tables_data.extend(recipe_and_stat_tables()?);

    let schema_refs: Vec<(&str, &[DatColumn])> = tables_data
        .iter()
        .map(|(name, cols, _)| (*name, cols.as_slice()))
        .collect();
    let schema = SpecSchema::from_tables(&schema_refs);

    let csd = "description\n\t1 base_maximum_life\n\t1\n\t\t# \"+{0} to maximum Life\"\n";
    let ui_images = "\"Art/BonusIcon\" \"Art/Textures/BonusIcon.dds\" 0 0 1 1\n\
                     \"Art/BonusNormal\" \"Art/Textures/BonusNormal.dds\" 0 0 1 1\n\
                     \"Art/BonusActive\" \"Art/Textures/BonusActive.dds\" 0 0 1 1\n\
                     \"Art/BonusCan\" \"Art/Textures/BonusCan.dds\" 0 0 1 1\n";

    let mut owned_files: Vec<(String, Vec<u8>)> = tables_data
        .into_iter()
        .map(|(name, _, bytes)| (format!("Data/Balance/{name}.datc64"), bytes))
        .collect();
    owned_files.push(("Metadata/PassiveSkillGraph.psg".to_owned(), sample_psg()));
    owned_files.push((
        "Data/StatDescriptions/passive_skill_stat_descriptions.csd".to_owned(),
        encode_utf16_le(csd),
    ));
    owned_files.push(("Art/UIImages1.txt".to_owned(), encode_utf16_le(ui_images)));

    let dir = testing::temp_dir("poe2-tree-export").map_err(|err| err.to_string())?;
    let file_refs: Vec<(&str, &[u8])> = owned_files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    testing::write_install(&dir, testing::Layout::Folder, &file_refs)
        .map_err(|err| err.to_string())?;
    let files = GameFiles::open(&dir).map_err(|err| err.to_string())?;
    let result = build_from_files("1_0", "test", &files, &schema);
    let _ = std::fs::remove_dir_all(&dir);
    result
}
