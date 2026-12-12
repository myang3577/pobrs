//! Level and quality of the gem of the main skill (`CalcPerform.lua:3716-3767`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::d;

/// The parts of the level of the gem.
pub(in crate::calc) struct GemLevel {
    /// Level of the gem itself (`GemLevel`).
    pub gem: f64,
    /// Levels from the linked supports (`GemSupportLevel`).
    pub support: f64,
    /// Levels from items and other global modifiers (`GemGlobalLevel`).
    pub items: f64,
    /// Levels from the corruption of the gem (`GemCorruptionLevel`).
    pub corruption: f64,
    /// Whether the skill has the level of the gem that grants it (`inheritsGemLevel`).
    pub inherits: bool,
    pub total: f64,
}

/// `breakdown.GemLevel`.
pub(in crate::calc) fn level(b: &mut Breakdowns, parts: &GemLevel) {
    let mut lines = vec![format!("{} ^8(level from gem)", d(parts.gem))];
    // The supports of a skill that inherits the level do not change it.
    if !parts.inherits {
        for (value, source) in [(parts.support, "support"), (parts.items, "items")] {
            if value > 0.0 {
                lines.push(format!("+ {} ^8(level from {source})", d(value)));
            }
        }
        if parts.corruption > 0.0 {
            let corruption = d(parts.corruption);
            lines.push(format!("+ {corruption} ^8(level from corruption)"));
        } else if parts.corruption < 0.0 {
            lines.push(format!("{} ^8(level from corruption)", d(parts.corruption)));
        }
    }
    lines.push(format!("= {}", d(parts.total)));
    b.set("GemLevel", lines);
}

/// `breakdown.GemQuality`: the quality of the gem, from the supports, and from global modifiers.
pub(in crate::calc) fn quality(b: &mut Breakdowns, [gem, support, global]: [f64; 3], total: f64) {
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
    use super::*;

    #[test]
    fn gem_level_lists_the_positive_sources_and_a_negative_corruption() {
        let mut b = Breakdowns::default();
        let mut parts = GemLevel {
            gem: 20.0,
            support: 0.0,
            items: 14.0,
            corruption: 1.0,
            inherits: false,
            total: 35.0,
        };
        level(&mut b, &parts);
        let lines = |b: &Breakdowns, name: &str| b.get(name).map(|b| b.lines.clone());
        assert_eq!(
            lines(&b, "GemLevel"),
            Some(vec![
                "20 ^8(level from gem)".to_owned(),
                "+ 14 ^8(level from items)".to_owned(),
                "+ 1 ^8(level from corruption)".to_owned(),
                "= 35".to_owned(),
            ])
        );
        parts.corruption = -1.0;
        parts.total = 33.0;
        level(&mut b, &parts);
        assert_eq!(
            lines(&b, "GemLevel").and_then(|lines| lines.get(2).cloned()),
            Some("-1 ^8(level from corruption)".to_owned())
        );
        quality(&mut b, [20.0, 0.0, 6.0], 26.0);
        assert_eq!(
            lines(&b, "GemQuality"),
            Some(vec![
                "20 ^8(quality from gem)".to_owned(),
                "+ 6 ^8(quality from global modifiers)".to_owned(),
                "= 26".to_owned(),
            ])
        );
    }
}
