//! Energy shield, armour, evasion, and ward (`CalcDefence` primary defences).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::{cfg, flag};
use crate::calc::breakdown::DefenceStage;
use crate::calc::breakdown::calcs::defence::color;
use crate::calc::breakdown::calcs::defence::slots::{SlotRow, SlotTables};
use crate::calc::gear::ItemDefences;
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

mod breakdown;

pub(in crate::calc) use breakdown::primary_breakdown;

const ARMOUR_SLOTS: [&str; 6] = [
    "Helmet",
    "Gloves",
    "Boots",
    "Body Armour",
    "Weapon 2",
    "Weapon 3",
];

/// Totals of the four primary defences before rounding.
#[derive(Default)]
struct Totals {
    energy_shield: f64,
    armour: f64,
    evasion: f64,
    ward: f64,
    /// Evasion from gear before modifiers (`gearEvasion`).
    gear_evasion: f64,
    /// Armour, energy shield, and ward from gear before modifiers (`Gear:` outputs).
    gear_armour: f64,
    gear_energy_shield: f64,
    gear_ward: f64,
    /// The sources of each defence, when the calculation makes breakdowns.
    slots: Option<SlotTables>,
}

impl Totals {
    /// Adds a source to the table that `table` selects.
    fn slot(
        &mut self,
        table: fn(&mut SlotTables) -> &mut Vec<SlotRow>,
        row: impl FnOnce() -> SlotRow,
    ) {
        if let Some(slots) = self.slots.as_mut() {
            table(slots).push(row());
        }
    }
}

/// The colored name of the item in `slot`.
fn item_name(env: &Env<'_>, slot: &str) -> String {
    env.db
        .state
        .items
        .get(slot)
        .map_or_default(|info| format!("{}{}", color::rarity(&info.rarity), info.name))
}

/// Global switches that change how defences combine.
#[derive(Clone, Copy)]
struct Rules {
    iron_reflexes: bool,
    es_to_ward: bool,
    armour_es_to_life: bool,
}

impl Rules {
    fn read(env: &Env<'_>) -> Self {
        Self {
            iron_reflexes: flag(env, "IronReflexes"),
            es_to_ward: flag(env, "EnergyShieldToWard"),
            armour_es_to_life: flag(env, "ConvertArmourESToLife"),
        }
    }
}

fn slot_cfg(slot: &str) -> EvalConfig {
    EvalConfig {
        slot_name: Some(slot.to_owned()),
        ..EvalConfig::default()
    }
}

/// Defence values of a slot after the `GainNo<Defence>From<Slot>` flags and the body armour
/// conversion to ward.
fn slot_bases(env: &Env<'_>, slot: &str, d: &ItemDefences, rules: Rules) -> ItemDefences {
    let gain = |kind: &str, value: f64| {
        if flag(env, &format!("GainNo{kind}From{slot}")) {
            0.0
        } else {
            value
        }
    };
    let no_armour = flag(env, &format!("GainNoArmourFrom{slot}"));
    let evasion = if rules.iron_reflexes && no_armour {
        0.0
    } else {
        gain("Evasion", d.evasion)
    };
    let mut bases = ItemDefences {
        armour: gain("Armour", d.armour),
        evasion,
        energy_shield: gain("EnergyShield", d.energy_shield),
        ward: gain("Ward", d.ward),
        block: d.block,
    };
    if slot == "Body Armour" && flag(env, "ConvertBodyArmourArmourEvasionToWard") {
        let share = (env.db.sum(
            ModType::Base,
            &["BodyArmourArmourEvasionToWardPercent"],
            &cfg(),
        ) / 100.0)
            .min(1.0);
        let (armour, evasion) = (bases.armour * share, bases.evasion * share);
        bases.armour -= armour;
        bases.evasion -= evasion;
        bases.ward += armour + evasion;
    }
    bases
}

