//! Enemy constants (`monsterEvasionTable` in `Data/Misc.lua`).

/// Highest enemy level `PoB` uses by default (`data.misc.MaxEnemyLevel`).
pub(super) const MAX_ENEMY_LEVEL: u32 = 84;

/// Base enemy evasion by enemy level, starting at level 1.
const EVASION_TABLE: [u32; 100] = [
    67, 86, 104, 124, 144, 166, 188, 211, 234, 259, 285, 311, 339, 368, 397, 428, 460, 493, 527,
    563, 600, 638, 677, 718, 760, 804, 849, 896, 944, 994, 1046, 1100, 1155, 1212, 1271, 1332,
    1395, 1460, 1528, 1597, 1669, 1743, 1819, 1898, 1979, 2063, 2150, 2239, 2331, 2426, 2524, 2626,
    2730, 2837, 2948, 3063, 3180, 3302, 3427, 3556, 3689, 3826, 3967, 4112, 4262, 4416, 4575, 4739,
    4907, 5081, 5260, 5444, 5633, 5828, 6029, 6235, 6448, 6667, 6892, 7124, 7362, 7608, 7860, 8120,
    8388, 8663, 8946, 9237, 9536, 9844, 10160, 10486, 10821, 11165, 11519, 11883, 12258, 12643,
    13038, 13445,
];

/// Returns the base enemy evasion at `level`. Levels past the table use its last entry.
pub(super) fn evasion(level: u32) -> f64 {
    let index = usize::try_from(level.max(1) - 1).unwrap_or(0);
    EVASION_TABLE
        .get(index)
        .or_else(|| EVASION_TABLE.last())
        .copied()
        .map_or(0.0, f64::from)
}

/// Reads a monster table entry (`data.monster*Table[level]`) from the game constants.
pub(super) fn table_value(
    constants: Option<&pob_data_gen::constants::GameConstantsBundle>,
    name: &str,
    level: u32,
) -> Option<f64> {
    let index = usize::try_from(level.max(1) - 1).ok()?;
    let table = constants?.monster_tables.get(name)?;
    table.get(index).or_else(|| table.last()).copied()
}
