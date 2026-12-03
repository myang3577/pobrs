//! Config set inputs (`ConfigOptions.lua` upstream): quest rewards, custom mods, conditions,
//! charges, enemy defaults, and common `PoE` 2 buff effects.

mod charges;
mod enemy;

use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;

pub(super) use self::charges::emit_charges;
use super::setup::Env;

/// Quest rewards that are on by default: config key and the reward line.
const DEFAULT_QUESTS: &[(&str, &str)] = &[
    ("questAct 1ClearfellBeira", "+10% to Cold Resistance"),
    ("questAct 1FreythornKing In The Mists", "+30 to Spirit"),
    ("questAct 1Ogham ManorCandlemass", "+20 to maximum Life"),
    (
        "questAct 2Spires of DesharSisters of Garukhan Shrine",
        "+10% to Lightning Resistance",
    ),
    ("questAct 3Azak BogIgnagduk", "+30 to Spirit"),
    (
        "questAct 3Jiquani's MachinariumBlackjaw",
        "+10% to Fire Resistance",
    ),
    (
        "questAct 4Eye of HinekoraSilent Hall",
        "5% increased Maximum Mana",
    ),
    (
        "questInterlude 2Khari CrossingMolten Shrine",
        "5% increased maximum Life",
    ),
    ("questInterlude 3Kriar VillageLythara", "+40 to Spirit"),
];

/// Charge types with a `use<Name>Charges` input: input name part, multiplier name.
const CHARGES: &[(&str, &str)] = &[
    ("Power", "PowerCharge"),
    ("Frenzy", "FrenzyCharge"),
    ("Endurance", "EnduranceCharge"),
];

/// Typed lookup of the inputs of one config set.
#[derive(Debug, Default)]
pub(super) struct ConfigView {
    numbers: HashMap<String, f64>,
    bools: HashMap<String, bool>,
    strings: HashMap<String, String>,
}

impl ConfigView {
    /// Reads the inputs of `set`.
    pub(super) fn new(set: Option<&ConfigSet>) -> Self {
        let mut view = Self::default();
        for input in set.into_iter().flat_map(|set| &set.inputs) {
            match input {
                ConfigInput::Number { name, value } => {
                    view.numbers.insert(name.clone(), *value);
                }
                ConfigInput::Bool { name, value } => {
                    view.bools.insert(name.clone(), *value);
                }
                ConfigInput::Text { name, value } => {
                    view.strings.insert(name.clone(), value.clone());
                }
            }
        }
        if let Some(text) = set.and_then(ConfigSet::effective_custom_mods) {
            view.strings.insert("customMods".to_owned(), text);
        }
        view
    }

    /// Returns a number input.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }

    /// Returns a boolean input. A missing input is `None`.
    pub(super) fn flag(&self, name: &str) -> Option<bool> {
        self.bools.get(name).copied()
    }

    /// Returns a text input.
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.strings.get(name).map(String::as_str)
    }
}

/// Applies the config inputs (quests, custom mods, conditions, enemy defaults, and charges).
pub(super) fn apply_config(env: &mut Env, constants: Option<&GameConstantsBundle>) {
    apply_quests(env);
    apply_custom_mods(env);
    apply_conditions(env);
    enemy::apply_enemy_config(env, constants);
    apply_charges(env);
}

/// Applies buff and enemy debuff effects after passive, item, custom, and persistent skill mods.
pub(super) fn apply_buff_effects(env: &mut Env) {
    apply_onslaught(env);
    apply_consecrated_ground(env);
    apply_unholy_might(env);
    apply_rage(env);
    enemy::apply_enemy_debuffs(env);
}

fn apply_quests(env: &mut Env) {
    for (key, line) in DEFAULT_QUESTS {
        if env.config.flag(key) != Some(false) {
            add_lines(env, line, "Quest");
        }
    }
    let chosen: Vec<String> = env
        .config
        .strings
        .iter()
        .filter(|(name, _)| name.starts_with("quest"))
        .map(|(_, value)| value.clone())
        .collect();
    for value in chosen {
        add_lines(env, &value, "Quest");
    }
}

fn apply_custom_mods(env: &mut Env) {
    let Some(text) = env.config.strings.get("customMods").cloned() else {
        return;
    };
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('/'))
    {
        env.add_line(line, "Config");
    }
}

