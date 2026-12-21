//! Trigger rates of the skills that share a trigger.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::super::skill::MainSkill;
use super::{added_cast_time, cooldown_override, own_cooldown};
use crate::calc::breakdown::calcs::triggers::skill_rate::Simulation;
use crate::calc::modlib::modifier;

/// Number of trigger attempts that the simulation makes.
const ATTEMPTS: f64 = 1000.0;

/// Cooldown values of a skill that shares a trigger (`packageSkillDataForSimulation`).
pub(in super::super::super) struct Package {
    /// Whether it is the skill that the calculation is about.
    pub(super) is_main: bool,
    cooldown: f64,
    cooldown_override: Option<f64>,
    added_cast_time: f64,
    recovery: f64,
    added_cooldown: f64,
}

impl Package {
    pub(super) fn new(
        is_main: bool,
        skill: &MainSkill<'_>,
        db: &dyn ModStore,
        cfg: &EvalConfig,
    ) -> Self {
        Self {
            is_main,
            cooldown: own_cooldown(skill, db, cfg).unwrap_or(0.0),
            cooldown_override: cooldown_override(db, cfg),
            added_cast_time: added_cast_time(skill, db, cfg).unwrap_or(0.0),
            recovery: modifier(db, cfg, &["CooldownRecovery"]),
            added_cooldown: db.sum(ModType::Base, &["CooldownRecovery"], cfg),
        }
    }

    /// A skill that only has a cooldown recovery factor.
    pub(super) const fn with_recovery(recovery: f64) -> Self {
        Self::with_cooldown(0.0, recovery)
    }

    /// A skill that only has a cooldown and a cooldown recovery factor.
    pub(in super::super::super) const fn with_cooldown(cooldown: f64, recovery: f64) -> Self {
        Self {
            is_main: true,
            cooldown,
            cooldown_override: None,
            added_cast_time: 0.0,
            recovery,
            added_cooldown: 0.0,
        }
    }

    /// Time between two triggers of the skill.
    fn interval(&self, trigger_cooldown: f64) -> f64 {
        let own = self
            .cooldown_override
            .unwrap_or((self.cooldown + self.added_cooldown) / self.recovery);
        own.max((trigger_cooldown + self.added_cast_time) / self.recovery)
    }
}

fn ceil_to_tick(time: f64, tick_time: f64) -> f64 {
    tick_time * (time / tick_time).ceil()
}

fn floor_to_tick(time: f64, tick_time: f64) -> f64 {
    tick_time * (time / tick_time).floor()
}

struct Slot {
    interval: f64,
    ready_at: f64,
    count: u32,
}

/// The result of a simulation of the skills that share a trigger.
pub(super) struct Rotation {
    /// Trigger rate of each skill.
    rates: Vec<f64>,
    /// Position of the main skill.
    main: Option<usize>,
    /// Seconds that the simulation covers.
    time: f64,
}

impl Rotation {
    /// Trigger rate of the main skill.
    pub(super) fn main_rate(&self) -> f64 {
        self.main.map_or(0.0, |main| self.rates[main])
    }

    /// The rates with the cache names of the skills, in the order of the packages.
    pub(super) fn named(&self, names: Vec<String>) -> Simulation {
        Simulation {
            rates: names.into_iter().zip(self.rates.iter().copied()).collect(),
            time: self.time,
        }
    }
}

/// Trigger rate of the main skill when `packages` take turns at `source_rate` attempts per second
/// (`calcMultiSpellRotationImpact`). `chance` is the trigger chance in percent.
pub(in super::super::super) fn trigger_rate(
    packages: &[Package],
    source_rate: f64,
    trigger_cooldown: f64,
    chance: f64,
    tick_time: f64,
) -> f64 {
    simulate(packages, source_rate, trigger_cooldown, chance, tick_time).main_rate()
}

/// Simulates the triggers of `packages`, which take turns at `source_rate` attempts per second.
pub(super) fn simulate(
    packages: &[Package],
    source_rate: f64,
    trigger_cooldown: f64,
    chance: f64,
    tick_time: f64,
) -> Rotation {
    let main = packages.iter().position(|package| package.is_main);
    if main.is_none() || !(source_rate > 0.0 && source_rate.is_finite()) {
        return Rotation {
            rates: vec![0.0; packages.len()],
            main,
            time: 0.0,
        };
    }
    let mut slots: Vec<Slot> = packages
        .iter()
        .map(|package| Slot {
            interval: package.interval(trigger_cooldown),
            ready_at: 0.0,
            count: 0,
        })
        .collect();
    let increment = 1.0 / source_rate;
    let end = increment * ATTEMPTS;
    let (mut turn, mut time) = (0, 0.0);
    while time < end {
        let next = (0..slots.len())
            .map(|offset| (turn + offset) % slots.len())
            .find(|&index| slots[index].ready_at <= time);
        if let Some(index) = next {
            let slot = &mut slots[index];
            slot.count += 1;
            slot.ready_at = ceil_to_tick(floor_to_tick(time, tick_time) + slot.interval, tick_time);
        }
        turn = (turn + 1) % slots.len();
        time += increment;
    }
    // The expected number of extra attempts that fail, for each trigger.
    let rate = |count: u32| 1.0 / (end / f64::from(count) + increment / chance * 100.0 - increment);
    Rotation {
        rates: slots.iter().map(|slot| rate(slot.count)).collect(),
        main,
        time: end,
    }
}

#[cfg(test)]
mod tests {
    use super::{Package, trigger_rate};

    fn assert_close(value: f64, expected: f64) {
        assert!((value - expected).abs() < 1e-4, "{value}, not {expected}");
    }

    /// Cyclone, Cast On Critical Strike, and Fireball with a 28% crit chance.
    #[test]
    fn a_trigger_waits_for_its_chance() {
        let packages = [Package::with_cooldown(0.0, 1.0)];
        assert_close(trigger_rate(&packages, 4.8, 0.15, 28.0, 0.033), 1.344);
    }

    #[test]
    fn a_slow_source_gives_its_own_rate() {
        let packages = [Package::with_cooldown(0.0, 1.0)];
        assert_close(trigger_rate(&packages, 0.5, 0.15, 100.0, 0.033), 0.5);
    }

    #[test]
    fn no_chance_gives_no_triggers() {
        let packages = [Package::with_cooldown(0.0, 1.0)];
        assert_close(trigger_rate(&packages, 5.0, 0.15, 0.0, 0.033), 0.0);
        assert_close(trigger_rate(&packages, 0.0, 0.15, 100.0, 0.033), 0.0);
    }

    #[test]
    fn two_skills_share_the_attempts() {
        let packages = [
            Package::with_cooldown(0.0, 1.0),
            Package {
                is_main: false,
                ..Package::with_cooldown(0.0, 1.0)
            },
        ];
        assert_close(trigger_rate(&packages, 2.0, 0.15, 100.0, 0.033), 1.0);
    }
}
