//! Leech, on-hit, and on-kill recovery of the main skill (`CalcOffence.lua`, "Calculate leech").

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::skill::MainSkill;
use super::timing;
use crate::calc::breakdown::calcs::offence::leech::{self as breakdown, LeechSteps};
use crate::calc::{
    modlib::{modifier, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::{DAMAGE_TYPES, is_elemental},
};

/// `data.misc.LeechRateBase`.
const LEECH_RATE_BASE: f64 = 0.02;

/// A leeched resource: output prefix and the mod name of the leech.
struct Resource {
    name: &'static str,
    leech_mod: &'static str,
}

const RESOURCES: [Resource; 3] = [
    Resource {
        name: "Life",
        leech_mod: "DamageLifeLeech",
    },
    Resource {
        name: "EnergyShield",
        leech_mod: "DamageEnergyShieldLeech",
    },
    Resource {
        name: "Mana",
        leech_mod: "DamageManaLeech",
    },
];
const LIFE: usize = 0;
const ENERGY_SHIELD: usize = 1;

/// One weapon pass of the main skill.
pub(super) struct Hand<'a> {
    pub(super) skill: &'a MainSkill<'a>,
    pub(super) db: &'a dyn ModStore,
    pub(super) cfg: &'a EvalConfig,
    /// Hit stats of the pass before the hands combine. `None` uses the skill output.
    pub(super) hit: Option<&'a Poe1CalcOutput>,
    /// Name of the table of the weapon of an attack, which keeps the stats of the pass.
    pub(super) table: Option<&'static str>,
}

/// Per-hand stats that upstream `combineStat` adds up for a skill that hits with both weapons.
const COMBINED_NAMES: [&str; 8] = [
    "LeechDuration",
    "LeechInstances",
    "LeechInstant",
    "LeechInstantRate",
    "LeechInstantProportion",
    "OnHit",
    "OnHitRate",
    "OnKill",
];

/// Inputs of the leech calculation of one hand.
struct Leech<'a> {
    env: &'a Env<'a>,
    db: &'a dyn ModStore,
    /// Hit stats of this hand.
    hit: &'a Poe1CalcOutput,
    /// Output of the whole skill: pools, leech caps, and the combined hit rate.
    out: &'a Poe1CalcOutput,
    /// Skill query context of a non-critical hit (`cfg.skillCond.CriticalStrike` is `false`
    /// after the last pass upstream).
    cfg: EvalConfig,
    /// Ghost Reaver leeches energy shield instead of life.
    ghost_reaver: bool,
    /// Traps, mines, and totems only leech life to the player through
    /// `DamageLifeLeechToPlayer`.
    ground: bool,
}

/// Leech per use and the per-second numbers of one resource.
#[derive(Clone, Copy, Default)]
struct Rates {
    instant: f64,
    instant_rate: f64,
    duration: f64,
    instances: f64,
    instance_rate: f64,
}