/// Adds every line of a multi-line config value, except the `None` choice.
fn add_lines(env: &mut Env, text: &str, source: &str) {
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "None")
    {
        env.add_line(line, source);
    }
}

fn apply_enemy_conditions(env: &mut Env) {
    let enemy_conditions: Vec<(String, bool)> = env
        .config
        .bools
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix("conditionEnemy")?.to_owned(), *value)))
        .collect();
    for (name, value) in enemy_conditions {
        env.enemy_db.state.set_condition(&name, value);
        if !value {
            continue;
        }
        let implied = match name.as_str() {
            "Shocked" => Some("ShockedConfig"),
            "Electrocuted" => Some("Immobilised"),
            "OnShockedGround" => Some("Shocked"),
            "Ignited" => Some("Burning"),
            _ => None,
        };
        if let Some(cond) = implied {
            env.enemy_db.state.set_condition(cond, true);
        }
    }
    let enemy_mults: Vec<(String, f64)> = env
        .config
        .numbers
        .iter()
        .filter_map(|(name, value)| {
            Some((name.strip_prefix("multiplierEnemy")?.to_owned(), *value))
        })
        .collect();
    for (name, value) in enemy_mults {
        env.enemy_db.state.set_multiplier(&name, value);
    }
}

fn apply_enemy_ailment_stacks(env: &mut Env) {
    for (input, mult_name, cond_names) in [
        (
            "multiplierBleedsOnEnemy",
            "Multiplier:BleedStacks",
            &["Bleeding"][..],
        ),
        (
            "multiplierPoisonOnEnemy",
            "Multiplier:PoisonStacks",
            &["Poisoned"][..],
        ),
        (
            "multiplierIgniteOnEnemy",
            "Multiplier:IgniteStacks",
            &["Ignited", "Burning"][..],
        ),
    ] {
        let Some(value) = env.config.number(input) else {
            continue;
        };
        env.enemy_db
            .add_mod(Mod::number(mult_name, ModType::Base, value).with_source("Config"));
        if value > 0.0 {
            for cond in cond_names {
                env.enemy_db.state.set_condition(cond, true);
            }
        }
    }
}

/// Applies `condition<Name>`, `multiplier<Name>`, and common `PoE` 2 buff toggles.
fn apply_conditions(env: &mut Env) {
    let conditions: Vec<(String, bool)> = env
        .config
        .bools
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix("condition")?.to_owned(), *value)))
        .filter(|(rest, _)| !rest.starts_with("Enemy"))
        .collect();
    for (name, value) in conditions {
        env.db.state.set_condition(&name, value);
    }
    let multipliers: Vec<(String, f64)> = env
        .config
        .numbers
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix("multiplier")?.to_owned(), *value)))
        .filter(|(rest, _)| {
            !rest.starts_with("Nearby")
                && !rest.starts_with("Enemy")
                && rest != "Rage"
                && !matches!(
                    rest.as_str(),
                    "BleedsOnEnemy" | "PoisonOnEnemy" | "IgniteOnEnemy"
                )
        })
        .collect();
    for (name, value) in multipliers {
        env.db.state.set_multiplier(&name, value);
    }
    apply_enemy_conditions(env);
    apply_enemy_ailment_stacks(env);
    apply_named_buff_flags(env);
}

