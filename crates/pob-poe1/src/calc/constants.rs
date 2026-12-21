//! Base character modifiers from `CalcSetup.initModDB` and `Data/Misc.lua`.

use pob_core::mod_db::{
    KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag, PerStatTag,
};

use super::config::Config;
use crate::mod_parser::ModParser;

const SOURCE: &str = "Base";
const MAX_RESIST: f64 = 75.0;
const ELEMENTS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];
/// `mana_regeneration_rate_per_minute_%` / 60 / 100.
const MANA_REGEN_BASE: f64 = 105.0 / 60.0 / 100.0;

fn add(db: &mut ModDB<'_>, name: &str, mod_type: ModType, value: f64, tag: Option<ModTag>) {
    let mut m = Mod::number(name, mod_type, value).with_source(SOURCE);
    m.tags.extend(tag);
    db.add_mod(m);
}

fn per_level(base: f64) -> ModTag {
    ModTag::Multiplier(MultiplierTag {
        var: "Level".to_owned(),
        base,
        ..MultiplierTag::default()
    })
}

fn per_charge(var: &str) -> ModTag {
    ModTag::multiplier(var)
}

/// Seeds the maximum leech rate and instance caps (`CalcSetup.lua`).
fn seed_leech_caps(db: &mut ModDB<'_>) {
    for (resource, rate) in [("Life", 20.0), ("Mana", 20.0), ("EnergyShield", 10.0)] {
        add(
            db,
            &format!("Max{resource}LeechRate"),
            ModType::Base,
            rate,
            None,
        );
        add(
            db,
            &format!("Max{resource}LeechInstance"),
            ModType::Base,
            10.0,
            None,
        );
    }
}

