//! Breakdowns of the defences (`CalcDefence.lua`, `CalcPerform.lua`).

pub(in crate::calc) mod attributes;
pub(in crate::calc) mod avoidance;
pub(in crate::calc) mod drain;
pub(in crate::calc) mod ehp;
pub(in crate::calc) mod gem;
pub(in crate::calc) mod hit_pool;
pub(in crate::calc) mod mitigation;
pub(in crate::calc) mod pools;
pub(in crate::calc) mod recoup;
pub(in crate::calc) mod recovery;
pub(in crate::calc) mod reservations;
pub(in crate::calc) mod slots;
pub(in crate::calc) mod stun;
pub(in crate::calc) mod taken;

/// Colors of upstream's texts (`colorCodes` of `Data/Global.lua`).
mod colors {
    /// `colorCodes.LIFE`.
    pub(super) const LIFE: &str = "^xE05030";
    /// `colorCodes.MANA`.
    pub(super) const MANA: &str = "^x7070FF";
    /// `colorCodes.ES`.
    pub(super) const ES: &str = "^x88FFFF";
    /// `colorCodes.WARD`.
    pub(super) const WARD: &str = "^xFFFF77";
    /// `colorCodes.GEM`.
    pub(super) const GEM: &str = "^x74CABF";
    /// `colorCodes.SCOURGE`.
    pub(super) const SCOURGE: &str = "^xFF6E25";
    /// `colorCodes.NEGATIVE`.
    pub(super) const NEGATIVE: &str = "^xDD0022";
    /// `colorCodes.POSITIVE`.
    pub(super) const POSITIVE: &str = "^x33FF77";
}
