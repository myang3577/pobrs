//! Tests for the timeless jewel table generator: tables of a small tree, read back with the lookup
//! table reader.

use pob_data_gen::game_data::timeless_tables::{
    AlternateAddition, AlternatePassive, AlternateTables, Change, Generator, StatRange,
    TimelessTableSet, compare_timeless_tables,
};
use pob_data_gen::game_data::{TimelessIndex, TimelessLuts};
use pob_fixtures::{DesktopFixture, write_timeless_table};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A class start (1), a base jewel socket (10), two notables (20, 21), a small attribute (30), a
/// small passive (31), a keystone (40), and the start (50) and a notable (51) of an ascendancy.
pub(super) const TREE: &str = r#"{"nodes": {
    "root": {"out": ["1"], "in": []},
    "1": {"skill": 1, "name": "Start", "classStartIndex": 0, "orbit": 0, "in": [], "out": ["21", "50"]},
    "10": {"skill": 10, "name": "Socket", "isJewelSocket": true, "orbit": 0, "in": [], "out": ["20", "30"]},
    "20": {"skill": 20, "name": "First", "isNotable": true, "orbit": 0, "in": ["10"], "out": ["21"]},
    "21": {"skill": 21, "name": "Second", "isNotable": true, "orbit": 0, "in": ["20", "1"], "out": []},
    "30": {"skill": 30, "name": "Strength", "stats": ["+10 to Strength"], "orbit": 0, "in": ["10"], "out": ["31"]},
    "31": {"skill": 31, "name": "Damage", "stats": ["5% increased Damage"], "orbit": 0, "in": ["30"], "out": ["40"]},
    "40": {"skill": 40, "name": "Keystone", "isKeystone": true, "orbit": 0, "in": ["31"], "out": []},
    "50": {"skill": 50, "name": "Ascendancy", "ascendancyName": "Juggernaut", "isAscendancyStart": true, "orbit": 0, "in": ["1"], "out": ["51"]},
    "51": {"skill": 51, "name": "Unbreakable", "ascendancyName": "Juggernaut", "isNotable": true, "orbit": 0, "in": ["50"], "out": []}
}, "jewelSlots": [10]}"#;

const fn range(min: i32, max: i32) -> StatRange {
    StatRange { min, max }
}

/// For each jewel type: a keystone replacement, a notable replacement that adds one addition to
/// those of the jewel type, and a small replacement, then two additions for all but keystones.
pub(super) fn tables() -> AlternateTables {
    let mut tables = AlternateTables::default();
    for jewel_type in 1..=11 {
        let first = u32::try_from(tables.passives.len()).unwrap_or_default();
        let passive = |offset, kinds, stats, additions| AlternatePassive {
            index: first + offset,
            id: format!("passive_{}", first + offset),
            name: format!("Passive {}", first + offset),
            jewel_type,
            passive_kinds: kinds,
            stat_count: 2,
            stats,
            spawn_weight: 100,
            additions,
        };
        let none = StatRange::default();
        let rows = [
            passive(0, vec![4], [range(1, 1), none, none, none], [0, 0]),
            passive(
                1,
                vec![3, 5],
                [range(10, 20), range(-5, -1), none, none],
                [1, 1],
            ),
            passive(
                2,
                vec![1, 2],
                [range(1, 3), range(4, 6), none, none],
                [0, 0],
            ),
        ];
        tables.passives.extend(rows);
        for weight in [30, 70] {
            let index = u32::try_from(tables.additions.len()).unwrap_or_default();
            tables.additions.push(AlternateAddition {
                index,
                id: format!("addition_{index}"),
                jewel_type,
                passive_kinds: vec![1, 2, 3, 5],
                stat_count: 1,
                stats: [range(2, 8), StatRange::default()],
                spawn_weight: weight,
            });
        }
    }
    tables
}

fn write(dir: &std::path::Path, jewel_type: u8, table: &[u8]) -> TestResult {
    let file = TimelessLuts::table_file(jewel_type).ok_or("no table file")?;
    write_timeless_table(&dir.join(file), table)?;
    Ok(())
}

