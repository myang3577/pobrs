//! Skill costs (`CalcOffence.lua`, "Calculate costs") and the cost per second.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::skill::MainSkill;

mod warnings;

pub(in crate::calc) use self::warnings::{list_unpayable_skills, set_warnings};
use crate::calc::breakdown::calcs::offence::costs::{self as breakdown, CostSteps};
use crate::calc::modlib::{self, modifier, round, skill_data_num};
use crate::calc::output::Poe1CalcOutput;

/// A cost resource of `costs.order`.
struct Resource {
    key: &'static str,
    kind: &'static str,
    upfront: bool,
    percent: bool,
    /// Name of the resource in the breakdowns.
    text: &'static str,
}

const fn res(
    key: &'static str,
    (kind, text): (&'static str, &'static str),
    upfront: bool,
    percent: bool,
) -> Resource {
    Resource {
        key,
        kind,
        upfront,
        percent,
        text,
    }
}

const ORDER: [Resource; 13] = [
    res("Mana", ("Mana", "mana"), true, false),
    res("Life", ("Life", "life"), true, false),
    res("ES", ("ES", "ES"), true, false),
    res("Soul", ("Soul", "soul"), true, false),
    res("Rage", ("Rage", "rage"), true, false),
    res("ManaPercent", ("Mana", "mana"), true, true),
    res("LifePercent", ("Life", "life"), true, true),
    res("ManaPerMinute", ("Mana", "mana/s"), false, false),
    res("LifePerMinute", ("Life", "life/s"), false, false),
    res("ManaPercentPerMinute", ("Mana", "mana/s"), false, true),
    res("LifePercentPerMinute", ("Life", "life/s"), false, true),
    res("ESPerMinute", ("ES", "ES/s"), false, false),
    res("ESPercentPerMinute", ("ES", "ES/s"), false, true),
];

#[derive(Clone, Copy, Default)]
struct Cost {
    base: f64,
    no_mult: f64,
    final_base: f64,
    /// Only the mana cost has a raw value upstream.
    raw: f64,
    total: f64,
}

impl Cost {
    fn clear(&mut self) {
        self.base = 0.0;
        self.no_mult = 0.0;
        self.final_base = 0.0;
        self.raw = 0.0;
    }
}

/// Scales `value` by `factor` and rounds away from the base value like the upstream chain of
/// `m_ceil` for decreases and `m_floor` for increases.
fn scale(value: f64, factor: f64, down: bool) -> f64 {
    let scaled = factor * value;
    (if down { scaled.ceil() } else { scaled.floor() }).max(0.0)
}

struct Ctx<'a> {
    db: &'a dyn ModStore,
    cfg: &'a EvalConfig,
}

