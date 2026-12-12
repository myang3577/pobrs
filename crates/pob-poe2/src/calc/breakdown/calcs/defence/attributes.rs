//! Attributes, attribute requirements, and the presence and surrounded radii
//! (`doActorAttribsConditions` of `CalcPerform.lua`).

use pob_core::breakdown::lua_format::{f, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown, area, simple};
use pob_core::mod_db::{EvalConfig, ModStore};

use super::colors::NEGATIVE;

/// `breakdown[stat] = breakdown.simple(nil, nil, output[stat], stat)` (`CalcPerform.lua:305`).
pub(in crate::calc) fn attribute(b: &mut Breakdowns, db: &dyn ModStore, stat: &str, value: f64) {
    match simple(db, 0.0, &EvalConfig::default(), value, &[stat]) {
        Some(lines) => b.set(stat, lines),
        None => b.remove(stat),
    }
}

/// One source of an attribute requirement (`env.requirementsTable`).
pub(in crate::calc) struct RequirementRow {
    /// The requirement after the global multipliers.
    pub req: f64,
    /// Whether the attribute does not meet the requirement.
    pub unmet: bool,
    /// `Item`, `Gem`, or `Support Gems`.
    pub source: &'static str,
    /// The colored name of the item or the gem.
    pub name: String,
}

impl RequirementRow {
    /// The row of the support gems: each support gem requires 5 of the attribute of its color.
    pub(in crate::calc) fn support_gems(attr: &str, req: f64, unmet: bool) -> Self {
        let (color, name) = match attr {
            "Str" => ("^xE05030", "Strength"),
            "Dex" => ("^x70FF70", "Dexterity"),
            _ => ("^x7070FF", "Intelligence"),
        };
        Self {
            req,
            unmet,
            source: "Support Gems",
            name: format!("{} {color}{name} Support Gems", num(req / 5.0)),
        }
    }
}

/// `breakdown["Req"..attr]` (`CalcPerform.lua:1969-2024`). The Calcs tab shows the highest
/// requirement first.
pub(in crate::calc) fn requirements(b: &mut Breakdowns, attr: &str, mut rows: Vec<RequirementRow>) {
    rows.sort_by(|a, b| b.req.total_cmp(&a.req));
    let mut table = BreakdownTable::new(&[attr, "Source", "Source Name"]);
    table.rows = rows
        .into_iter()
        .map(|row| {
            let req = if row.unmet {
                format!("{NEGATIVE}{}", num(row.req))
            } else {
                num(row.req)
            };
            vec![req, row.source.to_owned(), row.name]
        })
        .collect();
    let breakdown = CalcBreakdown {
        tables: vec![table],
        ..CalcBreakdown::default()
    };
    b.set_breakdown(format!("Req{attr}"), breakdown);
}

/// The radius of a buff area such as the presence (`calcBuffRadius`).
pub(in crate::calc) struct BuffRadius {
    /// Base radius, in tenths of a metre.
    pub base: f64,
    /// Increased and more modifiers of the radius.
    pub inc: f64,
    pub more: f64,
    /// Radius with its modifiers.
    pub scaled: f64,
    /// Modifier of the area.
    pub area_mod: f64,
    /// Radius with the modifier of the area, rounded down.
    pub total: f64,
}

/// `breakdown[key.."Radius"]`, and `breakdown[key.."Mod"]` when modifiers change the radius
/// (`CalcPerform.lua:289-297`).
pub(in crate::calc) fn buff_radius(b: &mut Breakdowns, key: &str, radius: &BuffRadius) {
    let mut breakdown = area(
        "",
        (radius.scaled, radius.area_mod, radius.total),
        None,
        None,
    );
    // Upstream gives no label.
    breakdown.lines.retain(|line| !line.is_empty());
    b.set_breakdown(format!("{key}Radius"), breakdown);
    if ne(radius.base, radius.scaled) {
        let lines = vec![
            format!("{}m ^8(base radius)", f(radius.base / 10.0, 1)),
            format!(" x {}  ^8(inc)", f(1.0 + radius.inc / 100.0, 2)),
            format!(" x {}  ^8(more)", f(radius.more, 2)),
            format!(" = {}m", f(radius.scaled / 10.0, 1)),
        ];
        b.set(format!("{key}Mod"), lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buff_radius_shows_the_area_modifier() {
        let mut b = Breakdowns::default();
        let radius = BuffRadius {
            base: 40.0,
            inc: 0.0,
            more: 1.0,
            scaled: 40.0,
            area_mod: 1.6,
            total: 50.0,
        };
        buff_radius(&mut b, "Presence", &radius);
        let presence = b.get("PresenceRadius");
        assert_eq!(
            presence.map(|b| b.lines.clone()),
            Some(vec![
                "4.0m ^8(base radius)".to_owned(),
                "x 1.26 ^8(square root of area of effect modifier)".to_owned(),
                "= 5.0m".to_owned(),
            ])
        );
        assert_eq!(presence.and_then(|b| b.radius), Some(50.0));
        assert!(b.get("PresenceMod").is_none());
    }

    #[test]
    fn requirement_rows_show_unmet_requirements_first_in_red() {
        let mut b = Breakdowns::default();
        let gem = RequirementRow {
            req: 33.0,
            unmet: true,
            source: "Gem",
            name: "^x7070FFSpark ^720/0".to_owned(),
        };
        let supports = RequirementRow::support_gems("Int", 20.0, false);
        requirements(&mut b, "Int", vec![supports, gem]);
        let table = b.get("ReqInt").and_then(|b| b.tables.first());
        let rows = table.map(|table| table.rows.clone());
        assert_eq!(
            rows,
            Some(vec![
                vec![
                    "^xDD002233".to_owned(),
                    "Gem".to_owned(),
                    "^x7070FFSpark ^720/0".to_owned()
                ],
                vec![
                    "20".to_owned(),
                    "Support Gems".to_owned(),
                    "4 ^x7070FFIntelligence Support Gems".to_owned()
                ],
            ])
        );
    }
}
