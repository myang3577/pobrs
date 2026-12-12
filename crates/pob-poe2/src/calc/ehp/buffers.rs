//! Allies, aegis, and guard skills that take damage from hits before the player
//! (`CalcDefence.lua:477-582`).

use super::{TYPE_COUNT, TYPE_NAMES, is_ele, number};
use crate::calc::output::CalcOutput;

/// A buffer that takes the share `rate` of each hit until it loses `left`.
#[derive(Debug, Clone, Copy, Default)]
struct Buffer {
    left: f64,
    rate: f64,
}

impl Buffer {
    /// A buffer whose rate in percent and size are in the outputs `rate` and `size`.
    fn new(out: &CalcOutput, rate: &str, size: &str) -> Self {
        Self {
            left: number(out, size),
            rate: number(out, rate) / 100.0,
        }
    }

    /// A buffer that takes all damage, whose size is in the output `size`.
    fn full(out: &CalcOutput, size: &str) -> Self {
        Self {
            left: number(out, size),
            rate: 1.0,
        }
    }

    /// Takes a part of `damage`. Returns the rest.
    fn absorb(&mut self, damage: f64) -> f64 {
        if self.left <= 0.0 {
            return damage;
        }
        let taken = (damage * self.rate).min(self.left);
        self.left -= taken;
        damage - taken
    }
}

/// Everything that takes damage from hits before the player.
#[derive(Debug, Clone, Copy)]
pub(super) struct Buffers {
    /// Spectres, totems, and companions.
    allies: [Buffer; 3],
    aegis: [Buffer; TYPE_COUNT],
    elemental_aegis: Buffer,
    shared_aegis: Buffer,
    guard: [Buffer; TYPE_COUNT],
    shared_guard: Buffer,
}

impl Buffers {
    pub(super) fn new(out: &CalcOutput) -> Self {
        let ally = |name: &str| {
            Buffer::new(
                out,
                &format!("{name}AllyDamageMitigation"),
                &format!("Total{name}Life"),
            )
        };
        Self {
            allies: ["Spectre", "Totem", "Companion"].map(ally),
            aegis: TYPE_NAMES.map(|name| Buffer::full(out, &format!("{name}Aegis"))),
            elemental_aegis: Buffer::full(out, "sharedElementalAegis"),
            shared_aegis: Buffer::full(out, "sharedAegis"),
            guard: TYPE_NAMES.map(|name| {
                Buffer::new(
                    out,
                    &format!("{name}GuardAbsorbRate"),
                    &format!("{name}GuardAbsorb"),
                )
            }),
            shared_guard: Buffer::new(out, "sharedGuardAbsorbRate", "sharedGuardAbsorb"),
        }
    }

    /// What each buffer can still take: the allies, the aegis of each type, the elemental and the
    /// shared aegis, the guard of each type, and the shared guard.
    pub(super) fn levels(&self) -> [f64; 16] {
        let mut levels = [0.0; 16];
        let parts = self
            .allies
            .iter()
            .chain(&self.aegis)
            .chain([&self.elemental_aegis, &self.shared_aegis])
            .chain(&self.guard)
            .chain([&self.shared_guard]);
        for (level, buffer) in levels.iter_mut().zip(parts) {
            *level = buffer.left;
        }
        levels
    }

    /// Allies take their share of the damage of a type.
    pub(super) fn take_by_allies(&mut self, damage: f64) -> f64 {
        self.allies
            .iter_mut()
            .fold(damage, |damage, ally| ally.absorb(damage))
    }

    /// Aegis and guard skills take their share of the damage of the type `idx`.
    pub(super) fn take_by_skills(&mut self, idx: usize, damage: f64) -> f64 {
        let mut damage = self.aegis[idx].absorb(damage);
        if is_ele(idx) {
            damage = self.elemental_aegis.absorb(damage);
        }
        damage = self.shared_aegis.absorb(damage);
        damage = self.guard[idx].absorb(damage);
        self.shared_guard.absorb(damage)
    }
}

#[cfg(test)]
mod tests {
    use super::{Buffers, CalcOutput};

    fn buffers(outputs: &[(&str, f64)]) -> Buffers {
        let mut out = CalcOutput::default();
        for (name, value) in outputs {
            out.set(name, *value);
        }
        Buffers::new(&out)
    }

    #[test]
    fn allies_take_their_share_until_their_life_is_gone() {
        let mut buffers = buffers(&[
            ("SpectreAllyDamageMitigation", 10.0),
            ("TotalSpectreLife", 150.0),
        ]);
        assert_eq!(buffers.take_by_allies(1000.0), 900.0);
        assert_eq!(buffers.take_by_allies(1000.0), 950.0);
        assert_eq!(buffers.take_by_allies(1000.0), 1000.0);
    }

    #[test]
    fn an_aegis_takes_all_damage_of_its_type_before_the_guard() {
        let mut buffers = buffers(&[
            ("FireAegis", 100.0),
            ("sharedGuardAbsorbRate", 50.0),
            ("sharedGuardAbsorb", 1000.0),
        ]);
        let (physical, fire) = (0, 3);
        assert_eq!(buffers.take_by_skills(physical, 200.0), 100.0);
        assert_eq!(buffers.take_by_skills(fire, 200.0), 50.0);
        assert_eq!(buffers.take_by_skills(fire, 200.0), 100.0);
    }
}