fn apply_named_buff_flags(env: &mut Env) {
    let bool_conditions = [
        ("buffOnslaught", "Onslaught"),
        ("buffArcaneSurge", "ArcaneSurge"),
        ("buffConsecratedGround", "OnConsecratedGround"),
        ("buffUnholyMight", "UnholyMight"),
        ("buffLifetap", "Lifetap"),
        ("bannerPlanted", "BannerPlanted"),
        ("flameWallAddedDamage", "FlameWallAddedDamage"),
        ("useRage", "CanGainRage"),
    ];
    for (input, cond) in bool_conditions {
        if env.config.flag(input) == Some(true) {
            env.db.state.set_condition(cond, true);
        }
    }
    if env.config.flag("buffLifetap") == Some(true) {
        env.db
            .add_mod(Mod::number("FlaskLifeRecovery", ModType::Inc, 20.0).with_source("Lifetap"));
    }
    if env.config.flag("flameWallAddedDamage") == Some(true)
        && env.config.flag("flameWallInfused") == Some(true)
    {
        env.db.state.set_condition("FlameWallInfused", true);
    }
    if env.config.flag("buffTailwind") == Some(true)
        && env.config.number("multiplierTailwind").is_none()
    {
        env.db.state.set_multiplier("Tailwind", 1.0);
    }
    let number_multipliers = [
        ("bannerValour", "ValourStacks"),
        ("scavengedPlatingStacks", "ScavengedPlatingStacks"),
        ("windDancerStacks", "WindDancerStacks"),
        ("sigilOfPowerStages", "SigilOfPowerStage"),
    ];
    for (input, mult) in number_multipliers {
        if let Some(value) = env.config.number(input) {
            env.db.state.set_multiplier(mult, value);
        }
    }
    let rising_tempest = [
        "risingTempestLightning",
        "risingTempestCold",
        "risingTempestFire",
    ]
    .iter()
    .filter(|name| env.config.flag(name) == Some(true))
    .count();
    if rising_tempest > 0 {
        #[expect(clippy::cast_precision_loss, reason = "At most 3 elemental skills.")]
        env.db
            .state
            .set_multiplier("DifferentElementalSkillUsedRecently", rising_tempest as f64);
    }
}

/// Sets charge multipliers and stats: the maximum, or the `override<Name>Charges` input.
fn apply_charges(env: &mut Env) {
    let cfg = EvalConfig::default();
    let mut total = 0.0;
    for (kind, multiplier) in CHARGES {
        let max_name = format!("{kind}ChargesMax");
        let max = match env.db.override_val(&[&max_name], &cfg) {
            Some(ModValue::Number(n)) => n,
            _ => env.db.sum(ModType::Base, &[&max_name], &cfg),
        }
        .max(0.0);
        let min = env
            .db
            .sum(ModType::Base, &[&format!("{kind}ChargesMin")], &cfg)
            .max(0.0)
            .min(max);
        let used = env.config.flag(&format!("use{kind}Charges")) == Some(true);
        let forced = env.config.number(&format!("override{kind}Charges"));
        let count = forced
            .map_or(if used { max } else { 0.0 }, |n| n.min(max))
            .max(min);
        total += count;
        env.db.state.set_multiplier(multiplier, count);
        env.db
            .state
            .set_multiplier(&format!("{multiplier}Max"), max);
        env.db.state.set_stat(&format!("{kind}Charges"), count);
        env.db.state.set_stat(&max_name, max);
        env.db
            .state
            .set_condition(&format!("Have{kind}Charge"), count > 0.0);
        if count > 0.0 {
            env.db
                .add_mod(Mod::flag(&format!("Condition:Have{kind}Charge")));
        }
    }
    env.db.state.set_multiplier("TotalCharges", total);
    env.db.state.set_stat("TotalCharges", total);
}

pub(super) fn has_condition(env: &Env, name: &str, cfg: &EvalConfig) -> bool {
    env.db.state.conditions.get(name) == Some(&true)
        || env.db.flag(&[&format!("Condition:{name}")], cfg)
}

fn apply_onslaught(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(env.db.flag(&["Onslaught"], &cfg) || has_condition(env, "Onslaught", &cfg)) {
        return;
    }
    let effect_inc = env
        .db
        .sum(ModType::Inc, &["OnslaughtEffect", "BuffEffectOnSelf"], &cfg)
        / 100.0;
    let effect = (10.0 * (1.0 + effect_inc)).floor();
    env.db.add_list(&[
        Mod::number("Speed", ModType::Inc, 2.0 * effect)
            .with_source("Onslaught")
            .with_flags(ModFlags::ATTACK),
        Mod::number("Speed", ModType::Inc, 2.0 * effect)
            .with_source("Onslaught")
            .with_flags(ModFlags::CAST),
        Mod::number("WarcrySpeed", ModType::Inc, 2.0 * effect).with_source("Onslaught"),
        Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"),
    ]);
}

