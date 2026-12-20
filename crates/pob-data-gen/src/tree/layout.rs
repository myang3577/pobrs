//! Positions of passive tree nodes on their group orbits, as upstream `PassiveTree.lua`.

use std::f64::consts::TAU;

use pob_core::Game;

use super::{TreeGroup, TreeNode};

/// Orbit radii in tree units, by orbit number. Upstream `constants.orbitRadii`.
const POE1_ORBIT_RADII: [f64; 7] = [0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0];
/// Node slots per orbit. Upstream `constants.skillsPerOrbit`.
const POE1_SKILLS_PER_ORBIT: [u32; 7] = [1, 6, 16, 16, 40, 72, 72];
const POE2_ORBIT_RADII: [f64; 10] = [
    0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0, 251.0, 1080.0, 1322.0,
];
const POE2_SKILLS_PER_ORBIT: [u32; 10] = [1, 12, 24, 24, 72, 72, 72, 24, 72, 144];

/// Upstream `orbitAnglesByOrbit` for 16 slots, in degrees. Nodes bunch toward the cardinals.
const ANGLES_16: [f64; 16] = [
    0.0, 30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 150.0, 180.0, 210.0, 225.0, 240.0, 270.0, 300.0,
    315.0, 330.0,
];
/// Upstream `orbitAnglesByOrbit` for 40 slots, in degrees.
const ANGLES_40: [f64; 40] = [
    0.0, 10.0, 20.0, 30.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0,
    135.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0, 210.0, 220.0, 225.0, 230.0, 240.0,
    250.0, 260.0, 270.0, 280.0, 290.0, 300.0, 310.0, 315.0, 320.0, 330.0, 340.0, 350.0,
];

fn orbit_angle(slots: u32, index: u32) -> f64 {
    let degrees = match slots {
        16 => ANGLES_16.get(index as usize).copied(),
        40 => ANGLES_40.get(index as usize).copied(),
        _ => None,
    };
    degrees.map_or_else(
        || TAU * f64::from(index) / f64::from(slots.max(1)),
        f64::to_radians,
    )
}

pub(super) const fn orbit_tables(game: Game) -> (&'static [f64], &'static [u32]) {
    match game {
        Game::Poe1 => (&POE1_ORBIT_RADII, &POE1_SKILLS_PER_ORBIT),
        Game::Poe2 => (&POE2_ORBIT_RADII, &POE2_SKILLS_PER_ORBIT),
    }
}

/// The orbit radii in tree units, by orbit number.
#[must_use]
pub fn orbit_radii(game: Game) -> &'static [f64] {
    orbit_tables(game).0
}

/// The radius of an orbit in tree units.
#[must_use]
pub fn orbit_radius(game: Game, orbit: u32) -> f64 {
    orbit_tables(game)
        .0
        .get(orbit as usize)
        .copied()
        .unwrap_or(0.0)
}

/// The position of a passive node within its group.
#[must_use]
pub fn node_position(game: Game, group: &TreeGroup, node: &TreeNode) -> (f64, f64) {
    orbit_position(
        game,
        group,
        node.orbit.unwrap_or(0),
        node.orbit_index.unwrap_or(0),
    )
}

/// The position of slot `index` of `orbit` around the center of `group`.
#[must_use]
pub fn orbit_position(game: Game, group: &TreeGroup, orbit: u32, index: u32) -> (f64, f64) {
    let (radii, slots) = orbit_tables(game);
    let radius = radii.get(orbit as usize).copied().unwrap_or(0.0);
    let slot_count = slots.get(orbit as usize).copied().unwrap_or(1);
    let angle = orbit_angle(slot_count, index);
    (
        radius.mul_add(angle.sin(), group.x),
        radius.mul_add(-angle.cos(), group.y),
    )
}
