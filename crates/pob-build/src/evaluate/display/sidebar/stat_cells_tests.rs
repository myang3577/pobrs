use std::collections::BTreeSet;

use pob_core::Game;
use pob_data_gen::display::{DisplayData, DisplayLine};

use super::{cell_of_stat, cells_by_id, stat_name, stats};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn shipped_display(game: Game) -> Result<DisplayData, Box<dyn std::error::Error>> {
    let path = pob_fixtures::workspace_data_dir().join(format!("display-{game}.json"));
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// The output names of the stats of `lines` that no cell of the Calcs tab explains.
fn stats_without_a_cell(data: &DisplayData, lines: &[DisplayLine]) -> BTreeSet<String> {
    let cells: Vec<_> = cells_by_id(data).collect();
    stats(lines)
        .filter(|stat| {
            let name = stat_name(stat);
            let breakdown = stat.breakdown.clone().filter(|key| !key.is_empty());
            cell_of_stat(&cells, stat, &breakdown.unwrap_or(name)).is_none()
        })
        .map(stat_name)
        .collect()
}

/// The stats that neither game explains with a breakdown in a cell of the Calcs tab. The sidebar
/// gives most of them no breakdown key either.
const WITHOUT_A_CELL: [&str; 29] = [
    "BrandTicks",
    "ChannelTimeToTrigger",
    "CombinedAvg",
    "CombinedAvgToMonsterLife",
    "CombinedDPS",
    "CullingDPS",
    "Devotion",
    "EnergyShieldLeechGainRate",
    "ExplodeChance",
    "FullDPS",
    "FullDotDPS",
    "LifeLeechGainRate",
    "Rage",
    "ReservationDPS",
    "SealMax",
    "SkillDPS",
    "Spec:ArmourInc",
    "Spec:EnergyShieldInc",
    "Spec:EvasionInc",
    "Spec:LifeInc",
    "Spec:ManaInc",
    "TimeMaxSeals",
    "TotalDotDPS",
    "WarcryCastTime",
    "WithBleedDPS",
    "WithDotDPS",
    "WithIgniteDPS",
    "WithImpaleDPS",
    "WithPoisonDPS",
];
const WITHOUT_A_CELL_POE1: [&str; 13] = [
    "ActiveMinionLimit",
    "BleedDamage",
    "CorruptingBloodDPS",
    "EnergyShieldLeechGainPerHit",
    "LifeLeechGainPerHit",
    "LifeUnreservedPercent",
    "ManaLeechGainPerHit",
    "ManaLeechGainRate",
    "ManaUnreserved",
    "MirageBurningGroundDPS",
    "MirageCausticGroundDPS",
    "MirageDPS",
    "WithIgniteAverageDamage",
];
const WITHOUT_A_CELL_POE2: [&str; 7] = [
    "AccuracyHitChanceUncapped",
    "EffectiveSpellBlockChance",
    "EffectiveSpellSuppressionChance",
    "NetWardRegen",
    "Nightguard",
    "ReservedNightguard",
    "Tribute",
];

#[test]
fn every_other_sidebar_stat_has_a_cell() -> TestResult {
    for (game, own) in [
        (Game::Poe1, &WITHOUT_A_CELL_POE1[..]),
        (Game::Poe2, &WITHOUT_A_CELL_POE2[..]),
    ] {
        let data = shipped_display(game)?;
        let mut without = stats_without_a_cell(&data, &data.sidebar);
        without.extend(stats_without_a_cell(&data, &data.minion_sidebar));
        let known = WITHOUT_A_CELL.iter().chain(own);
        let known: BTreeSet<String> = known.map(|stat| (*stat).to_owned()).collect();
        assert_eq!(without, known, "{game}");
    }
    Ok(())
}