impl Leech<'_> {
    fn flag(&self, cfg: &EvalConfig, name: &str) -> bool {
        self.db.flag(&[name], cfg)
    }

    /// Query context of the hit pass with or without a critical strike.
    fn pass_cfg(&self, crit: bool) -> EvalConfig {
        let mut cfg = self.cfg.clone();
        cfg.conditions.insert("CriticalStrike".to_owned(), crit);
        cfg
    }

    /// Flag that does not depend on the skill (`skillModList:Flag(nil, name)`).
    fn global_flag(&self, name: &str) -> bool {
        self.db.flag(&[name], &EvalConfig::default())
    }

    fn blocked(&self, cfg: &EvalConfig, r: &Resource) -> bool {
        let enemy = format!("CannotLeech{}FromSelf", r.name);
        self.flag(cfg, &format!("CannotLeech{}", r.name))
            || self.env.enemy_db.flag(&[&enemy], &EvalConfig::default())
            || self.flag(cfg, &format!("CannotGain{}", r.name))
    }

    /// Percent of the damage of `kind` that the resource leeches.
    fn percent(&self, cfg: &EvalConfig, r: &Resource, kind: &str) -> f64 {
        if self.ground {
            let to_player = r.name == "Life";
            return if to_player {
                self.db
                    .sum(ModType::Base, &["DamageLifeLeechToPlayer"], cfg)
            } else {
                0.0
            };
        }
        let chaos_only = r.name == "Life" && self.global_flag("LifeLeechBasedOnChaosDamage");
        if chaos_only && kind != "Chaos" {
            return 0.0;
        }
        let kinds = if chaos_only {
            DAMAGE_TYPES.to_vec()
        } else {
            vec![kind]
        };
        let mut names = vec![r.leech_mod.to_owned()];
        names.extend(kinds.iter().map(|k| format!("{k}{}", r.leech_mod)));
        if chaos_only || is_elemental(kind) {
            names.push(format!("Elemental{}", r.leech_mod));
        }
        if r.name != "EnergyShield" {
            names.push("DamageLeech".to_owned());
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let enemy =
            self.env
                .enemy_db
                .sum(ModType::Base, &[&format!("SelfDamage{}Leech", r.name)], cfg);
        self.db.sum(ModType::Base, &names, cfg) + enemy / 100.0
    }

    /// Leech of every resource for one hit pass, capped per instance.
    fn pass_totals(&self, crit: bool) -> [f64; 3] {
        let (hit, out) = (self.hit, self.out);
        let cfg = self.pass_cfg(crit);
        let key = if crit { "CritAverage" } else { "HitAverage" };
        let mut totals = [0.0; 3];
        for (i, r) in RESOURCES.iter().enumerate() {
            if self.blocked(&cfg, r) {
                continue;
            }
            let per_use = format!("{}LeechPerUse", r.name.to_lowercase());
            totals[i] = skill_data_num(self.db, &self.cfg, &per_use).unwrap_or(0.0);
            for kind in DAMAGE_TYPES {
                let percent = self.percent(&cfg, r, kind);
                if percent > 0.0 {
                    totals[i] += hit.stat(&format!("{kind}{key}")) * percent / 100.0;
                }
            }
        }
        let cap = |name: &str| out.stat(&format!("Max{name}LeechInstance"));
        let life_cap = if self.ghost_reaver {
            cap("EnergyShield")
        } else {
            cap("Life")
        };
        totals[LIFE] = totals[LIFE].min(life_cap);
        totals[ENERGY_SHIELD] = totals[ENERGY_SHIELD].min(cap("EnergyShield"));
        totals[2] = totals[2].min(cap("Mana"));
        if self.ghost_reaver && self.blocked(&cfg, &RESOURCES[ENERGY_SHIELD]) {
            totals[LIFE] = 0.0;
        }
        totals
    }

    /// Leech per use, weighted by the critical strike chance. Ghost Reaver life leech is
    /// returned separately so that it can become energy shield leech.
    fn leech_per_use(&self) -> ([f64; 3], f64) {
        let crit = self.hit.stat("CritChance") / 100.0;
        let mut leech = [0.0; 3];
        let mut ghost_life = 0.0;
        for (is_crit, portion) in [(true, crit), (false, 1.0 - crit)] {
            let totals = self.pass_totals(is_crit);
            for (sum, total) in leech.iter_mut().zip(totals) {
                *sum += total * portion;
            }
            if self.ghost_reaver {
                ghost_life += leech[LIFE];
                leech[LIFE] = 0.0;
            }
        }
        (leech, ghost_life)
    }

    fn instant_proportion(&self, r: &Resource) -> f64 {
        self.db
            .sum(
                ModType::Base,
                &[&format!("Instant{}Leech", r.name)],
                &self.cfg,
            )
            .clamp(0.0, 100.0)
            / 100.0
    }
}

/// Splits the leech of `r` into instant and gradual recovery and sets the per-use stats.
fn split_instant(
    leech: &Leech<'_>,
    r: &Resource,
    amount: &mut f64,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let proportion = leech.instant_proportion(r);
    let mut instant = 0.0;
    if proportion > 0.0 {
        instant = *amount * proportion;
        *amount *= 1.0 - proportion;
    }
    out.set(&format!("{}LeechInstantProportion", r.name), proportion);
    out.set(&format!("{}LeechInstant", r.name), instant);
    out.set(&format!("{}Leech", r.name), *amount);
    instant
}

/// Sets the on-hit and on-kill stats of each resource.
fn on_hit_and_kill(leech: &Leech<'_>, hit_rate: f64, out: &mut Poe1CalcOutput) {
    for r in &RESOURCES {
        let n = r.name;
        let cannot = leech.flag(&leech.cfg, &format!("CannotGain{n}"))
            || (n == "Life" && leech.flag(&leech.cfg, "CannotRecoverLifeOutsideLeech"));
        let (on_hit, on_kill) = if cannot || leech.ground {
            (0.0, 0.0)
        } else {
            let own = leech
                .db
                .sum(ModType::Base, &[&format!("{n}OnHit")], &leech.cfg);
            let enemy =
                leech
                    .env
                    .enemy_db
                    .sum(ModType::Base, &[&format!("Self{n}OnHit")], &leech.cfg);
            let kill = leech
                .db
                .sum(ModType::Base, &[&format!("{n}OnKill")], &leech.cfg);
            (own + enemy, kill.floor())
        };
        out.set(&format!("{n}OnHit"), on_hit);
        out.set(&format!("{n}OnHitRate"), on_hit * hit_rate);
        out.set(&format!("{n}OnKill"), on_kill);
    }
}

