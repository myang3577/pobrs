//! Timeless jewel conquests (`PassiveSpec.lua`), with tiny lookup tables written to a temporary
//! directory.

use pob_data_gen::game_data::{
    GameDataBundle, LegionData, LegionNodeDef, LegionStat, TimelessIndex, TimelessNodeIndex,
};
use pob_fixtures::{DesktopFixture, write_timeless_table};
use pob_poe1::calc::passive_tree_annotations;
use std::fs;
use std::ops::{Deref, DerefMut};

use crate::{TestResult, data};

use super::radius_jewels::{ASCENDANCY_NODE, Scenario, tree};

/// Number of seeds of Lethal Pride (10000 to 18000).
const LETHAL_PRIDE_SEEDS: usize = 8001;

/// Number of seeds of Glorious Vanity (100 to 8000).
const VANITY_SEEDS: usize = 7901;

pub(super) fn legion_node(id: &str, lines: &[&str], stat: Option<(&str, u32)>) -> LegionNodeDef {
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

/// Game data with its timeless tables in a temporary directory, which the drop removes.
pub(super) struct TimelessData {
    bundle: GameDataBundle,
    _tables: DesktopFixture,
}

impl Deref for TimelessData {
    type Target = GameDataBundle;

    fn deref(&self) -> &GameDataBundle {
        &self.bundle
    }
}

impl DerefMut for TimelessData {
    fn deref_mut(&mut self) -> &mut GameDataBundle {
        &mut self.bundle
    }
}

/// Game data with test Legion passives, and Legion tables in a new temporary directory `name`
/// that change nothing. Notable 15 is the only indexed node.
pub(super) fn timeless_data(name: &str) -> Result<TimelessData, Box<dyn std::error::Error>> {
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
        ..LegionData::default()
    };
    bundle.timeless_index = TimelessIndex {
        size: 1,
        size_notable: 1,
        nodes: vec![TimelessNodeIndex {
            id: 15,
            index: 0,
            size: 2,
        }],
        // Local id 0 substitutes with the first Legion passive, other ids stay.
        local_to_global: vec![vec![[0, 337]]; 6],
    };
    let tables = DesktopFixture::new(&format!("timeless_{name}"))?;
    let bundle = bundle.with_timeless_dir(tables.root().to_path_buf());
    // No Legion passive has the id 255.
    for table in [
        "LethalPride",
        "BrutalRestraint",
        "MilitantFaith",
        "ElegantHubris",
        "HeroicTragedy",
    ] {
        write_table(&bundle, table, &[255; 8001])?;
    }
    write_table(&bundle, "GloriousVanity", &[0; VANITY_SEEDS + 2])?;
    Ok(TimelessData {
        bundle,
        _tables: tables,
    })
}

pub(super) fn write_table(bundle: &GameDataBundle, name: &str, bytes: &[u8]) -> TestResult {
    let dir = bundle.timeless.dir().ok_or("no timeless directory")?;
    Ok(write_timeless_table(
        &dir.join(format!("{name}.zip")),
        bytes,
    )?)
}

fn scenario(line: &'static str, nodes: &'static [u32]) -> Scenario<'static> {
    Scenario {
        lines: line,
        nodes,
        ..Scenario::default()
    }
}

pub(super) const LETHAL_PRIDE: &str = "Commanded leadership over 10005 warriors under Kaom";

fn base(line_nodes: &'static [u32]) -> Result<(f64, f64, f64), Box<dyn std::error::Error>> {
    let out = scenario("", line_nodes).run()?;
    Ok((out.stat("Str"), out.stat("Dex"), out.stat("Int")))
}

#[test]
fn conquered_keystone_is_replaced() -> TestResult {
    let nodes = &[1, 10, 21];
    let (str_base, ..) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&*timeless_data("keystone")?)?;
    // The keystone gives +1 Strength. Kaom's keystone gives +50.
    assert_eq!(out.stat("Str") - str_base, 49.0);
    Ok(())
}