/// The addition count of [`tables`]: the global id of replacement passive 0.
const ADDITIONS: u32 = 22;

#[test]
fn the_node_index_has_the_notables_then_the_small_passives() -> TestResult {
    let tables = tables();
    let index = Generator::new(TREE.as_bytes(), &tables)?
        .glorious_vanity()?
        .index;
    let positions: Vec<(u32, u32)> = index
        .nodes
        .iter()
        .map(|node| (node.id, node.index))
        .collect();
    // As upstream, the class start counts as a small passive.
    assert_eq!(positions, [(1, 2), (20, 0), (21, 1), (30, 3), (31, 4)]);
    assert_eq!((index.size, index.size_notable), (5, 2));
    // Every entry of Glorious Vanity holds a replacement id and two rolls.
    assert!(index.nodes.iter().all(|node| node.size == 3 * 7901));
    assert_eq!(index.local_to_global.len(), 11);
    // The global ids of jewel type 2 fit one byte, so they keep their value.
    assert_eq!(
        index.local_to_global[1],
        [[2, 2], [3, 3], [25, 25], [26, 26], [27, 27]]
    );
    Ok(())
}

#[test]
fn glorious_vanity_entries_read_back_as_replacements_and_rolls() -> TestResult {
    let tables = tables();
    let vanity = Generator::new(TREE.as_bytes(), &tables)?.glorious_vanity()?;
    let temp = DesktopFixture::new("timeless_tables_vanity")?;
    let dir = temp.root();
    write(dir, 1, &vanity.table)?;
    let luts = TimelessLuts::new(dir.to_path_buf());
    let lut = luts.legion_lut(1, &vanity.index)?;
    let index = &vanity.index;
    for seed in [100, 4321, 8000] {
        let notable = lut.lookup(index, seed, 20);
        assert_eq!(index.global_id(1, u32::from(notable[0])), 1 + ADDITIONS);
        assert!((10..=20).contains(&notable[1]));
        assert!((-5..=-1).contains(&i8::from_le_bytes([notable[2]])));
        let small = lut.lookup(index, seed, 31);
        assert_eq!(index.global_id(1, u32::from(small[0])), 2 + ADDITIONS);
        assert!((1..=3).contains(&small[1]) && (4..=6).contains(&small[2]));
    }
    Ok(())
}

#[test]
fn other_legion_tables_name_one_alternate_passive_per_notable() -> TestResult {
    let tables = tables();
    let generator = Generator::new(TREE.as_bytes(), &tables)?;
    let index: TimelessIndex = generator.glorious_vanity()?.index;
    let temp = DesktopFixture::new("timeless_tables_legion")?;
    let dir = temp.root();
    for jewel_type in 2..=6 {
        write(dir, jewel_type, &generator.table(u32::from(jewel_type))?)?;
    }
    let luts = TimelessLuts::new(dir.to_path_buf());
    // Lethal Pride adds stats to every notable. Heroic Tragedy replaces them.
    let pride = luts.legion_lut(2, &index)?;
    let tragedy = luts.legion_lut(6, &index)?;
    for seed in [10_000, 18_000] {
        let addition = index.global_id(2, u32::from(pride.lookup(&index, seed, 21)[0]));
        assert!([2, 3].contains(&addition), "addition {addition}");
    }
    let replacement = index.global_id(6, u32::from(tragedy.lookup(&index, 100, 21)[0]));
    assert_eq!(replacement, 16 + ADDITIONS);
    assert!(
        pride.lookup(&index, 10_000, 30).is_empty(),
        "small passives have no cell"
    );
    Ok(())
}

