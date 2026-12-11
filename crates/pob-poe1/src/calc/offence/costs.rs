//! Skill costs (`CalcOffence.lua`, "Calculate costs") and the cost per second.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::skill::MainSkill;
use super::skill::player::Player;
use crate::calc::buffs::auras::reserved_percent;
use crate::calc::modlib::{modifier, round, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// A cost resource of `costs.order`.
struct Resource {
    key: &'static str,
    kind: &'static str,
    upfront: bool,
    percent: bool,
}

const fn res(key: &'static str, kind: &'static str, upfront: bool, percent: bool) -> Resource {
    Resource {
        key,
        kind,
        upfront,
        percent,
    }
}

const ORDER: [Resource; 13] = [
    res("Mana", "Mana", true, false),
    res("Life", "Life", true, false),
    res("ES", "ES", true, false),
    res("Soul", "Soul", true, false),
    res("Rage", "Rage", true, false),
    res("ManaPercent", "Mana", true, true),
    res("LifePercent", "Life", true, true),
    res("ManaPerMinute", "Mana", false, false),
    res("LifePerMinute", "Life", false, false),
    res("ManaPercentPerMinute", "Mana", false, true),
    res("LifePercentPerMinute", "Life", false, true),
    res("ESPerMinute", "ES", false, false),
    res("ESPercentPerMinute", "ES", false, true),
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
pub(super) fn calculate(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let ctx = Ctx { db, cfg };
    if !ctx.flag("HasNoCost") {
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
            let has_raw = match r.kind {
                "Mana" => true,
                // The life cost that energy shield replaces has a raw value.
                "Life" => r.key != "LifePercent" && ctx.flag("CostESInsteadOfManaOrLife"),
                _ => false,
            };
            if has_raw {
                out.set(&format!("{key}CostRaw"), raw);
            }
        }
    }
}

fn flag_of(out: &Poe1CalcOutput, name: &str) -> bool {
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
        out.set(&key, out.stat(&key) + cost * use_speed * refund);
    }
}

/// Energy shield that pays mana costs.
fn paying_shield(out: &Poe1CalcOutput) -> f64 {
    if flag_of(out, "EnergyShieldProtectsMana") {
        out.stat("EnergyShield")
    } else {
        0.0
    }
}

/// Sets `{Life,Mana,Rage,ES}CostWarning` when the cost of the main skill is more than the pool that
/// pays it (`Calcs.lua:425-443`).
pub(super) fn set_warnings(env: &Env<'_>, skill: &MainSkill<'_>, out: &mut Poe1CalcOutput) {
    for cost in unpayable_costs((skill, env), out, out) {
        out.set_flag(&format!("{cost}Warning"), true);
    }
}

/// Sets the lists of the skills that cost more than the pools that pay them
/// (`Calcs.lua:425-455`).
pub(in crate::calc) fn list_unpayable_skills(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let player = Player::new(env, &env.db, out);
    for (index, candidate) in player.candidates().iter().enumerate() {
        let skill = &candidate.skill;
        let mut costs = Poe1CalcOutput::default();
        calculate(skill, &candidate.db, &candidate.cfg, &mut costs);
        let lists = warning_lists((skill, env), out, &costs);
        if lists.is_empty() {
            continue;
        }
        // Triggers and mirages change the cost. The calculation of the skill has them, but it
        // takes time.
        let calculated = warning_lists((skill, env), out, &player.outputs((index, candidate), 0));
        for list in lists.into_iter().filter(|list| calculated.contains(list)) {
            let names = out.text.entry(list).or_default();
            if !names.is_empty() {
                names.push_str(", ");
            }
            names.push_str(&skill.skill.name);
        }
    }
}

/// The names of the warning lists that a skill with the costs `costs` belongs to.
fn warning_lists(
    skill: (&MainSkill<'_>, &Env<'_>),
    out: &Poe1CalcOutput,
    costs: &Poe1CalcOutput,
) -> Vec<String> {
    let flat = unpayable_costs(skill, out, costs)
        .into_iter()
        .map(|cost| format!("{cost}WarningList"));
    let percent = ["Life", "Mana"]
        .into_iter()
        .filter(|pool| {
            let left = out.stat(&format!("{pool}UnreservedPercent"));
            let cost = costs.stats.get(&format!("{pool}PercentCost"));
            cost.is_some_and(|&cost| left < cost)
        })
        .map(|pool| format!("{pool}PercentCostPercentCostWarningList"));
    flat.chain(percent).collect()
}

/// The names of the `costs` of a skill that are more than the pools in `out`. The skill also pays
/// with what it reserves.
fn unpayable_costs(
    (skill, env): (&MainSkill<'_>, &Env<'_>),
    out: &Poe1CalcOutput,
    costs: &Poe1CalcOutput,
) -> Vec<&'static str> {
    let shield = paying_shield(out);
    let mut unpayable = Vec::new();
    for (pool, cost) in [
        ("LifeUnreserved", "LifeCost"),
        ("ManaUnreserved", "ManaCost"),
        ("Rage", "RageCost"),
        ("EnergyShield", "ESCost"),
    ] {
        let extra = if cost == "ManaCost" { shield } else { 0.0 };
        let missing = costs
            .stats
            .get(cost)
            .map_or(0.0, |cost| cost - extra - out.stat(pool));
        if missing > 0.0 && reserved(env, skill, pool, out) < missing {
            unpayable.push(cost);
        }
    }
    unpayable
}

/// How much of the unreserved pool `pool` the skill reserves as a percentage.
fn reserved(env: &Env<'_>, skill: &MainSkill<'_>, pool: &str, out: &Poe1CalcOutput) -> f64 {
    let index = match pool {
        "ManaUnreserved" => 0,
        "LifeUnreserved" => 1,
        _ => return 0.0,
    };
    let Some(group) = skill.group() else {
        return 0.0;
    };
    let percent = reserved_percent(env, group, skill.skill)[index];
    (out.stat(["Mana", "Life"][index]) * percent / 100.0).ceil()
}
