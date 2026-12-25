//! Skill costs of the main skill (`CalcOffence.lua:2194-2400` and `6183-6220`).

mod eternal_life;
mod warnings;

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};

use pob_core::breakdown::Breakdowns;

use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offense::costs::CostParts;
use crate::calc::output::CalcOutput;
use crate::calc::skill::skill_type_id;

pub(super) use eternal_life::record_eternal_life_warning;
pub(in crate::calc) use warnings::list_unpayable_skills;

/// One cost of `costs.order`: name, resource type, upfront flag, and percent flag.
struct Kind {
    name: &'static str,
    resource: &'static str,
    upfront: bool,
    percent: bool,
}

const fn kind(name: &'static str, resource: &'static str, upfront: bool, percent: bool) -> Kind {
    Kind {
        name,
        resource,
        upfront,
        percent,
    }
}

/// `costs.order` of upstream.
const ORDER: [Kind; 17] = [
    kind("Mana", "Mana", true, false),
    kind("Life", "Life", true, false),
    kind("ES", "ES", true, false),
    kind("Ward", "Ward", true, false),
    kind("Soul", "Soul", true, false),
    kind("Rage", "Rage", true, false),
    kind("ManaPercent", "Mana", true, true),
    kind("ESPercent", "ES", true, true),
    kind("LifePercent", "Life", true, true),
    kind("WardPercent", "Ward", true, true),
    kind("ManaPerMinute", "Mana", false, false),
    kind("ESPerMinute", "ES", false, false),
    kind("LifePerMinute", "Life", false, false),
    kind("WardPerMinute", "Ward", false, false),
    kind("ManaPercentPerMinute", "Mana", false, true),
    kind("ESPercentPerMinute", "ES", false, true),
    kind("LifePercentPerMinute", "Life", false, true),
];

/// Running values of one cost.
#[derive(Default, Clone, Copy)]
struct Cost {
    base: f64,
    raw: Option<f64>,
    total: f64,
    no_mult: f64,
    final_base: f64,
}

/// Inputs of the cost calculation.
pub(super) struct CostInput<'a> {
    pub db: &'a ModDB<'a>,
    pub cfg: &'a EvalConfig,
    /// Costs of the active gem level by resource name.
    pub gem_cost: Option<&'a BTreeMap<String, f64>>,
    /// Combined skill speed.
    pub speed: f64,
    pub cooldown: Option<f64>,
    /// Whether the skill is used by a totem, which pays the cost per totem placement.
    pub totem: bool,
    /// How the skill is used, for the breakdown of the costs per second: `cast`, `attack`, or
    /// `trigger`.
    pub use_kind: &'static str,
}

fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

fn sum(input: &CostInput, names: &[&str]) -> f64 {
    input.db.sum(ModType::Base, names, input.cfg)
}

/// Multipliers that change how a cost is paid.
struct Conversions {
    mult: f64,
    additional_life: f64,
    additional_es: f64,
    spell_cost_as_es: bool,
    hybrid_life: f64,
    ward_of_life: f64,
    ward_of_mana: f64,
}

fn conversions(input: &CostInput) -> Conversions {
    let more = input.db.more(&["SupportManaMultiplier"], input.cfg);
    Conversions {
        // Upstream `floor(val, 4)` floors with a `+ 0.0001` epsilon (`Common.lua:734`).
        mult: (more * 10_000.0 + 0.0001).floor() / 10_000.0,
        additional_life: sum(input, &["BaseManaCostAsLifeCost"]) / 100.0,
        additional_es: sum(input, &["ManaCostAsEnergyShieldCost"]) / 100.0,
        spell_cost_as_es: input.cfg.skill_types.contains(&skill_type_id("Spell"))
            && input.db.flag(&["SpellCostESInsteadOfMana"], input.cfg),
        hybrid_life: sum(input, &["HybridManaAndLifeCost_Life"]).min(100.0) / 100.0,
        ward_of_life: sum(input, &["WardCostAsPercentOfLifeCost"]) / 100.0,
        ward_of_mana: sum(input, &["WardCostAsPercentOfManaCost"]) / 100.0,
    }
}