/// Seeds the constants that the player and its minions have (`calcs.initModDB`).
pub(super) fn seed_actor(db: &mut ModDB<'_>) {
    for (name, value) in [
        ("CritChanceCap", 100.0),
        ("ArmourAppliesToPhysicalDamageTaken", 100.0),
        ("ActiveTotemLimit", 1.0),
        ("BleedStacksMax", 1.0),
        ("ImpaleStacksMax", 5.0),
        ("BlockChanceMax", MAX_RESIST),
        ("SpellBlockChanceMax", MAX_RESIST),
        ("SpellDodgeChanceMax", MAX_RESIST),
        ("ChargeDuration", 10.0),
        ("PowerChargesMax", 3.0),
        ("FrenzyChargesMax", 3.0),
        ("EnduranceChargesMax", 3.0),
        ("InspirationChargesMax", 5.0),
        ("BloodChargesMax", 5.0),
        ("TrapThrowingTime", 0.6),
        ("MineLayingTime", 0.3),
        ("WarcryCastTime", 0.8),
        ("TotemPlacementTime", 0.6),
        ("BallistaPlacementTime", 0.5),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    for element in ELEMENTS {
        for prefix in ["", "Totem"] {
            let name = format!("{prefix}{element}ResistMax");
            add(db, &name, ModType::Base, MAX_RESIST, None);
        }
    }
    seed_leech_caps(db);
}

/// Seeds the effects of the conditions of a minion.
pub(super) fn seed_minion_conditions(db: &mut ModDB<'_>) {
    for (flag, condition) in [
        ("Onslaught", "Onslaught"),
        ("UnholyMight", "UnholyMight"),
        ("ChaoticMight", "ChaoticMight"),
        ("Fortify", "Fortify"),
        ("Fortified", "Fortified"),
        ("Tailwind", "Tailwind"),
        ("Adrenaline", "Adrenaline"),
        ("Fanaticism", "Fanaticism"),
        ("Convergence", "Convergence"),
        ("LuckyHits", "LuckyHits"),
        ("Blind", "Blinded"),
        ("Chill", "Chilled"),
        ("Freeze", "Frozen"),
    ] {
        let tag = ModTag::condition(condition);
        db.add_mod(Mod::flag(flag).with_source(SOURCE).with_tag(tag));
    }
    let conditional = |name: &str, kind: ModType, value: f64, condition: &str| {
        Mod::number(name, kind, value)
            .with_source(SOURCE)
            .with_tag(ModTag::condition(condition))
    };
    db.add_list(&[
        conditional("MovementSpeed", ModType::Inc, -30.0, "Maimed"),
        conditional("DamageTaken", ModType::Inc, 10.0, "Intimidated").with_flags(ModFlags::ATTACK),
        conditional("DamageTaken", ModType::Inc, 10.0, "Unnerved").with_flags(ModFlags::SPELL),
        conditional("Damage", ModType::More, -10.0, "Debilitated"),
        conditional("MovementSpeed", ModType::More, -20.0, "Debilitated"),
        conditional("PhysicalDamageReduction", ModType::Base, -15.0, "Crushed"),
    ]);
    seed_malignant_madness(db);
}

/// Seeds attributes, pools, resistances, and charge effects.
pub(super) fn seed(db: &mut ModDB<'_>, attributes: [u32; 3], level: u32, config: &Config) {
    seed_actor(db);
    db.state.set_multiplier("Level", f64::from(level));
    for (name, value) in ["Str", "Dex", "Int"].into_iter().zip(attributes) {
        add(db, name, ModType::Base, f64::from(value), None);
    }
    add(db, "Life", ModType::Base, 12.0, Some(per_level(38.0)));
    add(db, "Mana", ModType::Base, 6.0, Some(per_level(34.0)));
    add(
        db,
        "ManaRegen",
        ModType::Base,
        MANA_REGEN_BASE,
        Some(per_stat("Mana")),
    );
    add(db, "Evasion", ModType::Base, 15.0, None);
    add(db, "Accuracy", ModType::Base, 2.0, Some(per_level(-2.0)));
    add(db, "CritMultiplier", ModType::Base, 50.0, None);
    add(
        db,
        "DotMultiplier",
        ModType::Base,
        50.0,
        Some(ModTag::condition("CriticalStrike")),
    );
    add(db, "ProjectileCount", ModType::Base, 1.0, None);
    add(db, "TinctureLimit", ModType::Base, 1.0, None);
    for element in ELEMENTS {
        add(
            db,
            &format!("{element}Resist"),
            ModType::Base,
            config.resistance_penalty(),
            None,
        );
        let totem = if element == "Chaos" { 20.0 } else { 40.0 };
        add(
            db,
            &format!("Totem{element}Resist"),
            ModType::Base,
            totem,
            None,
        );
    }
    seed_charges(db);
    seed_dual_wield(db);
    seed_malignant_madness(db);
    db.add_mod(
        moving_enemy_bleed_damage()
            .with_tag(ModTag::not_condition("NoExtraBleedDamageToMovingEnemy")),
    );
    db.add_mod(
        Mod::flag("Condition:BloodStance")
            .with_source(SOURCE)
            .with_tag(ModTag::not_condition("SandStance")),
    );
    db.add_mod(
        Mod::flag("Condition:PrideMinEffect")
            .with_source(SOURCE)
            .with_tag(ModTag::not_condition("PrideMaxEffect")),
    );
}

/// Malignant Madness of the character (`CalcSetup.lua:86`).
fn seed_malignant_madness(db: &mut ModDB<'_>) {
    for (name, mod_type) in [("Damage", ModType::More), ("ActionSpeed", ModType::Inc)] {
        db.add_mod(
            Mod::number(name, mod_type, -10.0)
                .with_source(SOURCE)
                .with_tag(ModTag::condition("MalignantMadness")),
        );
    }
}

/// Bleeding deals more damage to a moving enemy (`CalcSetup.lua`, `CalcPerform.lua:1233`).
pub(super) fn moving_enemy_bleed_damage() -> Mod {
    Mod::number("Damage", ModType::More, 200.0)
        .with_source(SOURCE)
        .with_keyword_flags(KeywordFlags::BLEED)
        .with_tag(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Moving".to_owned()),
            neg: false,
        })
}