#[test]
fn normal_node_gets_attributes() -> TestResult {
    let nodes = &[1, 10, 11, 13];
    let (str_base, dex_base, _) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&*timeless_data("small")?)?;
    // Karui passives get +4 Strength each. Maraketh would give Dexterity.
    assert_eq!(out.stat("Str") - str_base, 8.0);
    assert_eq!(out.stat("Dex") - dex_base, 0.0);
    let line = "Denoted service of 10005 dekhara in the akhara of Asenath";
    let out = scenario(line, nodes).run_with(&*timeless_data("small")?)?;
    assert_eq!(out.stat("Dex") - dex_base, 8.0);
    Ok(())
}

/// Asserts that Lethal Pride leaves the Strength of `nodes` unchanged. The test data is in the
/// temporary directory `name`.
fn assert_unconquered(name: &str, nodes: &'static [u32]) -> TestResult {
    let (str_base, ..) = base(nodes)?;
    let out = scenario(LETHAL_PRIDE, nodes).run_with(&*timeless_data(name)?)?;
    assert_eq!(out.stat("Str"), str_base);
    Ok(())
}

#[test]
fn notable_without_a_change_in_the_lookup_table_is_unchanged() -> TestResult {
    assert_unconquered("unchanged", &[1, 10, 15])
}

#[test]
fn notable_is_replaced_by_the_lookup_table() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, ..) = base(nodes)?;
    let bundle = timeless_data("replace")?;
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
    let bundle = timeless_data("addition")?;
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
    let bundle = timeless_data("vanity")?;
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
    let out = scenario(line, nodes).run_with(&*timeless_data("hubris-small")?)?;
    // Nodes 11 and 12 are inside the large radius, node 13 too. Node 14 is outside.
    assert_eq!(out.stat("Str") - str_base, -30.0);
    assert_eq!(out.stat("Dex") - dex_base, -10.0);
    Ok(())
}

#[test]
fn militant_faith_gives_devotion() -> TestResult {
    let nodes = &[1, 10, 11];
    let line = "Carved to glorify 2000 new faithful converted by high templar Venarius";
    let out = scenario(line, nodes).run_with(&*timeless_data("faith")?)?;
    assert_eq!(out.stat("Devotion"), 5.0);
    Ok(())
}

#[test]
fn radius_functions_skip_the_conquered_nodes() -> TestResult {
    let line = "Carved to glorify 2000 new faithful converted by high templar Venarius\n\
                Allocated Small Passive Skills in Radius grant nothing\n\
                Grants all bonuses of Unallocated Small Passive Skills in Radius";
    let out = scenario(line, &[1, 10, 11]).run_with(&*timeless_data("faith-radius")?)?;
    // Allocated node 11 keeps its +5 Devotion. The jewel also grants the conquered stats of the
    // seven unallocated small passives (12, 13, 16, 17, 18, 23, and 24) in radius.
    assert_eq!(out.stat("Devotion"), 5.0 * 8.0);
    Ok(())
}

#[test]
fn ascendancy_nodes_in_the_radius_are_not_conquered() -> TestResult {
    assert_unconquered("ascendancy", &[1, 10, ASCENDANCY_NODE])
}

/// Offset of the first entry of Glorious Vanity with two indexed passives (node 15 first).
const VANITY_SIZES: usize = 2 * VANITY_SEEDS;

/// Test data for Might and Legacy of the Vaal: additions 1 and 22 roll Intelligence, addition 2
/// rolls Strength. Seed 105 of Glorious Vanity is the one the tests fill in.
pub(super) fn vaal_data(dir: &str) -> Result<TimelessData, Box<dyn std::error::Error>> {
    let mut bundle = timeless_data(dir)?;
    let rolled = |id: usize, line: &str| legion_node(&format!("add_{id}"), &[line], Some(("k", 0)));
    bundle.legion.nodes.extend([
        legion_node("vaal_notable_random_offense", &["+3 to Strength"], None),
        legion_node("vaal_notable_random_defence", &["+5 to Dexterity"], None),
    ]);
    bundle.legion.additions = (0..24)
        .map(|id| match id {
            1 | 22 => rolled(id, "+(10-20) to Intelligence"),
            2 => rolled(id, "+(10-20) to Strength"),
            _ => legion_node(&format!("add_{id}"), &[], None),
        })
        .collect();
    bundle.timeless_index.size = 2;
    bundle.timeless_index.nodes = vec![
        TimelessNodeIndex {
            id: 15,
            index: 0,
            size: 2,
        },
        TimelessNodeIndex {
            id: 13,
            index: 1,
            size: 2,
        },
    ];
    Ok(bundle)
}

