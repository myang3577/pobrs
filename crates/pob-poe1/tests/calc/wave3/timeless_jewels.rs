//! Timeless jewel conquests (`PassiveSpec.lua`), with tiny lookup tables written to a temporary
//! directory.

use std::fs;
use std::path::PathBuf;

use pob_data_gen::game_data::{
    GameDataBundle, LegionData, LegionNodeDef, LegionStat, TimelessIndex, TimelessNodeIndex,
};

use super::radius_jewels::Scenario;
use crate::{TestResult, data};

/// Number of seeds of Lethal Pride (10000 to 18000).
const LETHAL_PRIDE_SEEDS: usize = 8001;
/// Number of seeds of Glorious Vanity (100 to 8000).
const VANITY_SEEDS: usize = 7901;

fn legion_node(id: &str, lines: &[&str], stat: Option<(&str, u32)>) -> LegionNodeDef {
    LegionNodeDef {
        id: id.to_owned(),
        name: format!("Conquered {id}"),
        stat_lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        sorted_stats: stat.iter().map(|(key, _)| (*key).to_owned()).collect(),
        stats: stat
            .iter()
            .map(|(key, index)| LegionStat {
                key: (*key).to_owned(),
                index: *index,
                min: 10.0,
                max: 20.0,
                fmt: "d".to_owned(),
            })
            .collect(),
    }
}

/// Game data with test Legion passives. Notable 15 is the only indexed node.
fn timeless_data(dir: Option<&str>) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    bundle.legion = LegionData {
        nodes: vec![
            legion_node(
                "substitute",
                &["+(10-20) to Intelligence"],
                Some(("int", 1)),
            ),
            legion_node("karui_keystone_1", &["+50 to Strength"], None),
            legion_node("eternal_small_blank", &[], None),
            legion_node("templar_devotion_node", &["+10 to Devotion"], None),
        ],
        additions: vec![
            legion_node("add_0", &["+1 to Dexterity"], None),
            legion_node("add_1", &["+9 to Intelligence"], None),
        ],
    };
    bundle.timeless_index = TimelessIndex {
        size: 1,
        size_notable: 0,
        nodes: vec![TimelessNodeIndex {
            id: 15,
            index: 0,
            size: 2,
        }],
        // Local id 0 substitutes with the first Legion passive, other ids stay.
        local_to_global: vec![vec![[0, 337]]; 6],
    };
    match dir {
        Some(name) => {
            let dir: PathBuf = std::env::temp_dir().join(format!("pobrs-timeless-{name}"));
            fs::create_dir_all(&dir)?;
            Ok(bundle.with_timeless_dir(dir))
        }
        None => Ok(bundle),
    }
}

fn write_table(bundle: &GameDataBundle, name: &str, bytes: &[u8]) -> TestResult {
    let dir = bundle.timeless.dir().ok_or("no timeless directory")?;
    fs::write(dir.join(format!("{name}.bin")), bytes)?;
    Ok(())
}

fn scenario(line: &'static str, nodes: &'static [u32]) -> Scenario<'static> {
    Scenario {
        lines: line,
        nodes,
        ..Scenario::default()
    }
}

const LETHAL_PRIDE: &str = "Commanded leadership over 10005 warriors under Kaom";

fn base(line_nodes: &'static [u32]) -> Result<(f64, f64, f64), Box<dyn std::error::Error>> {
    let out = scenario("", line_nodes).run()?;
    Ok((out.stat("Str"), out.stat("Dex"), out.stat("Int")))
}

#[test]
fn conquered_keystone_is_replaced() -> TestResult {
    let nodes = &[1, 10, 21];
    let (str_base, ..) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&timeless_data(None)?)?;
    // The keystone gives +1 Strength. Kaom's keystone gives +50.
    assert_eq!(out.stat("Str") - str_base, 49.0);
    Ok(())
}

#[test]
fn normal_node_gets_attributes_without_lookup_tables() -> TestResult {
    let nodes = &[1, 10, 11, 13];
    let (str_base, dex_base, _) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&timeless_data(None)?)?;
    // Karui passives get +4 Strength each. Maraketh would give Dexterity.
    assert_eq!(out.stat("Str") - str_base, 8.0);
    assert_eq!(out.stat("Dex") - dex_base, 0.0);
    let line = "Denoted service of 10005 dekhara in the akhara of Asenath";
    let out = scenario(line, nodes).run_with(&timeless_data(None)?)?;
    assert_eq!(out.stat("Dex") - dex_base, 8.0);
    Ok(())
}

#[test]
fn notable_without_lookup_tables_is_unchanged() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, ..) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&timeless_data(None)?)?;
    assert_eq!(out.stat("Str"), str_base);
    Ok(())
}

#[test]
fn notable_is_replaced_by_the_lookup_table() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, ..) = base(nodes)?;
    let bundle = timeless_data(Some("replace"))?;
    // Seed 10005 reads local id 0, which maps to the first Legion passive.
    write_table(&bundle, "LethalPride", &vec![0; LETHAL_PRIDE_SEEDS])?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Str") - str_base, -7.0);
    Ok(())
}

#[test]
fn notable_gets_the_addition_of_the_lookup_table() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, _, int_base) = base(nodes)?;
    let bundle = timeless_data(Some("addition"))?;
    let mut table = vec![0; LETHAL_PRIDE_SEEDS];
    table[5] = 1;
    write_table(&bundle, "LethalPride", &table)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Str"), str_base);
    assert_eq!(out.stat("Int") - int_base, 9.0);
    Ok(())
}

#[test]
fn glorious_vanity_substitutes_with_a_roll() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, _, int_base) = base(nodes)?;
    let bundle = timeless_data(Some("vanity"))?;
    // Sizes of the seeds of the node, then its data. Seed 105 has local id 0 and roll 15.
    let mut table = vec![0; VANITY_SEEDS];
    table[5] = 2;
    table.extend([0, 15]);
    write_table(&bundle, "GloriousVanity", &table)?;
    let line = "Bathed in the blood of 105 sacrificed in the name of Xibaqua";
    let out = scenario(line, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Str") - str_base, -7.0);
    assert_eq!(out.stat("Int") - int_base, 15.0);
    Ok(())
}

#[test]
fn elegant_hubris_blanks_small_passives() -> TestResult {
    let nodes = &[1, 10, 11, 12, 13, 14];
    let (str_base, dex_base, _) = base(nodes)?;
    let line = "Remembrancing 2000 songworthy deeds by the line of Cadiro";
    let out = scenario(line, nodes).run_with(&timeless_data(None)?)?;
    // Nodes 11 and 12 are inside the large radius, node 13 too. Node 14 is outside.
    assert_eq!(out.stat("Str") - str_base, -30.0);
    assert_eq!(out.stat("Dex") - dex_base, -10.0);
    Ok(())
}

#[test]
fn militant_faith_gives_devotion() -> TestResult {
    let nodes = &[1, 10, 11];
    let line = "Carved to glorify 2000 new faithful converted by high templar Venarius";
    let out = scenario(line, nodes).run_with(&timeless_data(None)?)?;
    assert_eq!(out.stat("Devotion"), 5.0);
    Ok(())
}
