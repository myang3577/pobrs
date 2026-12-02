//! Resistances, blocking, suppression, movement, and regeneration (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, Tabulated};

use super::{cfg, flag};
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const MAX_RESIST_CAP: f64 = 90.0;
const RESIST_FLOOR: f64 = -200.0;
const DAMAGE_REDUCTION_CAP: f64 = 90.0;
const TEMPORAL_CHAINS_CAP: f64 = 75.0;
const BLOCK_CHANCE_CAP: f64 = 90.0;
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;
const RESIST_TYPES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

fn non_default_base_sum(tabs: &[Tabulated]) -> f64 {
    tabs.iter()
        .filter(|t| t.source_mod.mod_type == ModType::Base)
        .filter(|t| t.source_mod.source.as_deref() != Some("Base"))
        .filter_map(|t| t.value.as_number())
        .sum()
}

struct ResistSource<'a> {
    kind: &'a str,
    max_sum: f64,
    res_base: f64,
    res_tabs: &'a [Tabulated],
}

fn add_converted_resist_mods(
    env: &Env<'_>,
    cfg: &EvalConfig,
    src: &ResistSource<'_>,
    to: &str,
    additions: &mut Vec<Mod>,
) {
    let from = src.kind;
    let max_rate = env
        .db
        .sum(ModType::Base, &[&format!("{from}MaxResConvertTo{to}")], cfg)
        / 100.0;
    if max_rate != 0.0 && src.max_sum != 0.0 {
        additions.push(
            Mod::number(
                &format!("{to}ResistMax"),
                ModType::Base,
                src.max_sum * max_rate,
            )
            .with_source(&format!("{from} To {to} Max Resistance Conversion")),
        );
    }
    let rate = env
        .db
        .sum(ModType::Base, &[&format!("{from}ResConvertTo{to}")], cfg)
        / 100.0;
    if rate == 0.0 {
        return;
    }
    if src.res_base != 0.0 {
        additions.push(
            Mod::number(&format!("{to}Resist"), ModType::Base, src.res_base * rate)
                .with_source(&format!("{from} To {to} Resistance Conversion")),
        );
    }
    for t in src.res_tabs {
        if matches!(t.source_mod.mod_type, ModType::Inc | ModType::More)
            && let Some(val) = t.value.as_number()
        {
            let mut m = Mod::number(&format!("{to}Resist"), t.source_mod.mod_type, val * rate);
            m.source.clone_from(&t.source_mod.source);
            additions.push(m);
        }
    }
}

fn apply_melding_of_the_flesh(env: &mut Env<'_>, cfg: &EvalConfig) {
    if !flag(env, "ElementalResistMaxIsHighestResistMax") {
        return;
    }
    let mut highest = 0.0_f64;
    let mut best = "Fire";
    for elem in ["Fire", "Cold", "Lightning"] {
        let max_val = env
            .db
            .override_val(&[&format!("{elem}ResistMax")], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                MAX_RESIST_CAP.min(env.db.sum(
                    ModType::Base,
                    &[&format!("{elem}ResistMax"), "ElementalResistMax"],
                    cfg,
                ))
            });
        if max_val > highest {
            highest = max_val;
            best = elem;
        }
    }
    for elem in ["Fire", "Cold", "Lightning"] {
        env.db.add_mod(
            Mod::number(&format!("{elem}ResistMax"), ModType::Override, highest)
                .with_source(&format!("{best} Melding of the Flesh")),
        );
    }
}

/// Applies `<From>MaxResConvertTo<To>` and `<From>ResConvertTo<To>` (e.g. Chieftain), plus
/// `ElementalResistMaxIsHighestResistMax` (Melding of the Flesh).
fn convert_resistances(env: &mut Env<'_>) {
    let cfg = cfg();
    let mut additions = Vec::new();
    for from in RESIST_TYPES {
        let max_tabs = env.db.tabulate(None, &[&format!("{from}ResistMax")], &cfg);
        let res_tabs = env.db.tabulate(None, &[&format!("{from}Resist")], &cfg);
        let src = ResistSource {
            kind: from,
            max_sum: non_default_base_sum(&max_tabs),
            res_base: non_default_base_sum(&res_tabs),
            res_tabs: &res_tabs,
        };
        for to in RESIST_TYPES {
            add_converted_resist_mods(env, &cfg, &src, to, &mut additions);
        }
    }
    for m in additions {
        env.db.add_mod(m);
    }
    apply_melding_of_the_flesh(env, &cfg);
}

