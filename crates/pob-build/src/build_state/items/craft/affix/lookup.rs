//! Tiers of the Bloodmarked affixes whose value the game shows as a name, such as
//! `Legacy of (1-14)`: one tier for each name (upstream `itemLib.getLookupOptions` in
//! `ItemsTabClass:AddCustomModifierToDisplayItem`).

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, GameDataBundle, ItemAffixDef};

use super::pool::AffixTierOption;
use super::rolls::affix_roll_count;
use crate::BuildError;
use crate::build_state::items::craft::invalid;

/// Separates the affix id and the value of a name tier in a tier id.
const NAME_SEPARATOR: char = '#';

/// The tiers of `affix`: one for each name when it is a Bloodmarked affix whose value is a name,
/// else one.
pub(super) fn affix_tiers(
    game: Game,
    affix: &ItemAffixDef,
    weight: u32,
    data: &GameDataBundle,
) -> Vec<AffixTierOption> {
    let tier = |id: String, lines: Vec<String>| AffixTierOption {
        id,
        affix_name: affix.affix_name.clone(),
        level: affix.level,
        rolls: affix_roll_count(game, &lines),
        lines,
        weight,
    };
    let options = affix
        .lines
        .first()
        .filter(|_| affix.source == AffixSource::Bloodmarked)
        .and_then(|line| {
            data.mod_scalability
                .lookup_options(line, &data.stat_lookups)
        });
    let Some(options) = options else {
        return vec![tier(affix.id.clone(), affix.lines.clone())];
    };
    options
        .into_iter()
        .map(|option| {
            let mut lines = affix.lines.clone();
            lines[0] = option.line;
            tier(
                format!("{}{NAME_SEPARATOR}{}", affix.id, option.index),
                lines,
            )
        })
        .collect()
}

/// The affix of the tier `tier_id` and the lines that the tier adds.
pub(super) fn tier_affix<'a>(
    game: Game,
    data: &'a GameDataBundle,
    tier_id: &str,
) -> Result<(&'a ItemAffixDef, Vec<String>), BuildError> {
    let tier_id = tier_id.trim();
    let (affix_id, index) = match tier_id.split_once(NAME_SEPARATOR) {
        Some((affix_id, index)) => (affix_id, Some(index)),
        None => (tier_id, None),
    };
    let affix = data
        .affix_by_id(affix_id)
        .ok_or_else(|| invalid(format!("unknown affix '{affix_id}'")))?;
    let Some(index) = index else {
        return Ok((affix, affix.lines.clone()));
    };
    affix_tiers(game, affix, 0, data)
        .into_iter()
        .find(|tier| tier.id == tier_id)
        .map(|tier| (affix, tier.lines))
        .ok_or_else(|| invalid(format!("affix '{affix_id}' has no name {index}")))
}
