//! Attribute requirements of gems.

use pob_core::build_xml::GemSpec;
use pob_data_gen::game_data::{GemColor, GemDef, SkillDef};

use super::Env;
use crate::calc::skill;

/// Attribute requirement entry of one active skill gem (`requirementsTableGems`).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct GemRequirement {
    pub name: String,
    /// `<color><name> ^7<level>/<quality>`, as the Calcs tab names the gem.
    pub label: String,
    pub str_req: f64,
    pub dex_req: f64,
    pub int_req: f64,
    pub is_melee: bool,
}

/// `calcLib.getGemStatRequirement`: gem attribute requirement for a level requirement and weight.
#[must_use]
pub fn gem_stat_requirement(level_req: u32, multi: u32, is_support: bool) -> f64 {
    if multi == 0 || is_support {
        return 0.0;
    }
    let req = ((5.0 + (f64::from(level_req) - 3.0) * 1.7) * (f64::from(multi) / 100.0).powf(0.9))
        .round()
        + 4.0;
    if req < 8.0 { 0.0 } else { req }
}

pub(super) fn collect_gem_req(env: &mut Env, gem: &GemSpec, def: &GemDef, sk: Option<&SkillDef>) {
    let lvl_req = sk
        .and_then(|s| skill::level_def(s, gem.level.unwrap_or(1)))
        .map_or(1, |l| l.level_requirement);
    let is_melee = def.tags.iter().any(|t| t == "melee")
        || sk.is_some_and(|s| s.skill_types.iter().any(|t| t == "Melee"));
    let str_req = gem_stat_requirement(lvl_req, def.req_str, false);
    let dex_req = gem_stat_requirement(lvl_req, def.req_dex, false);
    let int_req = gem_stat_requirement(lvl_req, def.req_int, false);
    if str_req > 0.0 || dex_req > 0.0 || int_req > 0.0 {
        // `gemInstance.color` is the color of the attribute of the skill (`SkillsTab.lua`).
        let color = sk
            .and_then(|s| s.color)
            .map_or("^xC8C8C8", |color| match color {
                GemColor::Red => "^xE05030",
                GemColor::Green => "^x70FF70",
                GemColor::Blue => "^x7070FF",
                GemColor::White => "^xC8C8C8",
            });
        let (level, quality) = (gem.level.unwrap_or(1), gem.quality.unwrap_or(0));
        env.gem_reqs.push(GemRequirement {
            name: gem.name_spec.clone(),
            label: format!("{color}{} ^7{level}/{quality}", gem.name_spec),
            str_req,
            dex_req,
            int_req,
            is_melee,
        });
    }
}