const VAAL: &str = "Bathed in the blood of 105 sacrificed in the name of Xibaqua";

/// Writes Glorious Vanity with `notable` as the entry of node 15 and `small` as the entry of
/// node 13 at seed 105.
fn write_vanity(bundle: &GameDataBundle, notable: &[u8], small: &[u8]) -> TestResult {
    let mut table = vec![0; VANITY_SIZES];
    table[5] = u8::try_from(notable.len())?;
    table[VANITY_SEEDS + 5] = u8::try_from(small.len())?;
    table.extend(notable);
    table.extend(small);
    write_table(bundle, "GloriousVanity", &table)
}

#[test]
fn might_of_the_vaal_sums_the_rolls_of_equal_additions() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, _, int_base) = base(nodes)?;
    let bundle = vaal_data("vaal-six")?;
    // Six entries: addition ids 1, 1, 2, then their rolls. Every id is at most 21, so the bias is
    // positive and the offense passive is the base.
    write_vanity(&bundle, &[1, 1, 2, 12, 14, 16], &[])?;
    let out = scenario(VAAL, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Int") - int_base, 26.0);
    assert_eq!(out.stat("Str") - str_base, 3.0 + 16.0 - 7.0);
    Ok(())
}

#[test]
fn legacy_of_the_vaal_uses_the_defense_base_for_a_negative_bias() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, dex_base, int_base) = base(nodes)?;
    let bundle = vaal_data("vaal-eight")?;
    // Eight entries: ids 22, 22, 1, 22 (bias -2) and four rolls.
    write_vanity(&bundle, &[22, 22, 1, 22, 10, 11, 12, 13], &[])?;
    let out = scenario(VAAL, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Int") - int_base, f64::from(10 + 11 + 13 + 12));
    assert_eq!(out.stat("Dex") - dex_base, 5.0);
    assert_eq!(out.stat("Str") - str_base, -7.0);
    Ok(())
}

#[test]
fn glorious_vanity_replaces_a_small_passive_with_its_last_rolled_line() -> TestResult {
    let nodes = &[1, 10, 13];
    let (_, dex_base, int_base) = base(nodes)?;
    let bundle = vaal_data("vaal-small")?;
    // Local id 0 is the first Legion passive (`+(10-20) to Intelligence`) with roll 15.
    // Node 15 owns the first two data bytes (its `size`), before the entry of node 13.
    write_vanity(&bundle, &[0, 0], &[0, 15])?;
    let out = scenario(VAAL, nodes).run_with(&bundle)?;
    assert_eq!(out.stat("Dex") - dex_base, -10.0);
    assert_eq!(out.stat("Int") - int_base, 15.0);
    Ok(())
}

#[test]
fn heroic_tragedy_small_passives_give_increased_ward() -> TestResult {
    let nodes = &[1, 10, 23];
    let line = "Commissioned 2000 coins to commemorate Vorana";
    let ward_base = scenario("", nodes).run()?.stat("Ward");
    assert_eq!(ward_base, 100.0);
    let out = scenario(line, nodes).run_with(&*timeless_data("tragedy")?)?;
    // The node is not an attribute node, so it gets the large 2% bonus.
    assert_eq!(out.stat("Ward"), 102.0);
    Ok(())
}

#[test]
fn elegant_hubris_reads_the_notable_table_at_a_twentieth_of_the_seed() -> TestResult {
    let nodes = &[1, 10, 15];
    let (str_base, ..) = base(nodes)?;
    let mut bundle = timeless_data("hubris")?;
    bundle.timeless_index.local_to_global[4] = vec![[7, 338]];
    // Seed 2000 reads offset 0 of the table. The raw item seed would read offset 1900.
    let mut table = vec![0; 8001];
    table[0] = 7;
    write_table(&bundle, "ElegantHubris", &table)?;
    let line = "Remembrancing 2000 songworthy deeds by the line of Cadiro";
    let out = scenario(line, nodes).run_with(&bundle)?;
    // Global id 338 is `karui_keystone_1` (+50 Strength), which replaces the +7 Strength.
    assert_eq!(out.stat("Str") - str_base, 43.0);
    Ok(())
}

