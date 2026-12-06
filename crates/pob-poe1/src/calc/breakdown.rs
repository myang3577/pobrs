//! Opt-in breakdown of a player or main skill stat.

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::{CalcError, Poe1CalcOutput, Poe1GameData, defence, offence, setup};

/// Calculated stats for which the breakdown API can report modifiers.
pub const SUPPORTED_BREAKDOWN_STATS: &[&str] = &[
    "Str",
    "Dex",
    "Int",
    "Life",
    "Mana",
    "EnergyShield",
    "Armour",
    "Evasion",
    "Ward",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "SpellBlockChance",
    "SpellSuppressionChance",
    "MovementSpeedMod",
    "Speed",
    "CritChance",
    "CritMultiplier",
    "Accuracy",
    "AverageDamage",
    "TotalDPS",
];

/// Calculates the modifier breakdown for a supported `mainOutput` stat.
///
/// Returns `Ok(None)` for an unsupported stat or an absent numeric output.
///
/// # Errors
///
/// Returns the calculation setup error if a supported stat cannot be evaluated.
pub fn stat_breakdown(
    build: &BuildDocument,
    data: &Poe1GameData<'_>,
    stat_key: &str,
) -> Result<Option<StatBreakdown>, CalcError> {
    if !SUPPORTED_BREAKDOWN_STATS.contains(&stat_key) {
        return Ok(None);
    }
    let mut env = setup::build_env(build, data.tree, data.data, data.constants)?;
    let mut out = Poe1CalcOutput::default();
    let mut breakdown = StatBreakdown::new(stat_key);
    if matches!(
        stat_key,
        "Speed" | "CritChance" | "CritMultiplier" | "Accuracy" | "AverageDamage" | "TotalDPS"
    ) {
        defence::calculate(&mut env, &mut out);
        offence::breakdown(&env, &mut out, &mut breakdown);
    } else {
        defence::calculate_with(&mut env, &mut out, |stage, env| {
            capture_defence(&mut breakdown, stat_key, stage, env);
        });
    }
    Ok(out.stats.get(stat_key).map(|&value| {
        breakdown.final_value = value;
        breakdown
    }))
}

pub(super) enum DefenceStage<'a> {
    Attribute(&'a str),
    Pools,
    Resistance(&'a [&'a str], &'a [&'a str]),
    Primary {
        armour_conversion: f64,
        es_conversion: f64,
    },
    AttackBlock,
    SpellBlock,
    Suppression,
    Movement,
}

fn capture_defence(
    b: &mut StatBreakdown,
    key: &str,
    stage: DefenceStage<'_>,
    env: &setup::Env<'_>,
) {
    let cfg = EvalConfig::default();
    let db = &env.db;
    match (key, stage) {
        (_, DefenceStage::Attribute(name)) if key == name => b.add_scaled(db, &[name], &cfg),
        ("Life", DefenceStage::Pools) if db.flag(&["ChaosInoculation"], &cfg) => {
            b.set_override("Life", 1.0, "Chaos Inoculation");
        }
        ("Life" | "Mana", DefenceStage::Pools) => {
            b.add_scaled(db, &[key], &cfg);
            let conversion = if key == "Life" {
                b.add_query(db, ModType::Override, &[key], &cfg);
                "LifeConvertToEnergyShield"
            } else {
                "ManaConvertToArmour"
            };
            b.add_entries(db, ModType::Base, &[conversion], &cfg);
        }
        (_, DefenceStage::Resistance(names, caps)) if names.first() == Some(&key) => {
            b.add_scaled(db, names, &cfg);
            b.add_query(db, ModType::Override, &[key], &cfg);
            b.add_entries(db, ModType::Base, caps, &cfg);
            b.add_entries(db, ModType::Override, &caps[..1], &cfg);
        }
        (
            "EnergyShield" | "Armour" | "Evasion" | "Ward",
            DefenceStage::Primary {
                armour_conversion,
                es_conversion,
            },
        ) => {
            defence::primary_breakdown(b, env, key);
            let converted = match key {
                "Armour" => armour_conversion,
                "EnergyShield" => es_conversion,
                _ => 0.0,
            };
            b.add_post_scaling(key, converted, "Conversion");
        }
        ("BlockChance" | "SpellBlockChance", DefenceStage::AttackBlock) => {
            if key == "BlockChance" || db.flag(&["SpellBlockChanceIsBlockChance"], &cfg) {
                attack_block(b, env, &cfg);
            }
        }
        ("SpellBlockChance", DefenceStage::SpellBlock) => {
            if !db.flag(&["SpellBlockChanceIsBlockChance"], &cfg) {
                b.add_query(db, ModType::Base, &[key], &cfg);
                add_block_scale(b, db, &cfg);
                let cap = if db.flag(&["SpellBlockChanceMaxIsBlockChanceMax"], &cfg) {
                    "BlockChanceMax"
                } else {
                    "SpellBlockChanceMax"
                };
                b.add_entries(db, ModType::Base, &[cap], &cfg);
            }
        }
        ("SpellSuppressionChance", DefenceStage::Suppression) => {
            b.add_query(db, ModType::Base, &[key], &cfg);
            b.add_query(db, ModType::Override, &[key], &cfg);
        }
        ("MovementSpeedMod", DefenceStage::Movement) => {
            let names = &["MovementSpeed"];
            b.add_base(names[0], 1.0, "Base");
            b.add_query(db, ModType::Inc, names, &cfg);
            b.add_query(db, ModType::More, names, &cfg);
            b.add_query(db, ModType::Override, names, &cfg);
        }
        _ => {}
    }
}

fn attack_block(b: &mut StatBreakdown, env: &setup::Env<'_>, cfg: &EvalConfig) {
    let db = &env.db;
    let replace = &["ReplaceShieldBlock"];
    b.add_entries(db, ModType::Override, replace, cfg);
    if let Some(value) = db.override_val(replace, cfg).and_then(|v| v.as_number()) {
        b.base_total += value;
    } else {
        for slot in ["Weapon 2", "Weapon 3"] {
            if let Some(defences) = env.item(slot).and_then(|item| item.defences) {
                b.add_base("BlockChance", defences.block, &item_source(env, slot));
            }
        }
    }
    b.add_query(db, ModType::Base, &["BlockChance"], cfg);
    add_block_scale(b, db, cfg);
    b.add_entries(db, ModType::Base, &["BlockChanceMax"], cfg);
}

fn add_block_scale(b: &mut StatBreakdown, db: &dyn ModStore, cfg: &EvalConfig) {
    for kind in [ModType::Inc, ModType::More] {
        b.add_query(db, kind, &["BlockChance"], cfg);
    }
}

pub(super) fn item_source(env: &setup::Env<'_>, slot: &str) -> String {
    let name = env
        .db
        .state
        .items
        .get(slot)
        .map_or(slot, |item| item.name.as_str());
    format!("Item:{name}")
}