/// Leech, on-hit, and on-kill stats of one hand. `out` is the output of the whole skill.
fn hand_stats(env: &Env<'_>, hand: &Hand<'_>, out: &Poe1CalcOutput) -> Poe1CalcOutput {
    let hit = hand.hit.unwrap_or(out);
    let leech = Leech {
        env,
        db: hand.db,
        hit,
        out,
        cfg: {
            let mut cfg = hand.cfg.clone();
            cfg.conditions.insert("CriticalStrike".to_owned(), false);
            cfg
        },
        ghost_reaver: hand.db.flag(&["GhostReaver"], &EvalConfig::default()),
        ground: hand.skill.is_ground_skill(),
    };
    let hit_rate = hit.stat("HitChance") / 100.0
        * timing::hit_rate(out)
        * timing::dps_multiplier(hand.db, hand.cfg);
    let (mut amounts, ghost_life) = leech.leech_per_use();
    let mut stats = Poe1CalcOutput::default();
    let mut instant = [0.0; 3];
    instant[LIFE] = split_instant(&leech, &RESOURCES[LIFE], &mut amounts[LIFE], &mut stats);
    if leech.ghost_reaver && ghost_life > 0.0 {
        amounts[ENERGY_SHIELD] += ghost_life;
        amounts[LIFE] = 0.0;
        instant[LIFE] = 0.0;
        stats.set("LifeLeech", 0.0);
        stats.set("LifeLeechInstant", 0.0);
    }
    for i in [ENERGY_SHIELD, 2] {
        instant[i] = split_instant(&leech, &RESOURCES[i], &mut amounts[i], &mut stats);
    }
    for (i, r) in RESOURCES.iter().enumerate() {
        let pool = out.stat(r.name);
        let duration = if pool == 0.0 {
            0.0
        } else {
            amounts[i] / pool / LEECH_RATE_BASE
        };
        stats.set(&format!("{}LeechDuration", r.name), duration);
        stats.set(&format!("{}LeechInstances", r.name), duration * hit_rate);
        stats.set(
            &format!("{}LeechInstantRate", r.name),
            instant[i] * hit_rate,
        );
    }
    on_hit_and_kill(&leech, hit_rate, &mut stats);
    stats
}

/// Adds up the stats of both hands (`combineStat` mode `DPS`), halved unless the skill hits with
/// both weapons at once. The per-use leech amount is not combined upstream.
fn combine_hands(hands: Vec<Poe1CalcOutput>, double_hits: bool) -> Poe1CalcOutput {
    let [main, off] = hands.as_slice() else {
        return hands.into_iter().next().unwrap_or_default();
    };
    let mut combined = Poe1CalcOutput::default();
    for r in &RESOURCES {
        for name in COMBINED_NAMES {
            let key = format!("{}{name}", r.name);
            let total = main.stat(&key) + off.stat(&key);
            combined.set(&key, if double_hits { total } else { total / 2.0 });
        }
    }
    combined
}

/// Gradual leech rate and leech recovered per hit before the leech caps.
fn gradual(rates: &[Rates; 3]) -> ([f64; 3], [f64; 3]) {
    let mut rate = [0.0; 3];
    let mut per_hit = [0.0; 3];
    for (i, r) in rates.iter().enumerate() {
        rate[i] = r.instances * r.instance_rate;
        per_hit[i] = r.instance_rate;
    }
    (rate, per_hit)
}

