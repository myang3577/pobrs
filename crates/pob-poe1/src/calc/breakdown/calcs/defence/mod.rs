//! Breakdowns of attributes, pools, and defences (`CalcPerform.lua`, `CalcDefence.lua`).

pub(in crate::calc) mod avoidance;
pub(in crate::calc) mod degen;
pub(in crate::calc) mod drains;
pub(in crate::calc) mod ehp;
pub(in crate::calc) mod gem;
pub(in crate::calc) mod pools;
pub(in crate::calc) mod recovery;
pub(in crate::calc) mod reservation;
pub(in crate::calc) mod slots;
pub(in crate::calc) mod stun;
pub(in crate::calc) mod taken;

/// Colors of `colorCodes` (`Data/Global.lua`) that the defence breakdowns use.
pub(in crate::calc) mod color {
    use pob_data_gen::game_data::GemColor;

    /// `colorCodes.GEM`.
    pub(in crate::calc) const GEM: &str = "^x1AA29B";
    /// `colorCodes.SCOURGE`.
    pub(in crate::calc) const SCOURGE: &str = "^xFF6E25";
    /// `colorCodes.WARD`.
    pub(in crate::calc) const WARD: &str = "^xFFFF77";
    /// `colorCodes.ES`.
    pub(in crate::calc) const ES: &str = "^x88FFFF";
    /// `colorCodes.MANA`.
    pub(in crate::calc) const MANA: &str = "^x7070FF";
    /// `colorCodes.LIFE`.
    pub(in crate::calc) const LIFE: &str = "^xE05030";
    /// `colorCodes.CUSTOM`.
    pub(in crate::calc) const CUSTOM: &str = "^x5CF0BB";
    /// `colorCodes.NEGATIVE`.
    pub(in crate::calc) const NEGATIVE: &str = "^xDD0022";

    /// `gem.color`: the color of the attribute of a gem (`SkillsTab.lua`).
    pub(in crate::calc) fn gem(color: Option<GemColor>) -> &'static str {
        match color {
            Some(GemColor::Red) => "^xE05030",
            Some(GemColor::Green) => "^x70FF70",
            Some(GemColor::Blue) => "^x7070FF",
            _ => "^xC8C8C8",
        }
    }

    /// `colorCodes[rarity]` of an item rarity such as `RARE`.
    pub(in crate::calc) fn rarity(rarity: &str) -> &'static str {
        match rarity {
            "MAGIC" => "^x8888FF",
            "RARE" => "^xFFFF77",
            "UNIQUE" => "^xAF6025",
            "RELIC" => "^x60C060",
            _ => "^xC8C8C8",
        }
    }
}