#[test]
fn abyss_tables_read_back_for_sockets_paths_and_ascendancies() -> TestResult {
    let tables = tables();
    let generator = Generator::new(TREE.as_bytes(), &tables)?;
    let index = generator.glorious_vanity()?.index;
    let temp = DesktopFixture::new("timeless_tables_abyss")?;
    let dir = temp.root();
    write(dir, 7, &generator.table(7)?)?;
    write(dir, 11, &generator.table(11)?)?;
    let luts = TimelessLuts::new(dir.to_path_buf());
    let tecrod = luts.abyss_lut(7)?;
    assert_eq!(tecrod.seed_range(), (100, 8000, 1));
    // The walk from socket 10 reaches every passive but the class start, and changes all but the
    // socket.
    let changed = tecrod.lookup(&index, 100, 10, &[]);
    let ids: Vec<u32> = changed.keys().copied().collect();
    assert_eq!(ids, [20, 21, 30, 31, 40]);
    let keystone = &changed[&40];
    assert_eq!((keystone[0].kind, keystone[0].id), (1, 18 + ADDITIONS));
    let zorath = luts.abyss_lut(11)?;
    let path = zorath.lookup_for_ascendancy(&index, 100, 10, &[20, 30], Some("Juggernaut"));
    let ids: Vec<u32> = path.keys().copied().collect();
    assert_eq!(ids, [20, 30, 51]);
    // The ascendancy notable gets the notable replacement and two additions: one of the jewel
    // type and one of the replacement.
    let kinds: Vec<u8> = path[&51].iter().map(|part| part.kind).collect();
    assert_eq!(kinds, [1, 2, 2]);
    Ok(())
}

/// Writes every table of [`tables`] and a bundle with their node index into `root`. If `changed`,
/// one cell of Lethal Pride changes, and the Glorious Vanity entry of notable 20 (table position 0)
/// and seed 100 gets 3 more bytes, which moves the data of all later passives.
fn write_table_set(
    root: &std::path::Path,
    changed: bool,
) -> Result<TimelessTableSet, Box<dyn std::error::Error>> {
    let tables = tables();
    let generator = Generator::new(TREE.as_bytes(), &tables)?;
    let vanity = generator.glorious_vanity()?;
    let mut index = vanity.index;
    let mut vanity_table = vanity.table;
    if changed {
        let data_start = usize::try_from(index.size)? * 7901;
        assert_eq!(vanity_table[0], 3);
        vanity_table[0] = 6;
        vanity_table.splice(data_start + 3..data_start + 3, [9, 9, 9]);
        let notable = index
            .nodes
            .iter_mut()
            .find(|node| node.id == 20)
            .ok_or("no node 20")?;
        notable.size += 3;
    }
    let dir = root.join("timeless");
    std::fs::create_dir_all(&dir)?;
    write(&dir, 1, &vanity_table)?;
    for jewel_type in 2..=11 {
        let mut table = generator.table(u32::from(jewel_type))?;
        if changed && jewel_type == 2 {
            table[0] ^= 1;
        }
        write(&dir, jewel_type, &table)?;
    }
    let game_data = root.join("game-data-poe1.json");
    std::fs::write(
        &game_data,
        serde_json::to_vec(&serde_json::json!({ "timeless_index": index }))?,
    )?;
    Ok(TimelessTableSet {
        tables: dir,
        game_data,
    })
}

#[test]
fn the_comparison_reports_changed_cells_and_index_sizes() -> TestResult {
    let temp = DesktopFixture::new("timeless_tables_compare")?;
    let committed = write_table_set(&temp.root().join("committed"), false)?;
    let generated = write_table_set(&temp.root().join("generated"), true)?;
    assert!(compare_timeless_tables(&committed, &committed)?.identical);
    let diff = compare_timeless_tables(&committed, &generated)?;
    assert!(!diff.identical);
    let changed: Vec<(&str, usize)> = diff
        .tables
        .iter()
        .filter(|table| table.differing_cells > 0)
        .map(|table| (table.file.as_str(), table.differing_cells))
        .collect();
    // The Glorious Vanity entries of the later passives move but do not change.
    assert_eq!(changed, [("GloriousVanity.zip", 1), ("LethalPride.zip", 1)]);
    let resized: Vec<(u32, Change<u32>)> = diff.index.resized.into_iter().collect();
    let size = 3 * 7901;
    assert_eq!(
        resized,
        [(
            20,
            Change {
                committed: size,
                generated: size + 3
            }
        )]
    );
    Ok(())
}