fn gear_defences(env: &Env<'_>, rules: Rules, totals: &mut Totals) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let d = slot_bases(env, slot, &d, rules);
        let cfg = slot_cfg(slot);
        let esa = format!("{slot}ESAndArmour");
        let m = |names: &[&str]| modifier(&env.db, &cfg, names);
        let row = |base: f64, names: &[&str]| {
            SlotRow::new(&env.db, &cfg, (base, None), names)
                .with_source(slot, &item_name(env, slot))
        };
        if d.ward > 0.0 {
            totals.gear_ward += d.ward;
            totals.ward += d.ward * ward_modifier(env, &cfg, rules);
            totals.slot(
                |t| &mut t.ward,
                || ward_row(env, &cfg, d.ward, rules).with_source(slot, &item_name(env, slot)),
            );
        }
        if d.energy_shield > 0.0 {
            if rules.es_to_ward {
                totals.gear_energy_shield += d.energy_shield;
                totals.energy_shield +=
                    d.energy_shield * env.db.more(&["EnergyShield", "Defences"], &cfg);
                totals.slot(
                    |t| &mut t.energy_shield,
                    || {
                        let mut row = row(d.energy_shield, &["EnergyShield", "Defences"]);
                        row.inc = None;
                        row.total = d.energy_shield * row.more.unwrap_or(1.0);
                        row
                    },
                );
            } else if !rules.armour_es_to_life {
                totals.gear_energy_shield += d.energy_shield;
                totals.energy_shield += d.energy_shield * m(&["EnergyShield", "Defences", &esa]);
                totals.slot(
                    |t| &mut t.energy_shield,
                    || row(d.energy_shield, &["EnergyShield", "Defences", &esa]),
                );
            }
        }
        if d.armour > 0.0 {
            totals.gear_armour += d.armour;
            totals.armour += d.armour * m(&["Armour", "ArmourAndEvasion", "Defences", &esa]);
            totals.slot(
                |t| &mut t.armour,
                || row(d.armour, &["Armour", "ArmourAndEvasion", "Defences", &esa]),
            );
        }
        if d.evasion > 0.0 {
            totals.gear_evasion += d.evasion;
            add_evasion(env, d.evasion, &cfg, rules.iron_reflexes, totals);
            totals.slot(
                |t| &mut t.evasion,
                || row(d.evasion, &["Evasion", "ArmourAndEvasion", "Defences"]),
            );
        }
    }
}

/// Ward modifier. `EnergyShieldToWard` makes increased energy shield apply to ward.
fn ward_modifier(env: &Env<'_>, cfg: &EvalConfig, rules: Rules) -> f64 {
    if rules.es_to_ward {
        let inc = env
            .db
            .sum(ModType::Inc, &["Ward", "Defences", "EnergyShield"], cfg);
        (1.0 + inc / 100.0) * env.db.more(&["Ward", "Defences"], cfg)
    } else {
        modifier(&env.db, cfg, &["Ward", "Defences"])
    }
}

/// The ward of a source. `EnergyShieldToWard` makes increased energy shield apply to ward.
fn ward_row(env: &Env<'_>, cfg: &EvalConfig, base: f64, rules: Rules) -> SlotRow {
    if !rules.es_to_ward {
        return SlotRow::new(&env.db, cfg, (base, None), &["Ward", "Defences"]);
    }
    let mut row = SlotRow::new(&env.db, cfg, (base, None), &["Ward", "Defences"]);
    let inc = env
        .db
        .sum(ModType::Inc, &["Ward", "Defences", "EnergyShield"], cfg);
    row.inc = (inc != 0.0).then_some(inc);
    row.total = base * (1.0 + inc / 100.0) * row.more.unwrap_or(1.0);
    row
}

fn add_evasion(
    env: &Env<'_>,
    base: f64,
    cfg: &EvalConfig,
    iron_reflexes: bool,
    totals: &mut Totals,
) {
    if iron_reflexes {
        let names = ["Armour", "Evasion", "ArmourAndEvasion", "Defences"];
        totals.armour += base * modifier(&env.db, cfg, &names);
    } else {
        let names = ["Evasion", "ArmourAndEvasion", "Defences"];
        totals.evasion += base * modifier(&env.db, cfg, &names);
    }
}

fn global_defences(env: &Env<'_>, rules: Rules, totals: &mut Totals) {
    let cfg = cfg();
    let base = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let m = |names: &[&str]| modifier(&env.db, &cfg, names);
    let row = |base: f64, names: &[&str]| {
        SlotRow::new(&env.db, &cfg, (base, None), names).with_source("Global", "")
    };
    let ward = base(&["Ward"]);
    if ward > 0.0 {
        totals.ward += ward * ward_modifier(env, &cfg, rules);
        totals.slot(
            |t| &mut t.ward,
            || ward_row(env, &cfg, ward, rules).with_source("Global", ""),
        );
    }
    let es = base(&["EnergyShield"]);
    if es > 0.0 {
        totals.energy_shield += es
            * if rules.es_to_ward {
                env.db.more(&["EnergyShield", "Defences"], &cfg)
            } else {
                m(&["EnergyShield", "Defences"])
            };
        totals.slot(
            |t| &mut t.energy_shield,
            || row(es, &["EnergyShield", "Defences"]),
        );
    }
    let armour = base(&["Armour", "ArmourAndEvasion"]);
    if armour > 0.0 {
        totals.armour += armour * m(&["Armour", "ArmourAndEvasion", "Defences"]);
        totals.slot(
            |t| &mut t.armour,
            || row(armour, &["Armour", "ArmourAndEvasion", "Defences"]),
        );
    }
    let evasion = base(&["Evasion", "ArmourAndEvasion"]);
    if evasion > 0.0 {
        add_evasion(env, evasion, &cfg, rules.iron_reflexes, totals);
        if rules.iron_reflexes {
            totals.slot(
                |t| &mut t.armour,
                || {
                    let names = ["Armour", "Evasion", "ArmourAndEvasion", "Defences"];
                    let row = SlotRow::new(&env.db, &cfg, (evasion, None), &names);
                    row.with_source("Conversion", "Evasion to Armour")
                },
            );
        } else {
            totals.slot(
                |t| &mut t.evasion,
                || row(evasion, &["Evasion", "ArmourAndEvasion", "Defences"]),
            );
        }
    }
}

