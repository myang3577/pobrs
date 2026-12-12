//! Breakdowns of the defences (`CalcDefence.lua`, `CalcPerform.lua`).

pub(in crate::calc) mod avoidance;
pub(in crate::calc) mod ehp;
pub(in crate::calc) mod hit_pool;
pub(in crate::calc) mod mitigation;
pub(in crate::calc) mod pools;
pub(in crate::calc) mod recoup;
pub(in crate::calc) mod recovery;
pub(in crate::calc) mod stun;
pub(in crate::calc) mod taken;

/// Colors of upstream's texts (`colorCodes` of `Data/Global.lua`).
mod colors {
    /// `colorCodes.CUSTOM`.
    pub(super) const CUSTOM: &str = "^x5CF0BB";
}