/// Asserts that a build with the jewel `line` gives an error that names the table `file`, and that
/// a build without the jewel needs no table.
pub(super) fn assert_table_error(
    bundle: &GameDataBundle,
    line: &'static str,
    file: &str,
) -> TestResult {
    let nodes = &[1, 10];
    scenario("", nodes).run_with(bundle)?;
    let calculated = scenario(line, nodes).run_with(bundle).map(drop);
    let annotated = passive_tree_annotations(
        &scenario(line, nodes).doc()?,
        &tree()?,
        bundle,
        crate::parser(),
    )
    .map(drop);
    for err in [
        calculated.err().map(|err| err.to_string()),
        annotated.err().map(|err| err.to_string()),
    ] {
        let err = err.unwrap_or_default();
        assert!(err.contains(file), "{err}");
    }
    Ok(())
}

#[test]
fn a_damaged_lookup_table_is_an_error() -> TestResult {
    let bundle = timeless_data("damaged")?;
    let dir = bundle.timeless.dir().ok_or("no timeless directory")?;
    let path = dir.join("LethalPride.zip");
    let bytes = fs::read(&path)?;
    fs::write(&path, &bytes[..bytes.len() / 2])?;
    assert_table_error(&bundle, LETHAL_PRIDE, "LethalPride.zip")?;
    // The table inflates, but it lacks the data of node 15.
    write_table(&bundle, "GloriousVanity", &[0; 10])?;
    assert_table_error(&bundle, VAAL, "GloriousVanity.zip")
}

#[test]
fn jewel_sockets_in_the_radius_are_not_conquered() -> TestResult {
    // Socket 19 lies inside the radius of socket 10.
    assert_unconquered("sockets", &[1, 10, 19])
}

#[test]
fn a_tattoo_that_a_timeless_jewel_replaces_does_not_count() -> TestResult {
    use crate::calc::fixtures::{SkillSpec, add_skill, group};

    let mut bundle = vaal_data("vaal-tattoo")?;
    let mut tattoo = bundle.tattoos.first().cloned().ok_or("no tattoo")?;
    tattoo.name = "Tattoo of the Valako".to_owned();
    tattoo.override_type = "ValakoTattoo".to_owned();
    bundle.tattoos.push(tattoo);
    // A buff of +1 Armor for each allocated Valako tattoo.
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Buff", "Spell"],
            tags: serde_json::json!([
                {"type": "GlobalEffect", "effectType": "Buff"},
                {"type": "Multiplier", "var": "ValakoTattoo"}
            ]),
            ..SkillSpec::spell("TattooCounter", "tattoo_counter_stat", [1.0, 1.0], "Armour")
        },
    )?;
    // The skill index of the bundle is built when it is read.
    let dir = bundle
        .timeless
        .dir()
        .ok_or("no timeless directory")?
        .to_path_buf();
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&*bundle)?)?;
    let bundle = bundle.with_timeless_dir(dir);
    // Glorious Vanity replaces small node 13 (`CalcSetup.lua:749`, `PassiveSpec:ReplaceNode`).
    write_vanity(&bundle, &[0, 0], &[0, 15])?;
    let tattoos = r#"<Overrides><Override nodeId="11" dn="Tattoo of the Valako"></Override><Override nodeId="13" dn="Tattoo of the Valako"></Override></Overrides>"#;
    let counter = group(&["TattooCounter"]);
    let armor = |line: &'static str, groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let scenario = Scenario {
            lines: line,
            nodes: &[1, 10, 11, 13],
            spec_xml: tattoos,
            groups,
            ..Scenario::default()
        };
        Ok(scenario.run_with(&bundle)?.stat("Armour"))
    };
    assert_eq!(armor("", &counter)? - armor("", "")?, 2.0);
    assert_eq!(armor(VAAL, &counter)? - armor(VAAL, "")?, 1.0);
    Ok(())
}
