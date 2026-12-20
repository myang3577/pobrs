//! `Data/Gems.lua` of the `PoE` 1 skill export.

use std::fmt::Write as _;

use super::super::dat::Dat;
use super::super::gem_list::{ExportedGems, GemList, GemRows, progression_levels};

/// The `Data/Gems.lua` of the export. Some skills have an older version in the game files that
/// would match again, so each gem effect is written once.
pub(in super::super) const GEM_LIST: GemList = GemList {
    effects: "GemVariants",
    once: true,
    write: write_gem,
};

fn write_gem<'a>(
    dat: &'a Dat,
    gems: &ExportedGems,
    gem: &GemRows<'a>,
    out: &mut String,
) -> Result<(), String> {
    gem.write_head(out, &gems.gem_name(gem.base, &gem.id)?)?;
    if let Some(secondary) = gem.gem_effect.link("GrantedEffect2", "GrantedEffects")? {
        let _ = writeln!(
            out,
            "\t\tsecondaryGrantedEffectId = \"{}\",",
            secondary.str("Id")?
        );
    }
    gem.write_secondary(out)?;
    let names = gem.write_tags(out)?;
    let _ = writeln!(out, "\t\ttagString = \"{}\",", names.join(", "));
    gem.write_requirements(out)?;
    let levels = progression_levels(dat, gem.skill_gem)?.len().max(1);
    let _ = writeln!(out, "\t\tnaturalMaxLevel = {levels},");
    out.push_str("\t},\n");
    Ok(())
}
