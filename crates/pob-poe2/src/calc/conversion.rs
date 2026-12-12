//! Conversion and gain-as of defences and pools (`resourceList` in `CalcDefence.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use super::setup::Env;

/// Number of resources in the conversion list.
const COUNT: usize = 6;

/// Static description of one resource of the conversion list.
struct Spec {
    name: &'static str,
    mods: &'static [&'static str],
    total_mods: &'static [&'static str],
    defence: bool,
}

/// Resources in upstream order. Conversion runs in this order.
const SPECS: [Spec; COUNT] = [
    Spec {
        name: "Armour",
        mods: &["Armour", "ArmourAndEvasion", "Defences"],
        total_mods: &["ArmourTotal"],
        defence: true,
    },
    Spec {
        name: "Evasion",
        mods: &["Evasion", "ArmourAndEvasion", "Defences"],
        total_mods: &["EvasionTotal"],
        defence: true,
    },
    Spec {
        name: "EnergyShield",
        mods: &["EnergyShield", "Defences"],
        total_mods: &["EnergyShieldTotal"],
        defence: true,
    },
    Spec {
        name: "Life",
        mods: &["Life"],
        total_mods: &["LifeTotal"],
        defence: false,
    },
    Spec {
        name: "Mana",
        mods: &["Mana"],
        total_mods: &["ManaTotal"],
        defence: false,
    },
    Spec {
        name: "Ward",
        mods: &["Ward", "Defences"],
        total_mods: &["WardTotal"],
        defence: true,
    },
];

/// A base that a resource gets from another one.
#[derive(Debug, Clone)]
pub(super) struct Gained {
    /// The resource that converts.
    pub from: &'static str,
    /// Whether the resource that converts is a defence.
    pub from_defence: bool,
    /// The armour piece, in the order of `Gear::slots`. `None` for the global base.
    pub slot: Option<usize>,
    /// The converted base, before the modifiers of the resource.
    pub base: f64,
}

/// Bases of one resource after conversion.
#[derive(Debug, Clone, Default)]
pub(super) struct Resource {
    /// Base of each equipped armour piece, in the order of `Gear::slots`.
    pub per_slot: Vec<f64>,
    /// Base that does not belong to an item.
    pub global: f64,
    /// Base that comes after increases and more multipliers.
    pub total: f64,
    /// Part of `total` that other resources converted into this one.
    gained_total: f64,
    /// The bases that other resources converted into this one, in upstream order.
    pub gained: Vec<Gained>,
    rates: [f64; COUNT],
    total_rate: f64,
}

/// Index of the resource `name` in [`SPECS`].
fn index(name: &str) -> Option<usize> {
    SPECS.iter().position(|spec| spec.name == name)
}

pub(super) fn mod_names(name: &str) -> &'static [&'static str] {
    index(name).map_or(&[], |i| SPECS[i].mods)
}

/// The names of the resources, in upstream order.
pub(super) fn names() -> [&'static str; COUNT] {
    SPECS.each_ref().map(|spec| spec.name)
}

/// Returns the converted bases of `name` (`Armour`, `Evasion`, or `EnergyShield`).
pub(super) fn find<'a>(list: &'a [Resource], name: &str) -> Option<&'a Resource> {
    list.get(index(name)?)
}

/// Base of an item slot for a defence resource.
fn slot_base(env: &Env, spec: &Spec, slot: usize) -> f64 {
    env.gear.slots.get(slot).map_or(0.0, |s| match spec.name {
        "Armour" => s.armour,
        "Evasion" => s.evasion,
        "EnergyShield" => s.energy_shield,
        "Ward" => {
            if s.slot == "Body Armour"
                && env
                    .db
                    .flag(&["DoubleBodyArmourDefence"], &EvalConfig::default())
            {
                s.ward * 2.0
            } else {
                s.ward
            }
        }
        _ => 0.0,
    })
}

