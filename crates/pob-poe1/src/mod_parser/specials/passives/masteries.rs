//! Lines of masteries and of the Ascendant.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, flag, inc, max, more};
use crate::mod_parser::skill_type::BRAND;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::defend;
use crate::mod_parser::tag::{
    cond, distance_ramp, enemy_cond, not_cond, skill_type, stat_at_least,
};

pub(super) static MASTERIES: &[Special] = &[
    // Masteries
    (
        "hits have (%d+)%% chance to treat enemy monster elemental resistance values as inverted",
        |c| vec![base("HitsInvertEleResChance", c.num(1) / 100.0)],
    ),
    (
        "off hand accuracy is equal to main hand accuracy while wielding a sword",
        |_| vec![flag("Condition:OffHandAccuracyIsMainHandAccuracy").tag(cond("UsingSword"))],
    ),
    ("(%d+)%% increased accuracy rating at close range", |c| {
        vec![inc("AccuracyVsEnemy", c.num(1)).tag(cond("AtCloseRange"))]
    }),
    ("(%d+)%% more accuracy rating at close range", |c| {
        vec![more("AccuracyVsEnemy", c.num(1)).tag(cond("AtCloseRange"))]
    }),
    (
        "(%d+)%% increased accuracy rating against unique enemies",
        |c| vec![inc("AccuracyVsEnemy", c.num(1)).tag(enemy_cond("RareOrUnique"))],
    ),
    ("(%d+)%% more accuracy rating against unique enemies", |c| {
        vec![more("AccuracyVsEnemy", c.num(1)).tag(enemy_cond("RareOrUnique"))]
    }),
    ("(%d+)%% chance to defend with (%d+)%% of armour", |c| {
        defend(c.num(1), c.num(2))
    }),
    (
        "defend with (%d+)%% of armour while not on low energy shield",
        |c| vec![max("ArmourDefense", c.num(1) - 100.0).tag(not_cond("LowEnergyShield"))],
    ),
    (
        "(%d+)%% increased armour and energy shield from equipped body armour if equipped helmet, gloves and boots all have armour and energy shield",
        |c| {
            vec![
                inc("Body ArmourESAndArmour", c.num(1))
                    .tag(stat_at_least("ArmourOnGloves", 1.0))
                    .tag(stat_at_least("EnergyShieldOnGloves", 1.0))
                    .tag(stat_at_least("ArmourOnHelmet", 1.0))
                    .tag(stat_at_least("EnergyShieldOnHelmet", 1.0))
                    .tag(stat_at_least("ArmourOnBoots", 1.0))
                    .tag(stat_at_least("EnergyShieldOnBoots", 1.0)),
            ]
        },
    ),
    (
        "brands have (%d+)%% increased area of effect if (%d+)%% of attached duration expired",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1))
                    .tag(cond("BrandLastHalf"))
                    .tag(skill_type(BRAND)),
            ]
        },
    ),
    ("corrupted blood cannot be inflicted on you", |_| {
        vec![flag("CorruptedBloodImmune")]
    }),
    ("you cannot be hindered", |_| vec![flag("HinderImmune")]),
    ("immune to hinder", |_| vec![flag("HinderImmune")]),
    ("you cannot be maimed", |_| vec![flag("MaimImmune")]),
    ("you cannot be impaled", |_| vec![flag("ImpaleImmune")]),
    // Exerted Attacks
    ("exerted attacks deal (%d+)%% increased damage", |c| {
        vec![inc("ExertIncrease", c.num(1)).flags(MF::ATTACK)]
    }),
    (
        "exerted attacks have (%d+)%% chance to deal double damage",
        |c| vec![base("ExertDoubleDamageChance", c.num(1)).flags(MF::ATTACK)],
    ),
    // Ascendant
    ("grants (%d+) passive skill points?", |c| {
        vec![base("ExtraPoints", c.num(1))]
    }),
    (
        "can allocate passives from the %a+'s starting point",
        |_| Vec::new(),
    ),
    (
        "projectiles gain damage as they travel farther, dealing up to (%d+)%% increased damage with hits to targets",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::HIT | MF::PROJECTILE)
                    .tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
            ]
        },
    ),
    ("(%d+)%% chance to gain elusive on kill", |_| {
        vec![flag("Condition:CanBeElusive")]
    }),
    (
        "immun[ei]t?y? to elemental ailments while on consecrated ground",
        |_| vec![flag("ElementalAilmentImmune").tag(cond("OnConsecratedGround"))],
    ),
];