/// Sets the leech, on-hit, and on-kill stats. Needs the hit stats of the skill in `out`. `hands`
/// holds the main hand first and the off hand second when the skill hits with both weapons.
pub(super) fn calculate(
    env: &Env<'_>,
    hands: &[Hand<'_>],
    double_hits: bool,
    out: &mut Poe1CalcOutput,
) {
    let per_hand: Vec<_> = hands.iter().map(|h| hand_stats(env, h, out)).collect();
    for (hand, stats) in hands.iter().zip(&per_hand) {
        if let Some(table) = hand.table {
            let recorded = stats.stats.iter();
            out.stats
                .extend(recorded.map(|(stat, value)| (format!("{table}.{stat}"), *value)));
        }
    }
    let stats = combine_hands(per_hand, double_hits);
    let Some(main) = hands.first() else {
        return;
    };
    let mut rates = [Rates::default(); 3];
    for (i, r) in RESOURCES.iter().enumerate() {
        let pool = out.stat(r.name);
        rates[i] = Rates {
            instant: stats.stat(&format!("{}LeechInstant", r.name)),
            instant_rate: stats.stat(&format!("{}LeechInstantRate", r.name)),
            duration: stats.stat(&format!("{}LeechDuration", r.name)),
            instances: stats.stat(&format!("{}LeechInstances", r.name)),
            instance_rate: pool
                * LEECH_RATE_BASE
                * modifier(main.db, main.cfg, &[&format!("{}LeechRate", r.name)]),
        };
    }
    out.stats.extend(stats.stats);
    finish(main.db, &mut rates, out);
    if out.breakdowns.is_some() {
        leech_breakdowns(env, main, &rates, out);
    }
}

/// `breakdown.LifeLeech`, `breakdown.EnergyShieldLeech`, and `breakdown.ManaLeech`
/// (`CalcOffence.lua:4192-4204`).
fn leech_breakdowns(env: &Env<'_>, main: &Hand<'_>, rates: &[Rates; 3], out: &mut Poe1CalcOutput) {
    let hit_rate = out.stat("HitChance") / 100.0
        * timing::hit_rate(out)
        * timing::dps_multiplier(main.db, main.cfg);
    let average = super::dot::show_average(main.skill, main.db, main.cfg, out);
    let steps: Vec<_> = RESOURCES
        .iter()
        .zip(rates)
        .filter(|(r, _)| out.stat(&format!("{}LeechRate", r.name)) > 0.0)
        .map(|(r, rates)| {
            let n = r.name;
            let rate = format!("{n}LeechRate");
            let steps = LeechSteps {
                instant: rates.instant,
                instant_rate: rates.instant_rate,
                instances: rates.instances,
                pool: out.stat(n),
                rate_mod: modifier(&env.db, &EvalConfig::default(), &[&rate]),
                max: out.stat(&format!("Max{n}LeechRate")),
                duration: rates.duration,
                instant_proportion: out.stat(&format!("{n}LeechInstantProportion")),
                hit_rate,
            };
            (format!("{n}Leech"), steps)
        })
        .collect();
    if let Some(b) = out.breakdown() {
        for (name, steps) in &steps {
            breakdown::leech(b, name, steps, average);
        }
    }
}

/// Sets the recovery from leech and on hit for each hit of a skill that shows its average damage.
/// Such a skill has no recovery per second.
pub(super) fn set_gain_per_hit(out: &mut Poe1CalcOutput) {
    for r in &RESOURCES {
        let n = r.name;
        let gain = out.stat(&format!("{n}LeechPerHit")) + out.stat(&format!("{n}OnHit"));
        out.set(&format!("{n}LeechGainPerHit"), gain);
        out.stats.remove(&format!("{n}LeechGainRate"));
    }
}

/// Applies Immortal Ambition and the instant-only life leech, then sets the final leech rates.
fn finish(db: &dyn ModStore, rates: &mut [Rates; 3], out: &mut Poe1CalcOutput) {
    let global_flag = |name: &str| db.flag(&[name], &EvalConfig::default());
    let (mut rate, mut per_hit) = gradual(rates);
    if global_flag("ImmortalAmbition") {
        rate[ENERGY_SHIELD] += rate[LIFE];
        per_hit[ENERGY_SHIELD] += per_hit[LIFE];
        rate[LIFE] = 0.0;
        per_hit[LIFE] = 0.0;
    }
    if global_flag("UnaffectedByNonInstantLifeLeech") {
        rate[LIFE] = 0.0;
        per_hit[LIFE] = 0.0;
        rates[LIFE].instances = 0.0;
    }
    for (i, r) in RESOURCES.iter().enumerate() {
        let n = r.name;
        let max_rate = out.stat(&format!("Max{n}LeechRate"));
        let recovery = out.stat(&format!("{n}RecoveryRateMod"));
        let leech_rate = rates[i].instant_rate + rate[i].min(max_rate) * recovery;
        let gain = rates[i].instant + per_hit[i].min(max_rate) * rates[i].duration * recovery;
        out.set(&format!("{n}LeechInstances"), rates[i].instances);
        out.set(&format!("{n}LeechInstanceRate"), rates[i].instance_rate);
        out.set(&format!("{n}LeechRate"), leech_rate);
        out.set(&format!("{n}LeechPerHit"), gain);
        out.set(
            &format!("{n}LeechGainRate"),
            leech_rate + out.stat(&format!("{n}OnHitRate")),
        );
    }
}
