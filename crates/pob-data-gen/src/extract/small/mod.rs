//! Small game-file tables that replace one upstream `Data/*.lua` file each: skill costs,
//! essences, and `PoE` 2 Liquid Emotions. Upstream has no file for the `PoE` 2 tiered currency.

pub(super) mod costs;
pub(super) mod essence;
pub(super) mod liquid_emotions;
pub(super) mod tiered_currency;
