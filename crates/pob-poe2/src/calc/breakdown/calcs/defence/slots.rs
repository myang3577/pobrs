//! The sources of armour, evasion, energy shield, ward, life, and mana (`breakdown.slot`,
//! `CalcDefence.lua:990-1434`).

use pob_core::breakdown::{Breakdowns, CalcBreakdown, SlotRow, slot_table};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::conversion::{self, Resource};
use crate::calc::items::SlotDefence;
use crate::calc::setup::Env;

/// The armour slots in upstream order.
const ARMOUR_SLOTS: [&str; 6] = [
    "Helmet",
    "Gloves",
    "Boots",
    "Body Armour",
    "Weapon 2",
    "Weapon 3",
];

/// Global switches that change the rows.
struct Rules {
    /// Multipliers of the bases of the body armour: ward, energy shield, armour, evasion.
    body: [f64; 4],
    es_to_ward: bool,
    armour_es_to_life: bool,
}

impl Rules {
    fn read(db: &dyn ModStore) -> Self {
        let cfg = EvalConfig::default();
        let flag = |name: &str| db.flag(&[name], &cfg);
        let mut body = [1.0; 4];
        if flag("DoubleBodyArmourDefence") {
            body = [2.0; 4];
        }
        if flag("Unbreakable") {
            body[2] *= 2.0;
            if flag("IronReflexes") {
                body[3] *= 2.0;
            }
        }
        if flag("ConvertBodyArmourArmourEvasionToWard") {
            let names = ["BodyArmourArmourEvasionToWardPercent"];
            let kept = 1.0 - db.sum(ModType::Base, &names, &cfg) / 100.0;
            body[2] *= kept;
            body[3] *= kept;
        }
        Self {
            body,
            es_to_ward: flag("EnergyShieldToWard"),
            armour_es_to_life: flag("ConvertArmourESToLife"),
        }
    }

    /// The bases of an armour piece that the rows show: ward, energy shield, armour, evasion.
    fn bases(&self, slot: &SlotDefence) -> [f64; 4] {
        let bases = [slot.ward, slot.energy_shield, slot.armour, slot.evasion];
        if slot.slot == "Body Armour" {
            std::array::from_fn(|i| bases[i] * self.body[i])
        } else {
            bases
        }
    }
}

/// The rows of each table, by name.
#[derive(Default)]
struct Tables(Vec<(&'static str, Vec<SlotRow>)>);

impl Tables {
    fn push(&mut self, name: &'static str, row: SlotRow) {
        match self.0.iter_mut().find(|(table, _)| *table == name) {
            Some((_, rows)) => rows.push(row),
            None => self.0.push((name, vec![row])),
        }
    }

    fn take(&mut self, name: &str) -> Vec<SlotRow> {
        self.0
            .iter_mut()
            .find(|(table, _)| *table == name)
            .map_or_default(|(_, rows)| std::mem::take(rows))
    }
}

/// Rows of one source: ward, energy shield, armour, and evasion with their bases.
fn defence_rows(
    db: &dyn ModStore,
    rules: &Rules,
    (cfg, esa): (&EvalConfig, Option<&str>),
    bases: [f64; 4],
) -> Vec<(&'static str, SlotRow)> {
    let [ward, energy_shield, armour, evasion] = bases;
    let row = |base: f64, names: &[&str]| SlotRow::new(db, cfg, (base, None), names);
    let with_esa = |names: &[&'static str]| {
        let mut names: Vec<&str> = names.to_vec();
        names.extend(esa);
        names
    };
    let mut rows = Vec::new();
    if ward > 0.0 {
        let mut ward_row = row(ward, &["Ward", "Defences"]);
        if rules.es_to_ward {
            ward_row = ward_row.with_inc(db, cfg, &["Ward", "Defences", "EnergyShield"]);
        }
        rows.push(("Ward", ward_row));
    }
    if energy_shield > 0.0 {
        if rules.es_to_ward {
            let es_row = row(energy_shield, &["EnergyShield", "Defences"]).without_inc();
            rows.push(("EnergyShield", es_row));
        } else if !rules.armour_es_to_life || esa.is_none() {
            let names = with_esa(&["EnergyShield", "Defences"]);
            rows.push(("EnergyShield", row(energy_shield, &names)));
        }
    }
    if armour > 0.0 {
        let names = with_esa(&["Armour", "ArmourAndEvasion", "Defences"]);
        rows.push(("Armour", row(armour, &names)));
    }
    if evasion > 0.0 {
        let names = ["Evasion", "ArmourAndEvasion", "Defences"];
        rows.push(("Evasion", row(evasion, &names)));
    }
    rows
}

/// The rows of the bases that other resources convert into `target`.
fn gained_rows(env: &Env, target: &'static str, resource: &Resource, tables: &mut Tables) {
    let names = conversion::mod_names(target);
    for gained in &resource.gained {
        let slot = gained
            .slot
            .and_then(|slot| env.gear.slots.get(slot))
            .map(|slot| slot.slot.as_str());
        let cfg = EvalConfig {
            slot_name: slot.map(str::to_owned),
            ..EvalConfig::default()
        };
        let row = SlotRow::new(&env.db, &cfg, (gained.base, None), names);
        let row = if gained.from_defence {
            let name = format!("{} to {target} conversion", gained.from);
            row.with_source(slot.unwrap_or("Global"), &name)
        } else {
            row.with_source("Conversion", &format!("{} to {target}", gained.from))
        };
        tables.push(target, row);
    }
}

/// Sets `breakdown.Ward`, `EnergyShield`, `Armour`, and `Evasion`, and the tables of
/// `breakdown.Life` and `Mana`: the armour pieces, the global bases, and the conversions.
/// `item_name` names the item of a slot.
pub(in crate::calc) fn slots(
    b: &mut Breakdowns,
    env: &Env,
    converted: &[Resource],
    item_name: impl Fn(&str) -> String,
) {
    let db = &env.db;
    let rules = Rules::read(db);
    let mut tables = Tables::default();
    for name in ARMOUR_SLOTS {
        let Some(slot) = env.gear.slots.iter().find(|slot| slot.slot == name) else {
            continue;
        };
        let cfg = EvalConfig {
            slot_name: Some(name.to_owned()),
            ..EvalConfig::default()
        };
        let esa = format!("{name}ESAndArmour");
        let label = item_name(name);
        for (table, row) in defence_rows(db, &rules, (&cfg, Some(&esa)), rules.bases(slot)) {
            tables.push(table, row.with_item(name, &label));
        }
    }
    let cfg = EvalConfig::default();
    let base = |names: &[&str]| db.sum(ModType::Base, names, &cfg);
    let global = [
        base(&["Ward"]),
        base(&["EnergyShield"]),
        base(&["Armour", "ArmourAndEvasion"]),
        base(&["Evasion", "ArmourAndEvasion"]),
    ];
    for (table, row) in defence_rows(db, &rules, (&cfg, None), global) {
        tables.push(table, row.with_source("Global", ""));
    }
    for target in conversion::names() {
        if let Some(resource) = conversion::find(converted, target) {
            gained_rows(env, target, resource, &mut tables);
        }
    }
    for name in ["Ward", "EnergyShield", "Armour", "Evasion"] {
        let table = slot_table(tables.take(name));
        b.set_breakdown(
            name,
            CalcBreakdown {
                lines: Vec::new(),
                tables: vec![table],
                radius: None,
                mods: Vec::new(),
            },
        );
    }
    for name in ["Life", "Mana"] {
        let rows = tables.take(name);
        if !rows.is_empty() {
            b.entry(name).tables = vec![slot_table(rows)];
        }
    }
}