impl Ctx<'_> {
    fn sum(&self, names: &[&str]) -> f64 {
        self.db.sum(ModType::Base, names, self.cfg)
    }

    fn flag(&self, name: &str) -> bool {
        self.db.flag(&[name], self.cfg)
    }

    /// First pass: base costs, with the conversions of life and energy shield costs.
    fn base_costs(&self, skill: &MainSkill<'_>, supports_mult: f64) -> [Cost; 13] {
        let mut costs = [Cost::default(); 13];
        let additional_life = self.sum(&["ManaCostAsLifeCost"]) / 100.0;
        let additional_es = self.sum(&["ManaCostAsEnergyShieldCost"]) / 100.0;
        let hybrid_life = self.sum(&["HybridManaAndLifeCost_Life"]) / 100.0;
        for (i, r) in ORDER.iter().enumerate() {
            let divisor = if r.upfront { 1.0 } else { 60.0 };
            let override_name = format!("Base{}CostOverride", r.key);
            let skill_cost = self
                .db
                .override_val(&[override_name.as_str()], self.cfg)
                .and_then(|v| v.as_number())
                .or_else(|| skill.level?.cost.get(r.key).copied());
            let mut base = round(skill_cost.map_or(0.0, |c| c / divisor) * 100.0) / 100.0;
            let no_mult = self.sum(&[&format!("{}CostNoMult", r.key)]);
            let mut total = 0.0;
            if r.upfront {
                base += self.sum(&[&format!("{}CostBase", r.key)]);
                total = self.sum(&[&format!("{}Cost", r.key), "Cost"]);
            }
            let mut cost = Cost {
                base,
                no_mult,
                final_base: (base * supports_mult).floor() + no_mult,
                raw: base * supports_mult + no_mult,
                total,
            };
            match r.kind {
                "Life" => {
                    self.convert_life(&mut costs, i, &mut cost, (additional_life, hybrid_life));
                }
                "ES" => self.convert_es(&mut costs, i, &mut cost, additional_es),
                _ => {}
            }
            costs[i] = cost;
        }
        costs
    }

    fn convert_life(&self, costs: &mut [Cost; 13], i: usize, cost: &mut Cost, conv: (f64, f64)) {
        let (additional, hybrid) = conv;
        let mana_name = ORDER[i].key.replace("Life", "Mana");
        let mana = ORDER.iter().position(|r| r.key == mana_name).unwrap_or(0);
        let upfront = ORDER[i].upfront;
        let mana_key = ORDER[mana].key;
        if self.flag("CostLifeInsteadOfMana") {
            if upfront {
                let mana_total = self.sum(&[&format!("{mana_key}Cost")]);
                cost.total += mana_total.max(0.0);
                costs[mana].total -= mana_total;
            }
            cost.base += costs[mana].base;
            cost.no_mult += costs[mana].no_mult;
            cost.final_base += costs[mana].final_base;
            costs[mana].clear();
        } else if (additional > 0.0 || hybrid > 0.0) && !self.flag("CostESInsteadOfManaOrLife") {
            cost.base = costs[mana].base;
            cost.final_base += round(costs[mana].final_base * (hybrid + additional));
            if upfront && hybrid > 0.0 {
                let flat = self.sum(&[&format!("{mana_key}Cost")]).max(0.0);
                cost.total += round(flat * hybrid);
            }
        }
    }

    fn convert_es(&self, costs: &mut [Cost; 13], i: usize, cost: &mut Cost, additional: f64) {
        let key = ORDER[i].key;
        let index_of = |from: &str| {
            ORDER
                .iter()
                .position(|r| r.key == key.replace("ES", from))
                .unwrap_or(0)
        };
        let (mana, life) = (index_of("Mana"), index_of("Life"));
        if self.flag("CostESInsteadOfManaOrLife") {
            if ORDER[i].upfront {
                let mana_total = self.sum(&[&format!("{}Cost", ORDER[mana].key)]);
                let life_total = self.sum(&[&format!("{}Cost", ORDER[life].key)]);
                cost.total += mana_total.max(0.0) + life_total.max(0.0);
                costs[mana].total -= mana_total;
                costs[life].total -= life_total;
            }
            for other in [mana, life] {
                cost.base += costs[other].base;
                cost.no_mult += costs[other].no_mult;
                cost.final_base += costs[other].final_base;
                costs[other].clear();
            }
        } else if additional > 0.0 {
            cost.base = costs[mana].base;
            cost.final_base += round(costs[mana].final_base * additional);
        }
    }

    /// Whether the cost has a raw value. The life cost that energy shield replaces has one.
    fn has_raw(&self, r: &Resource) -> bool {
        match r.kind {
            "Mana" => true,
            "Life" => r.key != "LifePercent" && self.flag("CostESInsteadOfManaOrLife"),
            _ => false,
        }
    }

    /// Writes `breakdown[costName]`.
    fn record_breakdown(
        &self,
        (r, c): (&Resource, &Cost),
        key: &str,
        mults: (f64, f64),
        cost: f64,
        out: &mut Poe1CalcOutput,
    ) {
        if let Some(b) = out.skill_breakdown() {
            let steps = self.cost_steps(r, c, mults, cost);
            breakdown::cost(b, &format!("{key}Cost"), &steps);
        }
    }

    /// The steps of the cost of one resource, for its breakdown.
    fn cost_steps(
        &self,
        r: &Resource,
        c: &Cost,
        (mult, hybrid_life): (f64, f64),
        cost: f64,
    ) -> CostSteps<'static> {
        let kind_cost = format!("{}Cost", r.kind);
        let soul = r.kind == "Soul";
        let inc_names: &[&str] = if soul {
            &[&kind_cost]
        } else {
            &[&kind_cost, "Cost"]
        };
        let instead_of_mana = self.flag("CostLifeInsteadOfMana");
        let conversion = match r.kind {
            "Life" if !instead_of_mana => {
                Some(hybrid_life + self.sum(&["ManaCostAsLifeCost"]) / 100.0)
            }
            "ES" if !instead_of_mana && !self.flag("CostESInsteadOfManaOrLife") => {
                Some(self.sum(&["ManaCostAsEnergyShieldCost"]) / 100.0)
            }
            _ => None,
        };
        CostSteps {
            text: r.text,
            upfront: r.upfront,
            percent: r.percent,
            base: c.base,
            mult,
            no_mult: c.no_mult,
            conversion: conversion.filter(|share| *share != 0.0),
            inc: self.db.sum(ModType::Inc, inc_names, self.cfg),
            more_cost: if soul {
                1.0
            } else {
                self.db.more(&["Cost"], self.cfg)
            },
            more_type: self.db.more(&[&kind_cost], self.cfg),
            efficiency: modifier(
                self.db,
                self.cfg,
                &[&format!("{}CostEfficiency", r.kind), "CostEfficiency"],
            ),
            total: c.total,
            hybrid_life: (r.kind == "Mana" && hybrid_life > 0.0).then_some(hybrid_life),
            cost,
        }
    }

    /// Second pass: final cost of one resource. Returns the cost and the raw mana cost.
    fn final_cost(&self, r: &Resource, c: &Cost, hybrid_life: f64) -> (f64, f64) {
        let kind_cost = format!("{}Cost", r.kind);
        let efficiency = modifier(
            self.db,
            self.cfg,
            &[&format!("{}CostEfficiency", r.kind), "CostEfficiency"],
        );
        if efficiency <= 0.0 {
            // No efficiency makes the cost unbounded. The output drops the infinite stat.
            return (f64::INFINITY, f64::INFINITY);
        }
        let inc = self.db.sum(ModType::Inc, &[&kind_cost], self.cfg);
        let more_type = self.db.more(&[&kind_cost], self.cfg);
        let whole = |v: f64| if r.upfront && !r.percent { round(v) } else { v };
        if r.kind == "Soul" {
            let flat = (c.base + c.no_mult).floor();
            let cost = (1.0 + inc / 100.0) * flat.max(0.0) * more_type;
            return (
                (whole(cost.max(0.0) / efficiency).max(0.0) + c.total).max(0.0),
                0.0,
            );
        }
        let inc_all = self
            .db
            .sum(ModType::Inc, &[kind_cost.as_str(), "Cost"], self.cfg);
        let more_cost = self.db.more(&["Cost"], self.cfg);
        let raw = ((1.0 + inc_all / 100.0) * c.raw * more_type * more_cost / efficiency).max(0.0)
            + c.total;
        let mut cost = scale(c.final_base, 1.0 + inc_all / 100.0, inc_all < 0.0);
        cost = scale(cost, more_type, more_type < 1.0);
        cost = scale(cost, more_cost, more_cost < 1.0);
        cost = whole((cost / efficiency).max(0.0));
        cost = (cost + c.total).max(0.0);
        if r.kind == "Mana" && hybrid_life > 0.0 {
            return (
                ((1.0 - hybrid_life) * cost).floor().max(0.0),
                ((1.0 - hybrid_life) * raw.max(0.0)).max(0.0),
            );
        }
        (cost, raw.max(0.0))
    }
}

