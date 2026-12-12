//! Level and quality of the gem of the main skill (`CalcPerform.lua:3719-3766`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::d;

/// The parts of the level of a gem.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct GemLevelParts {
    /// Level of the gem itself.
    pub gem: f64,
    /// Levels from supports, from items, and from corruption.
    pub support: f64,
    pub items: f64,
    pub corruption: f64,
    /// Whether the skill has the level of the skill that its support supports
    /// (`inheritsGemLevel`).
    pub inherits: bool,
}

/// `breakdown.GemLevel`.
pub(in crate::calc) fn level(b: &mut Breakdowns, parts: &GemLevelParts, total: f64) {
    let mut lines = vec![format!("{} ^8(level from gem)", d(parts.gem))];
    if !parts.inherits {
        if parts.support > 0.0 {
            lines.push(format!("+ {} ^8(level from support)", d(parts.support)));
        }
        if parts.items > 0.0 {
            lines.push(format!("+ {} ^8(level from items)", d(parts.items)));
        }
        if parts.corruption > 0.0 {
            lines.push(format!(
                "+ {} ^8(level from corruption)",
                d(parts.corruption)
            ));
        } else if parts.corruption < 0.0 {
            lines.push(format!("{} ^8(level from corruption)", d(parts.corruption)));
        }
    }
    lines.push(format!("= {}", d(total)));
    b.set("GemLevel", lines);
}

/// `breakdown.GemQuality`: the quality of the gem, from supports, and from global modifiers.
pub(in crate::calc) fn quality(
    b: &mut Breakdowns,
    (gem, support, global): (f64, f64, f64),
    total: f64,
) {
    let mut lines = vec![format!("{} ^8(quality from gem)", d(gem))];
    if support > 0.0 {
        lines.push(format!("+ {} ^8(quality from supports)", d(support)));
    }
    if global > 0.0 {
        lines.push(format!("+ {} ^8(quality from global modifiers)", d(global)));
    }
    lines.push(format!("= {}", d(total)));
    b.set("GemQuality", lines);
}

#[cfg(test)]
mod tests {
    use pob_core::breakdown::Breakdowns;

    use super::{GemLevelParts, level, quality};

    #[test]
    fn the_gem_level_adds_the_levels_of_supports_items_and_corruption() {
        let mut b = Breakdowns::default();
        let parts = GemLevelParts {
            gem: 19.0,
            items: 12.0,
            corruption: -1.0,
            ..GemLevelParts::default()
        };
        level(&mut b, &parts, 30.0);
        quality(&mut b, (20.0, 0.0, 5.0), 25.0);
        let lines = |name: &str| b.get(name).map_or_else(Vec::new, |b| b.lines.clone());
        assert_eq!(
            lines("GemLevel"),
            [
                "19 ^8(level from gem)",
                "+ 12 ^8(level from items)",
                "-1 ^8(level from corruption)",
                "= 30",
            ]
        );
        assert_eq!(
            lines("GemQuality"),
            [
                "20 ^8(quality from gem)",
                "+ 5 ^8(quality from global modifiers)",
                "= 25",
            ]
        );
    }
}
