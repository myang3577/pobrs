//! Display names of the cluster jewel enchantments in `ClusterJewels.lua`.

const SMALL: &[(&str, &str)] = &[
    ("4% increased maximum Life", "Life"),
    ("6% increased maximum Energy Shield", "Energy Shield"),
    ("6% increased maximum Mana", "Mana"),
    ("15% increased Armour", "Armour"),
    ("15% increased Evasion Rating", "Evasion"),
    (
        "+2% Chance to Block Attack Damage",
        "Chance to Block Attack Damage",
    ),
    (
        "2% Chance to Block Spell Damage",
        "Chance to Block Spell Damage",
    ),
    ("+15% to Fire Resistance", "Fire Resistance"),
    ("+15% to Cold Resistance", "Cold Resistance"),
    ("+15% to Lightning Resistance", "Lightning Resistance"),
    ("+12% to Chaos Resistance", "Chaos Resistance"),
    (
        "+4% chance to Suppress Spell Damage",
        "Chance to Suppress Spell Damage",
    ),
    ("+10 to Strength", "Strength"),
    ("+10 to Dexterity", "Dexterity"),
    ("+10 to Intelligence", "Intelligence"),
    (
        "6% increased Mana Reservation Efficiency of Skills",
        "Reservation Efficiency",
    ),
    ("2% increased Effect of your Curses", "Curse Effect"),
];

const MEDIUM: &[(&str, &str)] = &[
    ("12% increased Burning Damage", "Fire Damage over Time"),
    (
        "12% increased Chaos Damage over Time",
        "Chaos Damage over Time",
    ),
    (
        "12% increased Physical Damage over Time",
        "Physical Damage over Time",
    ),
    (
        "12% increased Cold Damage over Time",
        "Cold Damage over Time",
    ),
    ("10% increased Damage over Time", "Damage over Time"),
    (
        "10% increased Effect of Non-Damaging Ailments",
        "Effect of Non-Damaging Ailments",
    ),
    (
        "3% increased effect of Non-Curse Auras from your Skills",
        "Aura Effect (Legacy)",
    ),
    (
        "2% increased Effect of your Curses",
        "Curse Effect (Legacy)",
    ),
    (
        "10% increased Damage while affected by a Herald",
        "Damage while you have a Herald",
    ),
    (
        "Minions deal 10% increased Damage while you are affected by a Herald",
        "Minion Damage while you have a Herald",
    ),
    (
        "Exerted Attacks deal 20% increased Damage",
        "Exerted Attack Damage",
    ),
    ("15% increased Critical Strike Chance", "Critical Chance"),
    ("Minions have 12% increased maximum Life", "Minion Life"),
    ("10% increased Area Damage", "Area Damage"),
    ("10% increased Projectile Damage", "Projectile Damage"),
    ("12% increased Trap Damage", "Trap and Mine Damage"),
    ("12% increased Mine Damage", "Trap and Mine Damage"),
    ("12% increased Totem Damage", "Totem Damage"),
    ("12% increased Brand Damage", "Brand Damage"),
    (
        "Channelling Skills deal 12% increased Damage",
        "Channelling Skill Damage",
    ),
    ("6% increased Flask Effect Duration", "Flask Duration"),
    (
        "10% increased Life Recovery from Flasks",
        "Life and Mana recovery from Flasks",
    ),
    (
        "10% increased Mana Recovery from Flasks",
        "Life and Mana recovery from Flasks",
    ),
];

const LARGE: &[(&str, &str)] = &[
    (
        "Axe Attacks deal 12% increased Damage with Hits and Ailments",
        "Axe and Sword Damage",
    ),
    (
        "Sword Attacks deal 12% increased Damage with Hits and Ailments",
        "Axe and Sword Damage",
    ),
    (
        "Staff Attacks deal 12% increased Damage with Hits and Ailments",
        "Mace and Staff Damage",
    ),
    (
        "Mace or Sceptre Attacks deal 12% increased Damage with Hits and Ailments",
        "Mace and Staff Damage",
    ),
    (
        "Claw Attacks deal 12% increased Damage with Hits and Ailments",
        "Dagger and Claw Damage",
    ),
    (
        "Dagger Attacks deal 12% increased Damage with Hits and Ailments",
        "Dagger and Claw Damage",
    ),
    ("12% increased Damage with Bows", "Bow Damage"),
    (
        "12% increased Damage Over Time with Bow Skills",
        "Bow Damage",
    ),
    (
        "Wand Attacks deal 12% increased Damage with Hits and Ailments",
        "Wand Damage",
    ),
    (
        "12% increased Damage with Two Handed Weapons",
        "Damage with Two Handed Weapons",
    ),
    (
        "12% increased Attack Damage while Dual Wielding",
        "Attack Damage while Dual Wielding",
    ),
    (
        "12% increased Attack Damage while holding a Shield",
        "Attack Damage while holding a Shield",
    ),
    ("10% increased Attack Damage", "Attack Damage"),
    ("10% increased Spell Damage", "Spell Damage"),
    ("10% increased Elemental Damage", "Elemental Damage"),
    ("12% increased Physical Damage", "Physical Damage"),
    ("12% increased Fire Damage", "Fire Damage"),
    ("12% increased Lightning Damage", "Lightning Damage"),
    ("12% increased Cold Damage", "Cold Damage"),
    ("12% increased Chaos Damage", "Chaos Damage"),
    ("Minions deal 10% increased Damage", "Minion Damage"),
];

pub(super) fn small_passive_name(size_index: u32, stats: &[String]) -> &'static str {
    let skills = match size_index {
        0 => SMALL,
        1 => MEDIUM,
        _ => LARGE,
    };
    if stats.is_empty() {
        return "Nothingness";
    }
    skills
        .iter()
        .find(|(enchant, _)| stats.iter().any(|line| line.eq_ignore_ascii_case(enchant)))
        .map_or("Small Passive", |(_, name)| *name)
}
