//! Modifier pools selected by the `PoE` 2 game-data export.

use super::ModRow;

const ITEM: i32 = 1;
const FLASK_CHARM: i32 = 2;
pub(super) const JEWEL: i32 = 11;
const UNIQUE_JEWEL: i32 = 22;
const VEILED: i32 = 28;
const BLOODMARKED: i32 = 30;
const INCURSION_LIMB: i32 = 37;
const ASSASSIN_COIN: i32 = 40;

pub(super) fn pools(row: &ModRow) -> impl IntoIterator<Item = (&'static str, bool)> {
    let ModRow {
        id,
        domain,
        generation,
        family,
        ..
    } = row;
    let prefix = *generation == 1;
    let suffix = *generation == 2;
    let intrinsic = *generation == 3;
    let explicit = prefix || suffix;
    let item = *domain == ITEM;
    let jewel = *domain == JEWEL;
    let flask_charm = *domain == FLASK_CHARM;
    let aura = family.first().is_some_and(|value| value == "AuraBonus");
    let special_corruption = id.contains("SpecialCorruption");
    [
        (
            "ModItem",
            item && explicit && !aura && !id.contains("Cowards") && !id.contains("Master"),
        ),
        (
            "ModCorrupted",
            (jewel || item) && (intrinsic && special_corruption || *generation == 5),
        ),
        (
            "ModFlask",
            flask_charm && explicit && id.starts_with("Flask"),
        ),
        (
            "ModCharm",
            flask_charm
                && (prefix && id.starts_with("Charm") || suffix && !id.contains("Immunity")),
        ),
        ("ModJewel", jewel && explicit),
        ("ModIncursionLimb", *domain == INCURSION_LIMB && intrinsic),
        ("ModAssassinCoin", *domain == ASSASSIN_COIN && explicit),
        (
            "ModItemExclusive",
            matches!(*domain, ITEM | FLASK_CHARM | JEWEL | UNIQUE_JEWEL)
                && intrinsic
                && !aura
                && !id.starts_with("Synthesis")
                && !special_corruption
                && ["Royale", "Cowards", "Map", "Ultimatum"]
                    .iter()
                    .all(|pattern| !id.contains(pattern)),
        ),
        ("ModVeiled", *domain == VEILED && !id.contains("Map")),
        ("ModBloodmarked", *domain == BLOODMARKED),
    ]
}