pub(super) fn apply_arcane_surge(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(has_condition(env, "ArcaneSurge", &cfg)
        || has_condition(env, "AffectedByArcaneSurge", &cfg))
    {
        return;
    }
    env.db.state.set_condition("AffectedByArcaneSurge", true);
    let effect = 1.0
        + env.db.sum(
            ModType::Inc,
            &["ArcaneSurgeEffect", "BuffEffectOnSelf"],
            &cfg,
        ) / 100.0;
    let regen_stat = if env.db.flag(&["ArcaneSurgeLifeRegen"], &cfg) {
        "LifeRegen"
    } else {
        "ManaRegen"
    };
    let regen_base = env
        .db
        .max_val(&["ArcaneSurgeManaRegen"], &cfg)
        .unwrap_or(20.0);
    let cast_base = env
        .db
        .max_val(&["ArcaneSurgeCastSpeed"], &cfg)
        .unwrap_or(15.0);
    env.db.add_list(&[
        Mod::number(regen_stat, ModType::More, regen_base * effect).with_source("Arcane Surge"),
        Mod::number("Speed", ModType::Inc, cast_base * effect)
            .with_source("Arcane Surge")
            .with_flags(ModFlags::CAST),
    ]);
    let spell_dmg = env.db.max_val(&["ArcaneSurgeDamage"], &cfg).unwrap_or(0.0);
    if spell_dmg != 0.0 {
        env.db.add_mod(
            Mod::number("Damage", ModType::More, spell_dmg * effect)
                .with_source("Arcane Surge")
                .with_flags(ModFlags::SPELL),
        );
    }
}

fn apply_consecrated_ground(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !has_condition(env, "OnConsecratedGround", &cfg) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["ConsecratedGroundEffect"], &cfg) / 100.0;
    env.db.add_list(&[
        Mod::number("LifeRegenPercent", ModType::Base, 5.0 * effect)
            .with_source("Consecrated Ground"),
        Mod::number("CurseEffectOnSelf", ModType::Inc, -50.0 * effect)
            .with_source("Consecrated Ground"),
    ]);
}

fn apply_unholy_might(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(env.db.flag(&["UnholyMight"], &cfg) || has_condition(env, "UnholyMight", &cfg)) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    env.db.add_list(&[
        Mod::number("Multiplier:UnholyMightMagnitude", ModType::Base, 100.0)
            .with_source("Unholy Might"),
        Mod::number("DamageGainAsChaos", ModType::Base, 0.3 * effect)
            .with_source("Unholy Might")
            .with_tag(ModTag::multiplier("UnholyMightMagnitude")),
    ]);
}

fn apply_rage(env: &mut Env) {
    let cfg = EvalConfig::default();
    let can_gain = has_condition(env, "CanGainRage", &cfg)
        || env.db.sum(ModType::Base, &["RageRegen"], &cfg) > 0.0;
    if !can_gain {
        return;
    }
    let max_stacks = env.db.sum(ModType::Base, &["MaximumRage"], &cfg)
        * (1.0 + env.db.sum(ModType::Inc, &["MaximumRage"], &cfg) / 100.0)
        * env.db.more(&["MaximumRage"], &cfg);
    let min_stacks = env
        .db
        .sum(ModType::Base, &["MinimumRage"], &cfg)
        .min(max_stacks);
    let config_rage = env.config.number("multiplierRage").unwrap_or_else(|| {
        if env.config.flag("useRage") == Some(true) {
            max_stacks
        } else {
            0.0
        }
    });
    let floor = if min_stacks > 0.0 { min_stacks } else { 0.0 };
    let stacks = config_rage.min(max_stacks).max(floor);
    let rage_effect = if let Some(ModValue::Number(n)) = env.db.override_val(&["RageEffect"], &cfg)
    {
        n
    } else {
        let mult = (1.0 + env.db.sum(ModType::Inc, &["RageEffect"], &cfg) / 100.0)
            * env.db.more(&["RageEffect"], &cfg);
        (stacks * mult).floor()
    };
    env.db.state.set_stat("MaximumRage", max_stacks);
    env.db.state.set_multiplier("Rage", stacks);
    env.db.state.set_multiplier("RageEffect", rage_effect);
    env.db.state.set_condition(
        "HaveMaximumRage",
        (stacks - max_stacks).abs() < f64::EPSILON && max_stacks > 0.0,
    );
    let flag = if has_condition(env, "RageSpellDamage", &cfg) {
        ModFlags::SPELL
    } else {
        ModFlags::ATTACK
    };
    env.db.add_mod(
        Mod::number("Damage", ModType::More, rage_effect)
            .with_source("Rage")
            .with_flags(flag),
    );
}
