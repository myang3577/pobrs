//! Gem fields extracted from the `PoE` 1 game tables.

use super::super::dat::Dat;
use super::super::gem_list::{ExportedGems, ExtractedGem, GemList, GemRows, natural_max_level};

/// Some skill gems have older rows after the current row.
pub(in super::super) const GEM_LIST: GemList = GemList {
    effects: "GemVariants",
    once: true,
    read: read_gem,
};

fn read_gem(dat: &Dat, gems: &ExportedGems, rows: &GemRows<'_>) -> Result<ExtractedGem, String> {
    let (mut gem, names) = rows.extract(gems.gem_name(rows.base, &rows.id)?)?;
    if let Some(secondary) = rows.gem_effect.link("GrantedEffect2", "GrantedEffects")? {
        gem.gem.secondary_granted_effect_id = Some(secondary.str("Id")?);
    }
    gem.gem.tag_string = names.join(", ");
    gem.gem.natural_max_level = natural_max_level(dat, rows.skill_gem)?;
    Ok(gem)
}