/// Base cost of one resource from the gem and the modifiers.
fn base_of(input: &CostInput, entry: &Kind) -> f64 {
    let name = entry.name;
    let override_cost = match input
        .db
        .override_val(&[&format!("Base{name}CostOverride")], input.cfg)
    {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    let gem = override_cost.or_else(|| input.gem_cost.and_then(|c| c.get(name).copied()));
    let divisor = if name.ends_with("PerMinute") {
        60.0
    } else {
        1.0
    };
    round_to(gem.unwrap_or(0.0) / divisor, 2)
}

/// First pass: base, flat, and converted costs of every resource.
fn base_costs(input: &CostInput, conv: &Conversions) -> Vec<Cost> {
    let mut costs: Vec<Cost> = ORDER.iter().map(|_| Cost::default()).collect();
    costs[0].raw = Some(0.0);
    for (idx, entry) in ORDER.iter().enumerate() {
        let name = entry.name;
        let mut base = base_of(input, entry);
        let no_mult = sum(input, &[&format!("{name}CostNoMult")]);
        let mut total = 0.0;
        if entry.upfront {
            base += sum(input, &[&format!("{name}CostBase")]);
            total = sum(input, &[&format!("{name}Cost"), "Cost"]);
        }
        let cost = &mut costs[idx];
        cost.base += base;
        cost.no_mult += no_mult;
        cost.total = total;
        let raw = cost.base * conv.mult + cost.no_mult;
        cost.final_base = raw.floor();
        cost.raw = cost.raw.map(|_| raw);
        convert(input, conv, &mut costs, idx, raw);
    }
    costs
}

/// Index of the cost of the same shape in another resource, for example `Life` to `Mana`.
fn counterpart(idx: usize, from: &str, to: &str) -> usize {
    let name = ORDER[idx].name.replacen(from, to, 1);
    ORDER.iter().position(|k| k.name == name).unwrap_or(idx)
}

fn replace_mana(input: &CostInput, costs: &mut [Cost], idx: usize, mana: usize) {
    let mana_cost = costs[mana];
    let cost = &mut costs[idx];
    cost.base += mana_cost.base;
    cost.no_mult += mana_cost.no_mult;
    cost.final_base += mana_cost.final_base;
    let mana_total = if ORDER[idx].upfront {
        sum(input, &[&format!("{}Cost", ORDER[mana].name)])
    } else {
        0.0
    };
    cost.total += mana_total.max(0.0);
    costs[mana] = Cost {
        raw: Some(0.0),
        total: mana_cost.total - mana_total,
        ..Cost::default()
    };
}

/// Costs that pay in another resource (life instead of mana, hybrid, energy shield, ward).
fn convert(input: &CostInput, conv: &Conversions, costs: &mut [Cost], idx: usize, raw: f64) {
    match ORDER[idx].resource {
        "Life" => {
            let mana = counterpart(idx, "Life", "Mana");
            let mana_cost = costs[mana];
            if input.db.flag(&["CostLifeInsteadOfMana"], input.cfg) {
                replace_mana(input, costs, idx, mana);
            } else if conv.additional_life > 0.0 || conv.hybrid_life > 0.0 {
                let cost = &mut costs[idx];
                cost.base = mana_cost.base;
                cost.final_base = (raw
                    + (mana_cost.final_base * conv.hybrid_life).round()
                    + (cost.base * conv.mult).floor() * conv.additional_life)
                    .round();
                if ORDER[idx].upfront && conv.hybrid_life > 0.0 {
                    let mana_sum = sum(input, &[&format!("{}Cost", ORDER[mana].name)]).max(0.0);
                    cost.total += (mana_sum * conv.hybrid_life).round();
                }
            }
        }
        "ES" => {
            let mana = counterpart(idx, "ES", "Mana");
            if conv.spell_cost_as_es {
                replace_mana(input, costs, idx, mana);
            } else if conv.additional_es > 0.0 {
                costs[idx].base = costs[mana].base;
                costs[idx].final_base =
                    (raw + (costs[mana].final_base * conv.additional_es).round()).round();
            }
        }
        "Ward" if ORDER[idx].name == "Ward" => {
            let other = (costs[0].final_base * conv.ward_of_mana).round()
                + (costs[1].final_base * conv.ward_of_life).round();
            if other > 0.0 {
                costs[idx].base += other;
                costs[idx].final_base += other;
            }
        }
        _ => {}
    }
}

/// `m_floor` or `m_ceil` of a scaled cost, depending on the direction of the change.
fn scale(value: f64, factor: f64, lowers: bool) -> f64 {
    let scaled = factor * value;
    (if lowers {
        scaled.ceil()
    } else {
        scaled.floor()
    })
    .max(0.0)
}

/// Cost efficiency of a resource type (`calcLib.mod` of `<Type>CostEfficiency`).
fn efficiency_of(input: &CostInput, kind: &str) -> f64 {
    let names = [&format!("{kind}CostEfficiency") as &str, "CostEfficiency"];
    (1.0 + input.db.sum(ModType::Inc, &names, input.cfg) / 100.0) * input.db.more(&names, input.cfg)
}

/// Cost of a resource that generic cost modifiers do not change (soul).
fn unscaled_cost(input: &CostInput, kind: &str, cost: &Cost, efficiency: f64) -> f64 {
    let more_type = input.db.more(&[&format!("{kind}Cost")], input.cfg);
    let inc = input
        .db
        .sum(ModType::Inc, &[&format!("{kind}Cost")], input.cfg);
    let value = ((1.0 + inc / 100.0) * (cost.base + cost.no_mult).floor()).max(0.0);
    let scaled = (more_type * value).max(0.0);
    if efficiency > 0.0 {
        (scaled / efficiency).max(0.0)
    } else if scaled > 0.0 {
        f64::INFINITY
    } else {
        0.0
    }
}

/// Cost and raw cost of a resource with the increased, more, and cost efficiency modifiers.
fn scaled_cost(input: &CostInput, kind: &str, cost: &Cost, efficiency: f64) -> (f64, Option<f64>) {
    let more_type = input.db.more(&[&format!("{kind}Cost")], input.cfg);
    let more_cost = input.db.more(&["Cost"], input.cfg);
    let inc = input
        .db
        .sum(ModType::Inc, &[&format!("{kind}Cost"), "Cost"], input.cfg);
    let div = |v: f64| {
        if efficiency > 0.0 {
            (v / efficiency).max(0.0)
        } else if v > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    };
    let raw = cost
        .raw
        .map(|raw| div((1.0 + inc / 100.0) * raw * more_type * more_cost) + cost.total);
    let mut value = scale(cost.final_base, 1.0 + inc / 100.0, inc < 0.0);
    value = scale(value, more_type, more_type < 1.0);
    value = scale(value, more_cost, more_cost < 1.0);
    (div(value), raw)
}

/// Output name of a cost: per-minute costs are reported per second.
fn output_name(entry: &Kind) -> String {
    if entry.upfront {
        entry.name.to_owned()
    } else {
        entry.name.replace("Minute", "Second")
    }
}

/// Final value and raw value of one cost.
fn final_cost(
    input: &CostInput,
    conv: &Conversions,
    entry: &Kind,
    cost: &Cost,
) -> (f64, Option<f64>) {
    let efficiency = efficiency_of(input, entry.resource);
    let (mut value, mut raw) = if entry.resource == "Soul" {
        (unscaled_cost(input, entry.resource, cost, efficiency), None)
    } else {
        scaled_cost(input, entry.resource, cost, efficiency)
    };
    if entry.upfront && !entry.percent {
        value = value.round();
    }
    value = (value + cost.total).max(0.0);
    if entry.resource == "Mana" && conv.hybrid_life > 0.0 {
        value = ((1.0 - conv.hybrid_life) * value).floor().max(0.0);
        raw = raw.map(|r| ((1.0 - conv.hybrid_life) * r).max(0.0));
    }
    (value, raw)
}

/// Second pass: sets the `<Resource>Cost` outputs and returns upfront `(name, has_cost, value)`
/// entries (preserving non-finite infinite costs before `CalcOutput::set` omits them).
fn emit_costs(
    input: &CostInput,
    conv: &Conversions,
    costs: &[Cost],
    out: &mut CalcOutput,
) -> Vec<(&'static str, bool, f64)> {
    let mut upfront = Vec::new();
    for (entry, cost) in ORDER.iter().zip(costs) {
        let name = output_name(entry);
        let has_cost =
            cost.base > 0.0 || cost.total > 0.0 || cost.no_mult > 0.0 || cost.final_base > 0.0;
        out.set_flag(&format!("{name}HasCost"), has_cost);
        let (value, raw) = final_cost(input, conv, entry, cost);
        if has_cost && let Some(b) = out.breakdown() {
            cost_breakdown(b, input, conv, (entry, cost), value);
        }
        out.set(&format!("{name}Cost"), value);
        if let Some(raw) = raw {
            out.set(&format!("{name}CostRaw"), raw.max(0.0));
        }
        if entry.upfront {
            upfront.push((entry.name, has_cost, value));
        }
    }
    upfront
}

/// `breakdown[costName]` of one cost.
fn cost_breakdown(
    b: &mut Breakdowns,
    input: &CostInput,
    conv: &Conversions,
    (entry, cost): (&Kind, &Cost),
    value: f64,
) {
    let kind = entry.resource;
    let soul = kind == "Soul";
    let type_names = [&format!("{kind}Cost") as &str];
    let inc_names: &[&str] = if soul {
        &type_names
    } else {
        &[type_names[0], "Cost"]
    };
    let life_instead = input.db.flag(&["CostLifeInsteadOfMana"], input.cfg);
    let conversion = match kind {
        "Life" if !life_instead => conv.hybrid_life + conv.additional_life,
        "ES" if !life_instead => conv.additional_es,
        _ => 0.0,
    };
    let parts = CostParts {
        name: format!("{}Cost", output_name(entry)),
        text: cost_text(entry),
        percent: entry.percent,
        upfront: entry.upfront,
        base: cost.base,
        mult: conv.mult,
        no_mult: cost.no_mult,
        conversion,
        inc: input.db.sum(ModType::Inc, inc_names, input.cfg),
        more_cost: if soul {
            1.0
        } else {
            input.db.more(&["Cost"], input.cfg)
        },
        more_type: input.db.more(&type_names, input.cfg),
        efficiency: efficiency_of(input, kind),
        total: cost.total,
        paid_with_life: if kind == "Mana" {
            conv.hybrid_life
        } else {
            0.0
        },
        value,
    };
    calcs::offense::costs::write(b, &parts);
}

/// The resource of a cost in upstream's text, such as `mana/s`.
fn cost_text(entry: &Kind) -> String {
    let text = match entry.resource {
        "Mana" => "mana",
        "Life" => "life",
        "Ward" => "runic ward",
        "Soul" => "soul",
        "Rage" => "rage",
        _ => "ES",
    };
    if entry.upfront {
        text.to_owned()
    } else {
        format!("{text}/s")
    }
}

fn reload_use_speed(out: &CalcOutput) -> Option<f64> {
    let reload = out.number("EffectiveReloadTime")?;
    if out.number("EffectiveBoltCount").unwrap_or(0.0) <= 0.0 {
        return Some(0.0);
    }
    let total = out.number("TotalFiringTime").unwrap_or(0.0) + reload;
    Some(if total > 0.0 { 1.0 / total } else { 0.0 })
}

/// Casts or uses per second that upfront costs convert to costs per second
/// (`CalcOffence.lua:6198-6213`).
fn use_speed(input: &CostInput, out: &CalcOutput, repeats: f64) -> f64 {
    if input.totem {
        let placement = out.number("TotemPlacementSpeed").unwrap_or(0.0);
        let speed = match input.cooldown {
            Some(cooldown) if cooldown > 0.0 && placement <= 0.0 => 1.0 / cooldown,
            _ => placement,
        };
        return if repeats > 0.0 { speed / repeats } else { 0.0 };
    }
    if let Some(speed) = reload_use_speed(out) {
        return speed;
    }
    let speed = match input.cooldown {
        Some(cooldown) if cooldown > 0.0 && input.speed <= 0.0 => 1.0 / cooldown,
        _ => input.speed,
    };
    if repeats > 0.0 { speed / repeats } else { 0.0 }
}

/// How the skill uses its costs per second (`timeType`).
fn use_kind(input: &CostInput, out: &CalcOutput) -> &'static str {
    if input.totem {
        "totem placement"
    } else if reload_use_speed(out).is_some() {
        "effective reload"
    } else {
        input.use_kind
    }
}