/// Reads the conversion rates and base amounts of every resource.
fn initial(env: &Env) -> Vec<Resource> {
    let cfg = EvalConfig::default();
    SPECS
        .iter()
        .map(|spec| {
            let mut rates = [0.0; COUNT];
            let mut total_rate = 0.0;
            let blocked = env
                .db
                .flag(&[&format!("{}CannotBeConverted", spec.name)], &cfg);
            for (rate, target) in rates.iter_mut().zip(&SPECS) {
                if !blocked {
                    let name = format!("{}ConvertTo{}", spec.name, target.name);
                    *rate = env.db.sum(ModType::Base, &[&name], &cfg).min(100.0);
                }
                total_rate += *rate;
            }
            Resource {
                per_slot: (0..env.gear.slots.len())
                    .map(|slot| slot_base(env, spec, slot))
                    .collect(),
                global: 0.0,
                total: env.db.sum(ModType::Base, spec.total_mods, &cfg),
                gained_total: 0.0,
                gained: Vec::new(),
                rates,
                // Upstream caps the total without rescaling the single rates.
                total_rate: total_rate.min(100.0),
            }
        })
        .collect()
}

/// Moves the item and global bases of a defence to the resource `to` at `rate` percent.
fn spread_defence(list: &mut [Resource], from: usize, to: usize, rate: f64, bases: (f64, f64)) {
    for slot in 0..list[from].per_slot.len() {
        let base = list[from].per_slot[slot];
        if base <= 0.0 {
            continue;
        }
        if SPECS[to].defence {
            list[to].per_slot[slot] += base * rate / 100.0;
        } else {
            list[to].global += base * rate / 100.0;
        }
        list[to].gained.push(Gained {
            from: SPECS[from].name,
            from_defence: true,
            slot: Some(slot),
            base: base * rate / 100.0,
        });
        list[from].per_slot[slot] = base * (100.0 - list[from].total_rate) / 100.0;
    }
    let (global, total) = bases;
    list[to].gained.push(Gained {
        from: SPECS[from].name,
        from_defence: true,
        slot: None,
        base: global * rate / 100.0,
    });
    list[to].global += global * rate / 100.0;
    list[to].total += total * rate / 100.0;
    list[to].gained_total += total * rate / 100.0;
}

/// Moves the bases of resource `from` to the other resources.
fn spread(env: &Env, list: &mut [Resource], from: usize) {
    let cfg = EvalConfig::default();
    let spec = &SPECS[from];
    let mut global = env.db.sum(ModType::Base, spec.mods, &cfg) + list[from].global;
    if let Some(ModValue::Number(n)) = env.db.override_val(spec.mods, &cfg) {
        global = n;
    }
    let total = list[from].total;
    for to in (0..COUNT).filter(|to| *to != from) {
        let gain_name = format!("{}GainAs{}", spec.name, SPECS[to].name);
        let rate = list[from].rates[to] + env.db.sum(ModType::Base, &[&gain_name], &cfg);
        if rate <= 0.0 {
            continue;
        }
        if spec.defence {
            spread_defence(list, from, to, rate, (global, total));
        } else {
            // Life and mana are rounded when they convert.
            list[to].gained.push(Gained {
                from: spec.name,
                from_defence: false,
                slot: None,
                base: (global * rate / 100.0).round(),
            });
            list[to].global += (global * rate / 100.0).round();
            list[to].total += (total * rate / 100.0).round();
            list[to].gained_total += (total * rate / 100.0).round();
        }
    }
    if spec.defence {
        let keep = (100.0 - list[from].total_rate) / 100.0;
        list[from].global = global * keep;
        list[from].total = total * keep;
    }
}

/// Runs the conversions and adds the converted life and mana as `Extra` and `Total` mods.
pub(super) fn convert(env: &mut Env) -> Vec<Resource> {
    let mut list = initial(env);
    for from in 0..COUNT {
        spread(env, &mut list, from);
    }
    for (spec, res) in SPECS.iter().zip(&list) {
        if !spec.defence {
            let extra = Mod::number(&format!("Extra{}", spec.name), ModType::Base, res.global);
            let total = Mod::number(
                &format!("{}Total", spec.name),
                ModType::Base,
                res.gained_total,
            );
            env.db.add_list(&[
                extra.with_source("Conversion"),
                total.with_source("Conversion"),
            ]);
        }
    }
    list
}