/// Armour, energy shield, and evasion converted from life, mana, and evasion.
fn conversions(env: &Env<'_>, totals: &mut Totals) {
    let cfg = cfg();
    let base = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let m = |names: &[&str]| modifier(&env.db, &cfg, names);
    let row = |(base, total): (f64, f64), names: &[&str], name: &str| {
        SlotRow::new(&env.db, &cfg, (base, Some(total)), names).with_source("Conversion", name)
    };
    let chaos_inoculation = flag(env, "ChaosInoculation");
    let mana_to_armour = base(&["ManaConvertToArmour"]);
    if mana_to_armour > 0.0 {
        let armour = 2.0 * base(&["Mana"]) * mana_to_armour / 100.0;
        let total = armour * m(&["Mana", "Armour", "ArmourAndEvasion", "Defences"]);
        totals.armour += total;
        let names = ["Armour", "ArmourAndEvasion", "Defences", "Mana"];
        totals.slot(
            |t| &mut t.armour,
            || row((armour, total), &names, "Mana to Armour"),
        );
    }
    let mana_to_es = base(&["ManaGainAsEnergyShield"]);
    if mana_to_es > 0.0 {
        let es = base(&["Mana"]) * mana_to_es / 100.0;
        let total = es * m(&["Mana", "EnergyShield", "Defences"]);
        totals.energy_shield += total;
        let names = ["EnergyShield", "Defences", "Mana"];
        let name = "Mana to Energy Shield";
        totals.slot(|t| &mut t.energy_shield, || row((es, total), &names, name));
    }
    let life_to_armour = base(&["LifeGainAsArmour"]);
    if life_to_armour > 0.0 {
        let armour = base(&["Life"]) * life_to_armour / 100.0;
        let total = if chaos_inoculation {
            1.0
        } else {
            armour * m(&["Life", "Armour", "ArmourAndEvasion", "Defences"])
        };
        totals.armour += total;
        let names = ["Armour", "ArmourAndEvasion", "Defences", "Life"];
        totals.slot(
            |t| &mut t.armour,
            || row((armour, total), &names, "Life to Armour"),
        );
    }
    let life_to_es = base(&["LifeConvertToEnergyShield", "LifeGainAsEnergyShield"]);
    if life_to_es > 0.0 {
        let es = base(&["Life"]) * life_to_es / 100.0;
        let total = if chaos_inoculation {
            1.0
        } else {
            es * m(&["Life", "EnergyShield", "Defences"])
        };
        totals.energy_shield += total;
        let names = ["EnergyShield", "Defences", "Life"];
        let name = "Life to Energy Shield";
        totals.slot(|t| &mut t.energy_shield, || row((es, total), &names, name));
    }
    let evasion_to_armour = base(&["EvasionGainAsArmour"]);
    if evasion_to_armour > 0.0 {
        let evasion = base(&["Evasion", "ArmourAndEvasion"]) + totals.gear_evasion;
        let armour = evasion * evasion_to_armour / 100.0;
        let total = armour * m(&["Evasion", "Armour", "ArmourAndEvasion", "Defences"]);
        totals.armour += total;
        let names = ["Armour", "ArmourAndEvasion", "Defences", "Evasion"];
        let name = "Evasion to Armour";
        totals.slot(|t| &mut t.armour, || row((armour, total), &names, name));
    }
}

fn overridden(env: &Env<'_>, name: &str) -> Option<f64> {
    env.db
        .override_val(&[name], &cfg())
        .and_then(|v| v.as_number())
}

/// Adds the energy shield of equipped armour as life (`CalcPerform.lua:1564`).
pub(super) fn armour_es_to_life(env: &mut Env<'_>) {
    if !flag(env, "ConvertArmourESToLife") {
        return;
    }
    let mods: Vec<_> = ARMOUR_SLOTS
        .iter()
        .filter_map(|slot| {
            let base = env.item(slot)?.defences?.energy_shield;
            (base > 0.0).then(|| {
                Mod::number("Life", ModType::Base, base).with_source(&format!("{slot} ES to Life"))
            })
        })
        .collect();
    for m in mods {
        env.db.add_mod(m);
    }
}