/// Sets the `*Cost`, `*HasCost`, and `ManaCostRaw` stats. `ManaCostPayablePool` is set by the
/// caller.
pub(in crate::calc::offence) fn calculate(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let ctx = Ctx { db, cfg };
    if ctx.flag("HasNoCost") {
        return;
    }
    {
        let support_mult = MainSkill::support_mana_multiplier(db, cfg);
        let hybrid_life = ctx.sum(&["HybridManaAndLifeCost_Life"]) / 100.0;
        let costs = ctx.base_costs(skill, support_mult);
        for (r, c) in ORDER.iter().zip(&costs) {
            let key = if r.upfront {
                r.key.to_owned()
            } else {
                r.key.replace("Minute", "Second")
            };
            let has = c.base > 0.0 || c.total > 0.0 || c.no_mult > 0.0 || c.final_base > 0.0;
            out.set_flag(&format!("{key}HasCost"), has);
            let (cost, raw) = ctx.final_cost(r, c, hybrid_life);
            out.set(&format!("{key}Cost"), cost);
            if has {
                ctx.record_breakdown((r, c), &key, (support_mult, hybrid_life), cost, out);
            }
            if ctx.has_raw(r) {
                out.set(&format!("{key}CostRaw"), raw);
            }
        }
    }
}

pub(super) fn flag_of(out: &Poe1CalcOutput, name: &str) -> bool {
    out.flags.get(name).copied().unwrap_or(false)
}

