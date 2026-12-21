//! Leech, on-hit, and on-kill recovery of the main skill (`CalcOffence.lua`, "Calculate leech").

mod keys;

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::skill::MainSkill;
use super::timing;
use crate::calc::breakdown::calcs::offense::leech::{self as breakdown, LeechSteps};
use crate::calc::{
    modlib::{modifier, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::{DAMAGE_TYPES, is_elemental},
};
pub(super) use keys::HandTable;
use keys::{CRIT_AVG_KEYS, GLOBAL_TABLE, HIT_AVG_KEYS, RESOURCES, Resource};

const LIFE: usize = 0;
const ENERGY_SHIELD: usize = 1;
const MANA: usize = 2;

/// One weapon pass of the main skill.
pub(super) struct Hand<'a> {
    pub(super) skill: &'a MainSkill<'a>,
    pub(super) db: &'a dyn ModStore,
    pub(super) cfg: &'a EvalConfig,
    /// Hit stats of the pass before the hands combine. `None` uses the skill output.
    pub(super) hit: Option<&'a Poe1CalcOutput>,
    /// Table of the weapon of an attack, when hand tables are requested.
    pub(super) table: Option<HandTable>,
}

/// Per-hand leech, on-hit, and on-kill values of one resource.
#[derive(Clone, Copy, Default)]
struct ResourceLeech {
    leech: f64,
    instant: f64,
    instant_proportion: f64,
    duration: f64,
    instances: f64,
    instant_rate: f64,
    on_hit: f64,
    on_hit_rate: f64,
    on_kill: f64,
}