/// Sets `<Element>Resist`, `ResistTotal`, `ResistOverCap`, `ResistOver75`, and the maximum.
pub(super) fn resistances(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    convert_resistances(env);
    let cfg = cfg();
    for element in RESIST_TYPES {
        let names_of = |suffix: &str| {
            let mut names = vec![format!("{element}{suffix}")];
            if element != "Chaos" {
                names.push(format!("Elemental{suffix}"));
            }
            names
        };
        let resist = names_of("Resist");
        let resist: Vec<&str> = resist.iter().map(String::as_str).collect();
        let max_names = names_of("ResistMax");
        let max_names: Vec<&str> = max_names.iter().map(String::as_str).collect();
        let max = env
            .db
            .override_val(&[&format!("{element}ResistMax")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| MAX_RESIST_CAP.min(env.db.sum(ModType::Base, &max_names, &cfg)))
            .trunc();
        let total = env
            .db
            .override_val(&[&format!("{element}Resist")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                let base = env.db.sum(ModType::Base, &resist, &cfg);
                base * modifier(&env.db, &cfg, &resist).max(0.0)
            })
            .trunc();
        out.set(
            &format!("{element}Resist"),
            total.min(max).max(RESIST_FLOOR),
        );
        out.set(&format!("{element}ResistTotal"), total);
        out.set(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        env.db
            .state
            .set_stat(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{element}ResistOver75"),
            (total.min(max) - 75.0).max(0.0),
        );
        out.set(&format!("{element}ResistMax"), max);
        out.set(
            &format!("Missing{element}Resist"),
            (max - total.min(max)).max(0.0),
        );
        env.db.state.set_stat(
            &format!("{element}Resist"),
            out.stat(&format!("{element}Resist")),
        );
    }
}

/// Block cap (`data.misc.BlockChanceCap`).
fn block_cap(env: &Env<'_>) -> f64 {
    env.constants
        .and_then(|bundle| bundle.misc_const("BlockChanceCap"))
        .unwrap_or(BLOCK_CHANCE_CAP)
}

/// Block chance of attacks and spells with the amount over the cap.
struct Block {
    chance: f64,
    over_cap: f64,
}

fn attack_block(env: &Env<'_>, max: f64, shield: f64) -> Block {
    let cfg = cfg();
    if flag(env, "CannotBlockAttacks") {
        return Block {
            chance: 0.0,
            over_cap: 0.0,
        };
    }
    if flag(env, "MaxBlockIfNotBlockedRecently") {
        return Block {
            chance: max,
            over_cap: 0.0,
        };
    }
    let base = env
        .db
        .override_val(&["ReplaceShieldBlock"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(shield);
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total = round(
        (base + env.db.sum(ModType::Base, &["BlockChance"], &cfg)) * (1.0 + inc / 100.0) * more,
    );
    Block {
        chance: total.min(max),
        over_cap: (total - max).max(0.0),
    }
}

fn spell_block(env: &Env<'_>, max: f64, attack: &Block) -> Block {
    let cfg = cfg();
    if flag(env, "CannotBlockSpells") {
        return Block {
            chance: 0.0,
            over_cap: 0.0,
        };
    }
    if flag(env, "MaxSpellBlockIfNotBlockedRecently") {
        return Block {
            chance: max,
            over_cap: 0.0,
        };
    }
    if flag(env, "SpellBlockChanceIsBlockChance") {
        return Block {
            chance: attack.chance,
            over_cap: attack.over_cap,
        };
    }
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total =
        round(env.db.sum(ModType::Base, &["SpellBlockChance"], &cfg) * (1.0 + inc / 100.0) * more);
    Block {
        chance: total.min(max),
        over_cap: (total - max).max(0.0),
    }
}

/// Sets block, spell block, and spell suppression chances.
pub(super) fn blocking(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let cap = block_cap(env);
    let max = env
        .db
        .sum(ModType::Base, &["BlockChanceMax"], &cfg)
        .min(cap);
    let spell_max = if flag(env, "SpellBlockChanceMaxIsBlockChanceMax") {
        max
    } else {
        env.db
            .sum(ModType::Base, &["SpellBlockChanceMax"], &cfg)
            .min(cap)
    };
    let shield: f64 = ["Weapon 2", "Weapon 3"]
        .into_iter()
        .filter_map(|slot| env.item(slot)?.defences)
        .map(|d| d.block)
        .sum();
    let block = attack_block(env, max, shield);
    let spell = spell_block(env, spell_max, &block);
    out.set("BlockChanceMax", max);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("ShieldBlockChance", shield);
    out.set("BlockChance", block.chance);
    out.set("SpellBlockChance", spell.chance);
    out.set("BlockChanceOverCap", block.over_cap);
    out.set("SpellBlockChanceOverCap", spell.over_cap);
    env.db.state.set_stat("BlockChance", block.chance);
    env.db.state.set_stat("SpellBlockChance", spell.chance);
    let suppression = env
        .db
        .override_val(&["SpellSuppressionChance"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Base, &["SpellSuppressionChance"], &cfg));
    out.set("SpellSuppressionChance", suppression.min(100.0));
}

/// Sets movement speed, action speed, and base damage reduction.
pub(super) fn misc(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
    let inc = |name: &str| env.db.sum(ModType::Inc, &[name], &cfg);
    let chains = inc("TemporalChainsActionSpeed").max(-TEMPORAL_CHAINS_CAP);
    let action = (1.0 + (chains + inc("ActionSpeed")) / 100.0)
        .max(env.db.max_val(&["MinimumActionSpeed"], &cfg).unwrap_or(0.0) / 100.0);
    let mut movement = env
        .db
        .override_val(&["MovementSpeed"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| modifier(&env.db, &cfg, &["MovementSpeed"]));
    if flag(env, "MovementSpeedCannotBeBelowBase") {
        movement = movement.max(1.0);
    }
    out.set("ActionSpeedMod", action);
    out.set("MovementSpeedMod", movement);
    out.set("EffectiveMovementSpeedMod", movement * action);
    out.set("DamageReductionMax", DAMAGE_REDUCTION_CAP);
    let physical = sum("PhysicalDamageReduction").clamp(0.0, DAMAGE_REDUCTION_CAP);
    out.set("BasePhysicalDamageReduction", physical);
    let elemental = sum("ElementalDamageReduction").max(0.0);
    for kind in ["Fire", "Cold", "Lightning"] {
        let reduction = (sum(&format!("{kind}DamageReduction")) + elemental).max(0.0);
        out.set(
            &format!("Base{kind}DamageReduction"),
            reduction.min(DAMAGE_REDUCTION_CAP),
        );
    }
    let chaos = sum("ChaosDamageReduction").clamp(0.0, DAMAGE_REDUCTION_CAP);
    out.set("BaseChaosDamageReduction", chaos);
}

/// `<Resource>RecoveryRateMod`.
fn recovery_rate(env: &Env<'_>, resource: &str) -> f64 {
    if resource == "Life" && flag(env, "CannotRecoverLifeOutsideLeech") {
        return 1.0;
    }
    modifier(&env.db, &cfg(), &[&format!("{resource}RecoveryRate")])
}

/// Sets life, mana, and energy shield regeneration and energy shield recharge.
pub(super) fn regeneration(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (resource, key) in [
        ("Mana", "ManaRegen"),
        ("Life", "LifeRegen"),
        ("EnergyShield", "EnergyShieldRegen"),
    ] {
        let pool = out.stat(resource);
        let regen = if flag(env, &format!("No{key}")) || flag(env, &format!("CannotGain{resource}"))
        {
            0.0
        } else {
            let base = env.db.sum(ModType::Base, &[key], &cfg)
                + pool * env.db.sum(ModType::Base, &[&format!("{key}Percent")], &cfg) / 100.0;
            let inc = env.db.sum(ModType::Inc, &[key], &cfg);
            let regen = base * (1.0 + inc / 100.0) * env.db.more(&[key], &cfg);
            round(regen * recovery_rate(env, resource) * 10.0) / 10.0
        };
        out.set(key, regen);
    }
    let recharge = if flag(env, "NoEnergyShieldRecharge") || flag(env, "CannotGainEnergyShield") {
        0.0
    } else {
        let inc = env.db.sum(ModType::Inc, &["EnergyShieldRecharge"], &cfg);
        let more = env.db.more(&["EnergyShieldRecharge"], &cfg);
        let base = env
            .db
            .override_val(&["EnergyShieldRecharge"], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or(ES_RECHARGE_BASE);
        let recharge = out.stat("EnergyShield") * base * (1.0 + inc / 100.0) * more;
        round(recharge * recovery_rate(env, "EnergyShield"))
    };
    out.set("EnergyShieldRecharge", recharge);
}
