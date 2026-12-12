//! Charges, Fortification, and Rage: the stacks that `CalcPerform.lua` counts before the defences.

mod charges;
mod fortify_rage;

pub(super) use charges::calculate as charges;
pub(super) use fortify_rage::fortify_and_rage;