type HandLeech = [ResourceLeech; 3];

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
        self.flag(cfg, r.cannot_leech)
            || self
                .env
                .enemy_db
                .flag(&[r.cannot_leech_from_self], &EvalConfig::default())
            || self.flag(cfg, r.cannot_gain)
    }

    /// Percent of the damage of `kind` (`index` in `DAMAGE_TYPES`) that the resource leeches.
    fn percent(&self, cfg: &EvalConfig, r: &Resource, index: usize, kind: &str) -> f64 {
        if self.ground {
            return if r.name == "Life" {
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
        let mut names = [""; 8];
        let mut len = 0;
        names[len] = r.leech_mod;
        len += 1;
        if chaos_only {
            for mod_name in r.type_leech_mods {
                names[len] = mod_name;
                len += 1;
            }
            names[len] = r.elem_leech_mod;
            len += 1;
        } else {
            names[len] = r.type_leech_mods[index];
            len += 1;
            if is_elemental(kind) {
                names[len] = r.elem_leech_mod;
                len += 1;
            }
        }
        if r.name != "EnergyShield" {
            names[len] = "DamageLeech";
            len += 1;
        }
        let enemy = self
            .env
            .enemy_db
            .sum(ModType::Base, &[r.self_damage_leech], cfg);
        self.db.sum(ModType::Base, &names[..len], cfg) + enemy / 100.0
    }

    /// Leech of every resource for one hit pass, capped per instance.
    fn pass_totals(&self, crit: bool) -> [f64; 3] {
        let (hit, out) = (self.hit, self.out);
        let cfg = self.pass_cfg(crit);
        let avg_keys = if crit { &CRIT_AVG_KEYS } else { &HIT_AVG_KEYS };
        let mut totals = [0.0; 3];
        for (i, r) in RESOURCES.iter().enumerate() {
            if self.blocked(&cfg, r) {
                continue;
            }
            totals[i] = skill_data_num(self.db, &self.cfg, r.per_use_data).unwrap_or(0.0);
            for (kind_idx, kind) in DAMAGE_TYPES.iter().enumerate() {
                let percent = self.percent(&cfg, r, kind_idx, kind);
                if percent > 0.0 {
                    totals[i] += hit.stat(avg_keys[kind_idx]) * percent / 100.0;
                }
            }
        }
        let life_cap = if self.ghost_reaver {
            out.stat(RESOURCES[ENERGY_SHIELD].max_instance)
        } else {
            out.stat(RESOURCES[LIFE].max_instance)
        };
        totals[LIFE] = totals[LIFE].min(life_cap);
        totals[ENERGY_SHIELD] =
            totals[ENERGY_SHIELD].min(out.stat(RESOURCES[ENERGY_SHIELD].max_instance));
        totals[MANA] = totals[MANA].min(out.stat(RESOURCES[MANA].max_instance));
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
            .sum(ModType::Base, &[r.instant_mod], &self.cfg)
            .clamp(0.0, 100.0)
            / 100.0
    }
}

/// Splits the leech of `r` into instant and gradual recovery and stores the per-use values.
fn split_instant(
    leech: &Leech<'_>,
    r: &Resource,
    amount: &mut f64,
    slot: &mut ResourceLeech,
) -> f64 {
    let proportion = leech.instant_proportion(r);
    let mut instant = 0.0;
    if proportion > 0.0 {
        instant = *amount * proportion;
        *amount *= 1.0 - proportion;
    }
    slot.instant_proportion = proportion;
    slot.instant = instant;
    slot.leech = *amount;
    instant
}

/// Computes the on-hit and on-kill stats of each resource.
fn on_hit_and_kill(leech: &Leech<'_>, hit_rate: f64, stats: &mut HandLeech) {
    for (r, slot) in RESOURCES.iter().zip(stats.iter_mut()) {
        let cannot = leech.flag(&leech.cfg, r.cannot_gain)
            || (r.name == "Life" && leech.flag(&leech.cfg, "CannotRecoverLifeOutsideLeech"));
        let (on_hit, on_kill) = if cannot || leech.ground {
            (0.0, 0.0)
        } else {
            let own = leech.db.sum(ModType::Base, &[r.on_hit_mod], &leech.cfg);
            let enemy = leech
                .env
                .enemy_db
                .sum(ModType::Base, &[r.self_on_hit_mod], &leech.cfg);
            let kill = leech.db.sum(ModType::Base, &[r.on_kill_mod], &leech.cfg);
            (own + enemy, kill.floor())
        };
        slot.on_hit = on_hit;
        slot.on_hit_rate = on_hit * hit_rate;
        slot.on_kill = on_kill;
    }
}

/// Leech, on-hit, and on-kill stats of one hand. `out` is the output of the whole skill.
fn hand_stats(env: &Env<'_>, hand: &Hand<'_>, out: &Poe1CalcOutput) -> HandLeech {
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
    let mut stats = HandLeech::default();
    let mut instant = [0.0; 3];
    instant[LIFE] = split_instant(
        &leech,
        &RESOURCES[LIFE],
        &mut amounts[LIFE],
        &mut stats[LIFE],
    );
    if leech.ghost_reaver && ghost_life > 0.0 {
        amounts[ENERGY_SHIELD] += ghost_life;
        amounts[LIFE] = 0.0;
        instant[LIFE] = 0.0;
        stats[LIFE].leech = 0.0;
        stats[LIFE].instant = 0.0;
    }
    for i in [ENERGY_SHIELD, MANA] {
        instant[i] = split_instant(&leech, &RESOURCES[i], &mut amounts[i], &mut stats[i]);
    }
    for (i, r) in RESOURCES.iter().enumerate() {
        let pool = out.stat(r.name);
        let duration = if pool == 0.0 {
            0.0
        } else {
            amounts[i] / pool / env.constants.misc.leech_rate_base
        };
        stats[i].duration = duration;
        stats[i].instances = duration * hit_rate;
        stats[i].instant_rate = instant[i] * hit_rate;
    }
    on_hit_and_kill(&leech, hit_rate, &mut stats);
    stats
}

/// Writes `stats` into `out` under `table` (`GLOBAL_TABLE`, `MainHand`, or `OffHand`).
/// `include_per_use` controls whether `<Resource>Leech` is written (omitted on dual-wield
/// combined output, matching upstream `combineStat`).
fn emit_hand(stats: &HandLeech, table: usize, include_per_use: bool, out: &mut Poe1CalcOutput) {
    for (r, s) in RESOURCES.iter().zip(stats) {
        if include_per_use {
            out.set(r.leech[table], s.leech);
        }
        out.set(r.leech_duration[table], s.duration);
        out.set(r.leech_instances[table], s.instances);
        out.set(r.leech_instant[table], s.instant);
        out.set(r.leech_instant_rate[table], s.instant_rate);
        out.set(r.leech_instant_proportion[table], s.instant_proportion);
        out.set(r.on_hit[table], s.on_hit);
        out.set(r.on_hit_rate[table], s.on_hit_rate);
        out.set(r.on_kill[table], s.on_kill);
    }
}

/// Adds up the stats of both hands (`combineStat` mode `DPS`), halved unless the skill hits with
/// both weapons at once. The per-use leech amount is not combined upstream.
fn combine_hands(hands: &[HandLeech], double_hits: bool) -> HandLeech {
    let [main, off] = hands else {
        return hands.first().copied().unwrap_or_default();
    };
    let div = if double_hits { 1.0 } else { 2.0 };
    let mut combined = HandLeech::default();
    for i in 0..3 {
        let (a, b) = (main[i], off[i]);
        combined[i] = ResourceLeech {
            leech: 0.0,
            duration: (a.duration + b.duration) / div,
            instances: (a.instances + b.instances) / div,
            instant: (a.instant + b.instant) / div,
            instant_rate: (a.instant_rate + b.instant_rate) / div,
            instant_proportion: (a.instant_proportion + b.instant_proportion) / div,
            on_hit: (a.on_hit + b.on_hit) / div,
            on_hit_rate: (a.on_hit_rate + b.on_hit_rate) / div,
            on_kill: (a.on_kill + b.on_kill) / div,
        };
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
    let mut per_hand = [HandLeech::default(); 2];
    let count = hands.len().min(2);
    for (slot, hand) in per_hand.iter_mut().zip(hands.iter().take(count)) {
        *slot = hand_stats(env, hand, out);
    }
    for (hand, stats) in hands.iter().zip(&per_hand[..count]) {
        if let Some(table) = hand.table {
            emit_hand(stats, table as usize, true, out);
        }
    }
    let stats = combine_hands(&per_hand[..count], double_hits);
    let Some(main) = hands.first() else {
        return;
    };
    let mut rates = [Rates::default(); 3];
    for (i, r) in RESOURCES.iter().enumerate() {
        let pool = out.stat(r.name);
        rates[i] = Rates {
            instant: stats[i].instant,
            instant_rate: stats[i].instant_rate,
            duration: stats[i].duration,
            instances: stats[i].instances,
            instance_rate: pool
                * env.constants.misc.leech_rate_base
                * modifier(main.db, main.cfg, &[r.leech_rate_mod]),
        };
    }
    emit_hand(&stats, GLOBAL_TABLE, count <= 1, out);
    finish(main.db, &mut rates, &stats, out);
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
        .filter(|(r, _)| out.stat(r.leech_rate) > 0.0)
        .map(|(r, rates)| {
            let steps = LeechSteps {
                instant: rates.instant,
                instant_rate: rates.instant_rate,
                instances: rates.instances,
                pool: out.stat(r.name),
                base_rate: env.constants.misc.leech_rate_base,
                rate_mod: modifier(&env.db, &EvalConfig::default(), &[r.leech_rate_mod]),
                max: out.stat(r.max_rate),
                duration: rates.duration,
                instant_proportion: out.stat(r.leech_instant_proportion[GLOBAL_TABLE]),
                hit_rate,
            };
            (r.leech[GLOBAL_TABLE], steps)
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
        let gain = out.stat(r.leech_per_hit) + out.stat(r.on_hit[GLOBAL_TABLE]);
        out.set(r.leech_gain_per_hit, gain);
        out.stats.remove(r.leech_gain_rate);
    }
}

/// Applies Immortal Ambition and the instant-only life leech, then sets the final leech rates.
fn finish(db: &dyn ModStore, rates: &mut [Rates; 3], stats: &HandLeech, out: &mut Poe1CalcOutput) {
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
        let max_rate = out.stat(r.max_rate);
        let recovery = out.stat(r.recovery_rate_mod);
        let leech_rate = rates[i].instant_rate + rate[i].min(max_rate) * recovery;
        let gain = rates[i].instant + per_hit[i].min(max_rate) * rates[i].duration * recovery;
        out.set(r.leech_instances[GLOBAL_TABLE], rates[i].instances);
        out.set(r.leech_instance_rate, rates[i].instance_rate);
        out.set(r.leech_rate, leech_rate);
        out.set(r.leech_per_hit, gain);
        out.set(r.leech_gain_rate, leech_rate + stats[i].on_hit_rate);
    }
}
