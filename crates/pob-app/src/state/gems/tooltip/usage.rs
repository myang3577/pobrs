//! The lines of a skill level that both games show the same way: the cooldown, the souls of a
//! Vaal skill, and the attack or the cast time.

use pob_core::breakdown::lua_format;
use pob_data_gen::game_data::{SkillDef, SkillLevelDef};

use super::lines::{GemLineStyle, GemTextColor, Lines, span};
use super::{GemInstance, two_places};

/// `Cooldown Time: 0.50 sec (2 uses)`.
pub(super) fn cooldown_line(lines: &mut Lines, row: &SkillLevelDef) {
    if let Some(cooldown) = row.cooldown {
        let uses = row.stored_uses.filter(|uses| *uses > 1);
        let uses = uses.map_or_else(String::new, |uses| format!(" ({uses} uses)"));
        lines.labeled(
            "Cooldown Time: ",
            format!("{} sec{uses}", two_places(cooldown)),
        );
    }
}

/// `0.75 sec`, or `Instant`.
fn cast_time(skill: &SkillDef) -> String {
    match skill.cast_time.filter(|time| *time > 0.0) {
        Some(time) => format!("{} sec", two_places(time)),
        None => "Instant".to_owned(),
    }
}

/// The Vaal soul lines, then the attack lines of an attack gem, or the cast time of another gem
/// when `cast` is true.
pub(super) fn use_lines(
    lines: &mut Lines,
    instance: &GemInstance<'_>,
    (skill, row): (&SkillDef, &SkillLevelDef),
    cast: bool,
) {
    if let Some(uses) = row.vaal_stored_uses {
        let souls = f64::from(uses) * row.cost.get("Soul").copied().unwrap_or(0.0);
        let souls = format!(" Use ({} Souls)", lua_format::d(souls));
        lines.push(
            GemLineStyle::Body,
            vec![
                span(GemTextColor::Label, "Can Store "),
                span(GemTextColor::Normal, uses.to_string()),
                span(GemTextColor::Label, souls),
            ],
        );
    }
    if let Some(duration) = row.soul_prevention_duration {
        let text = format!("{} sec", lua_format::d(duration));
        lines.labeled("Soul Gain Prevention: ", text);
    }
    if instance.has_tag("attack") {
        if let Some(multiplier) = row.attack_speed_multiplier {
            let text = format!("{}% of base", lua_format::d(multiplier + 100.0));
            lines.labeled("Attack Speed: ", text);
        }
        if let Some(time) = row.attack_time {
            let text = format!("{} sec", two_places(time / 1000.0));
            lines.labeled("Attack Time: ", text);
        }
        if let Some(multiplier) = row.base_multiplier {
            let text = format!("{}% of base", lua_format::g(multiplier * 100.0));
            lines.labeled("Attack Damage: ", text);
        }
    } else if cast {
        lines.labeled("Cast Time: ", cast_time(skill));
    }
}