/// Converts upfront costs to costs per second of the skill (`CalcOffence.lua:6183`).
fn per_second_costs(
    input: &CostInput,
    upfront_costs: &[(&'static str, bool, f64)],
    out: &mut CalcOutput,
) {
    let protects = input.db.flag(&["EnergyShieldProtectsMana"], input.cfg);
    let runs = input.speed > 0.0 || input.cooldown.is_some();
    let speed = use_speed(input, out, out.number("Repeats").unwrap_or(1.0));
    for &(name, has_cost, cost) in upfront_costs {
        let per_second_has = out
            .flag(&format!("{name}PerSecondHasCost"))
            .unwrap_or(false);
        let blocked = per_second_has && !protects;
        if !(has_cost && cost > 0.0 && !blocked && runs) {
            continue;
        }
        let used = if protects && name == "Mana" {
            "ES"
        } else {
            name
        };
        out.set_flag(&format!("{used}PerSecondHasCost"), true);
        let previous = out.number(&format!("{used}PerSecondCost")).unwrap_or(0.0);
        let total = previous + cost * speed;
        out.set(&format!("{used}PerSecondCost"), total);
        let kind = use_kind(input, out);
        if let Some(b) = out.breakdown() {
            calcs::offense::costs::per_second(b, (name, used), (speed, kind), total);
        }
    }
}

/// Publishes the upfront costs of the skill as stats, for example `ManaCost`. Upstream reads the
/// costs before the damage, so `StatThreshold` and `PerStat` tags see them
/// (`CalcOffence.lua:2249`).
pub(super) fn publish_costs(
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    gem_cost: Option<&BTreeMap<String, f64>>,
) {
    let mut scratch = CalcOutput::default();
    let input = CostInput {
        db,
        cfg,
        gem_cost,
        speed: 0.0,
        cooldown: None,
        totem: false,
        use_kind: "cast",
    };
    calculate(&input, &mut scratch);
    for stat in ["LifeCost", "ManaCost", "ESCost", "RageCost", "WardCost"] {
        db.state.set_stat(stat, scratch.number(stat).unwrap_or(0.0));
    }
}

/// Sets the cost outputs of the main skill.
pub(super) fn calculate(input: &CostInput, out: &mut CalcOutput) {
    // Skills without a base cost have no cost, so added costs (e.g. Archmage) don't apply. A base
    // cost of 0 is still a cost.
    let has_base_cost = input.gem_cost.is_some_and(|costs| !costs.is_empty());
    let upfront_costs = if input.db.flag(&["HasNoCost"], input.cfg) || !has_base_cost {
        Vec::new()
    } else {
        let conv = conversions(input);
        let costs = base_costs(input, &conv);
        emit_costs(input, &conv, &costs, out)
    };
    per_second_costs(input, &upfront_costs, out);
    let protects = input.db.flag(&["EnergyShieldProtectsMana"], input.cfg);
    let unreserved = out
        .number("ManaUnreserved")
        .or_else(|| out.number("Mana"))
        .unwrap_or(0.0);
    let shield = if protects {
        out.number("EnergyShield").unwrap_or(0.0)
    } else {
        0.0
    };
    out.set("ManaCostPayablePool", unreserved + shield);
    warnings::record_main_skill(out, shield);
}