/// Uses per second of the skill for per-second cost (`CalcOffence.lua:5981-5996`).
/// Traps and mines use their cooldown or placement rate. Traps without a cooldown use the normal
/// skill rate until `TrapThrowingSpeed` is calculated.
fn per_second_speed(
    skill: &MainSkill<'_>,
    speed: f64,
    cooldown: Option<f64>,
    repeats: f64,
    out: &Poe1CalcOutput,
) -> f64 {
    if skill.has_flag("trap") || skill.has_flag("mine") {
        let trap_or_mine_cd = out
            .stats
            .get("TrapCooldown")
            .copied()
            .or(cooldown)
            .filter(|&c| c > 0.0);
        if let Some(cd) = trap_or_mine_cd {
            return 1.0 / cd;
        }
        if let Some(throw_speed) = out
            .stats
            .get("TrapThrowingSpeed")
            .or_else(|| out.stats.get("MineLayingSpeed"))
            .copied()
        {
            return throw_speed;
        }
    }
    if skill.has_flag("totem") {
        if repeats <= 0.0 {
            return 0.0;
        }
        let placement = out.stat("TotemPlacementSpeed");
        let rate = match cooldown {
            Some(c) if c > 0.0 && placement <= 0.0 => 1.0 / c,
            _ => placement,
        };
        return rate / repeats;
    }
    if repeats <= 0.0 {
        return 0.0;
    }
    let rate = match cooldown {
        Some(c) if c > 0.0 && speed <= 0.0 => 1.0 / c,
        _ => speed,
    };
    rate / repeats
}

/// Time between two uses of a spell that waits for all its seals (`CalcOffence.lua`,
/// "full unleash").
fn full_unleash_time(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    let placed = ["trap", "mine", "totem"]
        .iter()
        .any(|flag| skill.has_flag(flag));
    let global = EvalConfig::default();
    let waits = db.flag(&["HasSeals"], &global) && db.flag(&["UseMaxUnleash"], &global);
    if placed || !waits {
        return None;
    }
    skill_data_num(db, cfg, "hitTimeOverride")
}

fn refund_multiplier(db: &dyn ModStore, cfg: &EvalConfig, resource: &str) -> f64 {
    if resource == "Mana" && db.flag(&["Every2UseManaCostRefund"], cfg) {
        0.5
    } else {
        1.0
    }
}

/// Sets the cost per second of upfront costs for skills without a per-second cost.
pub(super) fn per_second(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    repeats: f64,
    cooldown: Option<f64>,
    out: &mut Poe1CalcOutput,
) {
    let speed = out.stat("Speed");
    if !(speed > 0.0 || cooldown.is_some_and(|c| c > 0.0)) {
        return;
    }
    let shield_protects = db.flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    let use_speed = match full_unleash_time(skill, db, cfg) {
        Some(seconds) if repeats > 0.0 => seconds / repeats,
        _ => per_second_speed(skill, speed, cooldown, repeats, out),
    };
    for r in ORDER.iter().filter(|r| r.upfront) {
        let cost = out.stat(&format!("{}Cost", r.key));
        let has_per_second = flag_of(out, &format!("{}PerSecondHasCost", r.key));
        // Lua treats the zero sum of `ManaCostAsEnergyShieldCost` as true, so only
        // `EnergyShieldProtectsMana` lifts the block.
        let blocked = has_per_second && !shield_protects;
        if !flag_of(out, &format!("{}HasCost", r.key)) || cost <= 0.0 || blocked {
            continue;
        }
        let used = if shield_protects && r.key == "Mana" {
            "ES"
        } else {
            r.key
        };
        let refund = refund_multiplier(db, cfg, used);
        out.set_flag(&format!("{used}PerSecondHasCost"), true);
        let key = format!("{used}PerSecondCost");
        let total = out.stat(&key) + cost * use_speed * refund;
        out.set(&key, total);
        if let Some(b) = out.skill_breakdown() {
            let kind = use_kind(skill, db, cfg);
            breakdown::per_second(b, (r.key, used), (use_speed, kind), refund, total);
        }
    }
}

/// How the skill is used, for the breakdown of its cost per second.
fn use_kind(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> &'static str {
    if skill.has_flag("trap") {
        "trap throwing"
    } else if skill.has_flag("mine") {
        "mine laying"
    } else if skill.has_flag("totem") {
        "totem placement"
    } else if full_unleash_time(skill, db, cfg).is_some() {
        "full unleash"
    } else if modlib::skill_data_flag(db, cfg, "triggered") {
        "trigger"
    } else if skill.is_attack() {
        "attack"
    } else {
        "cast"
    }
}
