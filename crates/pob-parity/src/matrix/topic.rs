//! Ledger file of a case.

use super::case::{MatrixCase, VARIATIONS};

/// Topic of the modifier lines that contain one of the words. The first match wins.
const MOD_TOPICS: [(&str, &[&str]); 24] = [
    ("anoints", &["allocates "]),
    (
        "tree-and-jewels",
        &["passive", "allocate", "jewel", "keystone"],
    ),
    ("sockets", &["socket"]),
    ("flasks", &["flask", "charm", "tincture", "elixir"]),
    (
        "minions",
        &[
            "minion",
            "zombie",
            "skeleton",
            "spectre",
            "golem",
            "companion",
            "spirits",
            "relic",
            "guardian",
        ],
    ),
    (
        "totems-traps-brands",
        &["totem", "ballista", "trap", "mine", "brand", "grenade"],
    ),
    ("warcries-banners", &["warcr", "cry", "exert", "banner"]),
    ("curses-marks", &["curse", "hex", "mark", "doom"]),
    (
        "auras-buffs",
        &[
            "aura",
            "herald",
            "reserve",
            "reservation",
            "buff",
            "link",
            "onslaught",
            "spirit",
            "offering",
        ],
    ),
    ("charges", &["charge"]),
    ("leech", &["leech"]),
    (
        "recovery",
        &[
            "regenerat",
            "recover",
            "recoup",
            "recharge",
            "gain # life",
            "gain # mana",
        ],
    ),
    (
        "ailments",
        &[
            "ignit",
            "shock",
            "chill",
            "freeze",
            "freezing",
            "frozen",
            "bleed",
            "poison",
            "ailment",
            "scorch",
            "brittle",
            "sap",
            "burn",
            "electrocut",
            "impale",
            "wither",
        ],
    ),
    ("critical-hits", &["critical"]),
    (
        "block-evade",
        &["block", "suppress", "dodge", "evade", "parr", "deflect"],
    ),
    (
        "stun-fortify",
        &[
            "stun",
            "knock",
            "fortif",
            "daze",
            "maim",
            "blind",
            "intimidat",
            "unnerve",
        ],
    ),
    ("resistances", &["resist", "exposure", "penetrat"]),
    (
        "defences",
        &["armour", "evasion", "energy shield", "ward", "taken"],
    ),
    (
        "attributes",
        &[
            "strength",
            "dexterity",
            "intelligence",
            "attribute",
            "devotion",
            "tribute",
        ],
    ),
    (
        "skill-gems",
        &[
            "level of",
            "grants",
            "trigger",
            "supported",
            "cooldown",
            "duration",
            "quality",
        ],
    ),
    (
        "area-projectiles",
        &[
            "area",
            "projectile",
            "chain",
            "pierce",
            "arrow",
            "fork",
            "bolt",
        ],
    ),
    ("speed", &["speed"]),
    ("damage", &["damage", "accuracy", "dps", "convert"]),
    ("life-mana-cost", &["life", "mana", "cost", "rage"]),
];

/// Option name prefixes of a topic.
const OPTION_TOPICS: [(&str, &[&str]); 4] = [
    ("map", &["Map", "multiplierMap", "PvP", "multiplierPvp"]),
    ("enemy", &["enemy", "conditionEnemy", "multiplierEnemy"]),
    ("conditions", &["condition", "multiplier"]),
    ("quests", &["quest"]),
];

const OTHER: &str = "other";

fn mod_topic(name: &str) -> &'static str {
    let name = name.to_lowercase();
    MOD_TOPICS
        .iter()
        .find(|(_, words)| words.iter().any(|word| name.contains(word)))
        .map_or(OTHER, |(topic, _)| *topic)
}

fn option_topic(name: &str) -> &'static str {
    OPTION_TOPICS
        .iter()
        .find(|(_, prefixes)| prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .map_or(OTHER, |(topic, _)| *topic)
}

/// Returns the first replaced item slot.
fn slot_topic(case: &MatrixCase) -> String {
    let slot = case
        .regions()
        .find(|(_, text)| text.contains("<Item "))
        .map_or(OTHER, |(region, _)| region);
    let name = slot.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    name.to_lowercase().replace(' ', "-")
}

/// Returns the path of the ledger file of a case, without extension: `<game>/<kind>/<topic>`, or
/// `<game>/variations/<kind>`.
pub(super) fn ledger_file(case: &MatrixCase) -> String {
    let game = case.id.split('/').next().unwrap_or_default();
    let kind = case.kind();
    if kind.starts_with(VARIATIONS) {
        return format!("{game}/{kind}");
    }
    let name = case.name();
    let first = name.split('/').next().unwrap_or_default();
    let topic = match kind {
        "mods" => mod_topic(name).to_owned(),
        "config" => option_topic(name).to_owned(),
        "skills" => format!("{first}-{}", case.base),
        "tree" => first.to_owned(),
        _ => slot_topic(case),
    };
    format!("{game}/{kind}/{topic}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::case::Change;

    fn case(id: &str, base: &str, set: &[(&str, &str)]) -> MatrixCase {
        MatrixCase {
            id: id.to_owned(),
            base: base.to_owned(),
            line: None,
            change: Change::Regions(
                set.iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
            ),
            output: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn splits_the_ledger_by_game_kind_and_topic() {
        let topics = [
            (
                case("poe1/mods/#% increased Minion Damage", "spell", &[]),
                "poe1/mods/minions",
            ),
            (
                case("poe1/mods/Unclassified", "spell", &[]),
                "poe1/mods/other",
            ),
            (
                case("poe2/config/conditionEnemyBlinded", "bow", &[]),
                "poe2/config/enemy",
            ),
            (
                case("poe1/skills/active/Arc", "spell", &[]),
                "poe1/skills/active-spell",
            ),
            (
                case("poe2/tree/keystone/Pain Attunement", "bow", &[]),
                "poe2/tree/keystone",
            ),
            (
                case(
                    "poe1/uniques/Abyssus",
                    "melee",
                    &[("Helmet", "<Item id=\"3\"></Item>"), ("Weapon 2", "")],
                ),
                "poe1/uniques/helmet",
            ),
            (
                case(
                    "poe1/uniques/Berek's Grip",
                    "bow",
                    &[("Ring 1", "<Item id=\"8\"></Item>")],
                ),
                "poe1/uniques/ring",
            ),
            (
                case("poe2/variations/skills/wS-S5R5EYZfC/swap", "x", &[]),
                "poe2/variations/skills",
            ),
        ];
        for (case, file) in topics {
            assert_eq!(ledger_file(&case), file);
        }
    }
}
