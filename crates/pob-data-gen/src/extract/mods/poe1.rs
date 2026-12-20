//! Modifier pools selected by the `PoE` 1 game-data export.

use super::ModRow;

const ITEM: i32 = 1;
const FLASK: i32 = 2;
const JEWEL: i32 = 10;
const ABYSS_JEWEL: i32 = 13;
const FOSSIL: i32 = 16;
const CLUSTER_JEWEL: i32 = 21;
const UNVEILED: i32 = 28;
const TINCTURE: i32 = 34;
const CHARM: i32 = 35;
const GRAFT: i32 = 38;
const MERCENARY: i32 = 41;

pub(super) fn pools(row: &ModRow) -> impl IntoIterator<Item = (&'static str, bool)> {
    equipment_pools(row)
        .into_iter()
        .chain(jewel_pools(row))
        .chain(special_pools(row))
}

fn equipment_pools(row: &ModRow) -> [(&'static str, bool); 10] {
    let ModRow {
        id,
        domain,
        generation,
        name,
        ..
    } = row;
    let item = *domain == ITEM;
    let explicit = matches!(generation, 1 | 2);
    let fossil = matches!(name.as_str(), "Subterranean" | "of the Underground");
    [
        (
            "ModExplicit",
            item && explicit
                && !id.starts_with("Synthesis")
                && !fossil
                && !row.has_aura_flags
                && excludes(id, &["Royale", "Necropolis"]),
        ),
        ("ModCorrupted", item && *generation == 5),
        ("ModDelve", *domain == FOSSIL || fossil),
        (
            "ModSynthesis",
            item && *generation == 3 && id.starts_with("Synthesis"),
        ),
        (
            "ModScourge",
            item && matches!(generation, 24 | 25)
                && !id.starts_with("HellscapeUpsideMap")
                && !id.starts_with("HellscapeDownsideMap"),
        ),
        ("ModEldritch", item && matches!(generation, 28 | 29)),
        ("ModFlask", *domain == FLASK && explicit),
        ("ModTincture", *domain == TINCTURE && explicit),
        ("ModVeiled", *domain == UNVEILED && explicit),
        (
            "ModNecropolis",
            item && id.starts_with("NecropolisCrafting"),
        ),
    ]
}

fn jewel_pools(row: &ModRow) -> [(&'static str, bool); 4] {
    let explicit = matches!(row.generation, 1 | 2);
    let corrupted = row.generation == 5;
    let fossil = row.domain == FOSSIL;
    let jewel = row.domain == JEWEL;
    [
        (
            "ModJewel",
            (jewel || fossil && row.has_spawn_tag("jewel")) && (explicit || corrupted),
        ),
        (
            "ModJewelAbyss",
            (row.domain == ABYSS_JEWEL || fossil && row.has_spawn_tag("abyss_jewel"))
                && (explicit || corrupted),
        ),
        (
            "ModJewelCluster",
            row.domain == CLUSTER_JEWEL && explicit || jewel && corrupted,
        ),
        ("ModJewelCharm", row.domain == CHARM && explicit),
    ]
}

fn special_pools(row: &ModRow) -> [(&'static str, bool); 7] {
    let ModRow {
        id,
        domain,
        generation,
        family,
        ..
    } = row;
    let explicit = matches!(generation, 1 | 2);
    let intrinsic = *generation == 3;
    [
        (
            "Uniques/Special/WatchersEye",
            intrinsic
                && !id.starts_with("Synthesis")
                && family
                    .first()
                    .is_some_and(|value| matches!(value.as_str(), "AuraBonus" | "ArbalestBonus")),
        ),
        (
            "Uniques/Special/BoundByDestiny",
            family
                .get(1)
                .is_some_and(|value| value.contains("MatchedInfluencesTier")),
        ),
        ("ModItemExclusive", is_item_exclusive(row)),
        (
            "ModGraft",
            *domain == GRAFT && (explicit || *generation == 5),
        ),
        ("BeastCraft", *generation == 2 && id.contains("Aspect")),
        (
            "ModFoulborn",
            matches!(*domain, ITEM | JEWEL) && intrinsic && id.starts_with("MutatedUnique"),
        ),
        ("ModMercenary", *domain == MERCENARY && explicit),
    ]
}

fn is_item_exclusive(row: &ModRow) -> bool {
    matches!(row.domain, ITEM | FLASK | JEWEL | CLUSTER_JEWEL | TINCTURE)
        && row.generation == 3
        && row.family.first().is_some_and(|value| value != "AuraBonus")
        && !["Synthesis", "MutatedUnique", "VisceraMod"]
            .iter()
            .any(|prefix| row.id.starts_with(prefix))
        && excludes(
            &row.id,
            &["Royale", "Cowards", "Map", "Ultimatum", "UNUSED"],
        )
}

fn excludes(id: &str, patterns: &[&str]) -> bool {
    patterns.iter().all(|pattern| !id.contains(pattern))
}

pub(super) fn intrinsic_type(row: &ModRow) -> Option<String> {
    match row.domain {
        ITEM if row.id.starts_with("Synthesis") => Some("Synthesis".to_owned()),
        ITEM if row.family.get(1)?.contains("MatchedInfluencesTier") => {
            let tier: String = row.family[1].chars().filter(char::is_ascii_digit).collect();
            let (influence, _) = row.family.first()?.split_once("Influence")?;
            Some(format!("{tier}{influence}"))
        }
        FOSSIL => Some("DelveImplicit".to_owned()),
        _ => None,
    }
}

pub(super) fn line_prefix(id: &str) -> &str {
    if id.contains("EldritchImplicitUniquePresence") {
        "While a Unique Enemy is in your Presence, "
    } else if id.contains("EldritchImplicitPinnaclePresence") {
        "While a Pinnacle Atlas Boss is in your Presence, "
    } else {
        ""
    }
}