fn seed_dual_wield(db: &mut ModDB<'_>) {
    let dw = ModTag::condition("DualWielding");
    let no_block = ModTag::not_condition("NoInherentBlock");
    for (doubled, speed, block) in [(false, 10.0, 20.0), (true, 20.0, 40.0)] {
        let speed_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingSpeed".to_owned(),
            neg: !doubled,
        };
        let block_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingBlock".to_owned(),
            neg: !doubled,
        };
        db.add_mod(
            Mod::number("Speed", ModType::More, speed)
                .with_source(SOURCE)
                .with_flags(ModFlags::ATTACK)
                .with_tag(dw.clone())
                .with_tag(speed_tag),
        );
        db.add_mod(
            Mod::number("BlockChance", ModType::Base, block)
                .with_source(SOURCE)
                .with_tag(dw.clone())
                .with_tag(no_block.clone())
                .with_tag(block_tag),
        );
    }
}

fn per_stat(stat: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        div: Some(1.0),
        ..PerStatTag::default()
    })
}

fn seed_charges(db: &mut ModDB<'_>) {
    add(db, "MaximumRage", ModType::Base, 30.0, None);
    add(db, "MaximumFortification", ModType::Base, 20.0, None);
    add(db, "Multiplier:IntensityLimit", ModType::Base, 3.0, None);
    for (name, value) in [
        ("PerBrutalTripleDamageChance", 3.0),
        ("PerAfflictionAilmentDamage", 8.0),
        ("PerAfflictionNonDamageEffect", 8.0),
        ("PerAbsorptionElementalEnergyShieldRecoup", 12.0),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    for element in ["Cold", "Lightning"] {
        let gain = format!("PhysicalDamageGainAs{element}");
        add(
            db,
            &gain,
            ModType::Base,
            4.0,
            Some(per_charge("BrineCharge")),
        );
    }
    add(db, "TrapThrowCount", ModType::Base, 1.0, None);
    add(db, "MineThrowCount", ModType::Base, 1.0, None);
    add(db, "ActiveBrandLimit", ModType::Base, 3.0, None);
    db.add_mod(
        Mod::flag("Fortified")
            .with_source(SOURCE)
            .with_tag(ModTag::condition("Fortified")),
    );
    add(
        db,
        "CritChance",
        ModType::Inc,
        50.0,
        Some(per_charge("PowerCharge")),
    );
    db.add_mod(
        Mod::number("Speed", ModType::Inc, 4.0)
            .with_source(SOURCE)
            .with_flags(ModFlags::ATTACK)
            .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    db.add_mod(
        Mod::number("Speed", ModType::Inc, 4.0)
            .with_source(SOURCE)
            .with_flags(ModFlags::CAST)
            .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    add(
        db,
        "Damage",
        ModType::More,
        4.0,
        Some(per_charge("FrenzyCharge")),
    );
    add(
        db,
        "PhysicalDamageReduction",
        ModType::Base,
        4.0,
        Some(per_charge("EnduranceCharge")),
    );
    add(
        db,
        "ElementalDamageReduction",
        ModType::Base,
        4.0,
        Some(per_charge("EnduranceCharge")),
    );
}

/// Adds the bandit reward (`bandit` config value).
pub(super) fn add_bandit(db: &mut ModDB<'_>, bandit: &str) {
    match bandit {
        "Alira" => add(db, "ElementalResist", ModType::Base, 15.0, None),
        "Kraityn" => add(db, "MovementSpeed", ModType::Inc, 8.0, None),
        "Oak" => add(db, "Life", ModType::Base, 40.0, None),
        _ => add(db, "ExtraPoints", ModType::Base, 1.0, None),
    }
}

/// A pantheon god: config value, name of the first soul (the mod source), and every soul mod line.
type God = (&'static str, &'static str, &'static [&'static str]);

const GODS: &[God] = &[
    (
        "TheBrineKing",
        "Soul of the Brine King",
        &[
            "You cannot be Stunned if you've been Stunned or Blocked a Stunning Hit in the past 2 seconds",
            "30% increased Stun and Block Recovery",
            "100% chance to Avoid being Frozen",
            "50% reduced Effect of Chill on you",
        ],
    ),
    (
        "Arakaali",
        "Soul of Arakaali",
        &[
            "10% reduced Damage taken from Damage Over Time",
            "20% increased Recovery rate of Life and Energy Shield if you've stopped taking Damage Over Time Recently",
            "Debuffs on you expire 20% faster",
            "+40% Chaos Resistance against Damage Over Time",
        ],
    ),
    (
        "Solaris",
        "Soul of Solaris",
        &[
            "6% additional Physical Damage Reduction while there is only one Enemy within 6 metres",
            "20% chance to take 50% less Area Damage from Hits",
            "8% reduced Elemental Damage taken if you haven't been Hit Recently",
            "Take no Extra Damage from Critical Strikes if you have taken a Critical Strike Recently",
            "50% chance to avoid Ailments from Critical Strikes",
        ],
    ),
    (
        "Lunaris",
        "Soul of Lunaris",
        &[
            "1% additional Physical Damage Reduction for each Enemy within 6 metres, up to 8%",
            "1% increased Movement Speed for each Enemy within 6 metres, up to 8%",
            "10% chance to avoid Projectiles",
            "6% reduced Elemental Damage taken if you have been Hit Recently",
            "Avoid Projectiles that have Chained",
        ],
    ),
    (
        "Abberath",
        "Soul of Abberath",
        &[
            "60% less Duration of Ignite on You",
            "Unaffected by Burning Ground",
            "10% increased Movement Speed while on Burning Ground",
        ],
    ),
    (
        "Gruthkul",
        "Soul of Gruthkul",
        &[
            "1% additional Physical Damage Reduction for each Hit you've taken Recently up to a maximum of 5%",
            "Enemies that have Hit you with an Attack Recently have 8% reduced Attack Speed",
        ],
    ),
    (
        "Yugul",
        "Soul of Yugul",
        &[
            "You and your Minions prevent +50% of Reflected Damage",
            "50% chance to Reflect Hexes",
            "30% reduced Effect of Curses on you",
        ],
    ),
    (
        "Shakari",
        "Soul of Shakari",
        &[
            "50% less Duration of Poisons on You",
            "You cannot be Poisoned while there are at least 3 Poisons on you",
            "5% reduced Chaos Damage taken",
            "25% reduced Chaos Damage over Time taken while on Caustic Ground",
        ],
    ),
    (
        "Tukohama",
        "Soul of Tukohama",
        &[
            "3% additional Physical Damage Reduction per second you've been stationary, up to a maximum of 9%",
            "Regenerate 2% of Life per second while stationary",
        ],
    ),
    (
        "Ralakesh",
        "Soul of Ralakesh",
        &[
            "25% reduced Physical Damage over Time taken while moving",
            "Moving while Bleeding doesn't cause you to take extra Damage",
            "Corrupted Blood cannot be inflicted on you if you have at least 5 Corrupted Blood Debuffs on you",
        ],
    ),
    (
        "Garukhan",
        "Soul of Garukhan",
        &[
            "60% reduced Effect of Shock on you",
            "Cannot be Blinded",
            "You cannot be Maimed",
        ],
    ),
    (
        "Ryslatha",
        "Soul of Ryslatha",
        &[
            "Life Flasks gain 3 Charges every 3 seconds if you haven't used a Life Flask Recently",
            "60% increased Life Recovery from Flasks used when on Low Life",
            "Enemies you've Hit Recently have 50% reduced Life Regeneration rate",
        ],
    ),
];

/// Adds the mods of the selected major and minor pantheon gods.
pub(super) fn add_pantheons(
    db: &mut ModDB<'_>,
    config: &Config,
    major: Option<&str>,
    minor: Option<&str>,
    parser: &ModParser,
) {
    for (key, fallback) in [("pantheonMajorGod", major), ("pantheonMinorGod", minor)] {
        let selected = config.text(key).or(fallback).unwrap_or("None");
        let Some((_, soul, lines)) = GODS.iter().find(|(name, _, _)| *name == selected) else {
            continue;
        };
        let source = format!("Pantheon:{soul}");
        for line in *lines {
            let result = parser.parse_line(line).with_source(&source);
            if result.is_complete() {
                for m in result.mods {
                    db.add_mod(m);
                }
            }
        }
    }
}