/// Sets `<Defence>On<Slot>` for the base defences of the armour slots (`CalcDefence.lua:484`).
pub(super) fn slot_outputs(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        for (name, base) in [
            ("Ward", d.ward),
            ("EnergyShield", d.energy_shield),
            ("Armour", d.armour),
            ("Evasion", d.evasion),
        ] {
            if base > 0.0 && !flag(env, &format!("GainNo{name}From{slot}")) {
                let key = format!("{name}On{slot}");
                out.set(&key, base);
                env.db.state.set_stat(&key, base);
            }
        }
    }
}

/// Adds the increases of a defence that another stat gives.
fn add_defence_increases(env: &mut Env<'_>, out: &Poe1CalcOutput) {
    for (flag_name, target, res_key) in [
        (
            "ArmourIncreasedByUncappedFireRes",
            "Armour",
            "FireResistTotal",
        ),
        (
            "ArmourIncreasedByOvercappedFireRes",
            "Armour",
            "FireResistOverCap",
        ),
        (
            "EvasionRatingIncreasedByUncappedColdRes",
            "Evasion",
            "ColdResistTotal",
        ),
        (
            "EvasionRatingIncreasedByOvercappedColdRes",
            "Evasion",
            "ColdResistOverCap",
        ),
        (
            "EnergyShieldIncreasedByChanceToBlockSpellDamage",
            "EnergyShield",
            "SpellBlockChance",
        ),
        (
            "EnergyShieldIncreasedByChaosResistance",
            "EnergyShield",
            "ChaosResist",
        ),
    ] {
        let found = env
            .db
            .tabulate(Some(ModType::Flag), &[flag_name], &EvalConfig::default());
        if let Some(entry) = found.first() {
            let mut increase = Mod::number(target, ModType::Inc, out.stat(res_key));
            increase.source.clone_from(&entry.source_mod.source);
            env.db.add_mod(increase);
        }
    }
}

/// Sets `EnergyShield`, `Armour`, `Evasion`, and `Ward`.
pub(super) fn calculate(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenceStage<'_>, &Env<'_>),
) {
    let rules = Rules::read(env);
    add_defence_increases(env, out);
    let mut totals = Totals {
        slots: out.breakdowns.is_some().then(SlotTables::default),
        ..Totals::default()
    };
    gear_defences(env, rules, &mut totals);
    global_defences(env, rules, &mut totals);
    let (armour, es) = (totals.armour, totals.energy_shield);
    conversions(env, &mut totals);
    capture(
        DefenceStage::Primary {
            armour_conversion: totals.armour - armour,
            es_conversion: totals.energy_shield - es,
        },
        env,
    );
    let es =
        overridden(env, "EnergyShield").unwrap_or_else(|| round(totals.energy_shield).max(0.0));
    let armour = overridden(env, "Armour").unwrap_or_else(|| round(totals.armour).max(0.0));
    let evasion = round(totals.evasion).max(0.0);
    let mut es_cap = es;
    if flag(env, "ArmourESRecoveryCap") {
        es_cap = es_cap.min(armour);
    }
    if flag(env, "EvasionESRecoveryCap") {
        es_cap = es_cap.min(evasion);
    }
    let low_energy_shield = env.config.flag("conditionLowEnergyShield");
    if es_cap < es || low_energy_shield {
        out.set_flag("CappingES", true);
    }
    if low_energy_shield {
        es_cap = es_cap.min(es * env.constants.misc.low_pool_threshold);
    }
    out.set("EnergyShield", es);
    out.set("EnergyShieldRecoveryCap", es_cap);
    out.set("Armour", armour);
    out.set("Evasion", evasion);
    for (name, mod_name) in [
        ("MeleeEvasion", "MeleeEvasion"),
        ("ProjectileEvasion", "ProjectileEvasion"),
    ] {
        let scaled = totals.evasion * modifier(&env.db, &cfg(), &[mod_name]);
        out.set(name, round(scaled).max(0.0));
    }
    out.set("Gear:Ward", totals.gear_ward);
    out.set("Gear:EnergyShield", totals.gear_energy_shield);
    out.set("Gear:Armour", totals.gear_armour);
    out.set("Gear:Evasion", totals.gear_evasion);
    out.set("Ward", totals.ward.floor().max(0.0));
    if let Some(slots) = totals.slots.take()
        && let Some(b) = out.breakdown()
    {
        slots.finish(b);
    }
    env.db.state.set_stat("EnergyShield", es);
    env.db.state.set_stat("Armour", armour);
    env.db.state.set_stat("Evasion", evasion);
    env.db.state.set_stat("Ward", out.stat("Ward"));
}
