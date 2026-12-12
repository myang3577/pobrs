//! Warning lines of the problems that a calculation finds (`Build.lua` `InsertItemWarnings` and
//! the Aspect count of `AddDisplayStatList`).

use pob_core::{CalcWarnings, Game};

/// The Aspect warning of the player (`PoE` 1).
pub(super) fn aspect_warning(warnings: &CalcWarnings) -> Option<String> {
    warnings
        .aspects
        .then(|| "You have more than one Aspect skill active".to_owned())
}

/// The warnings of the items and gems, in upstream order.
pub(super) fn item_warnings(game: Game, warnings: &CalcWarnings) -> Vec<String> {
    let mut lines: Vec<String> = warnings
        .jewel_limit
        .iter()
        .map(|key| format!("You are exceeding jewel limit with the jewel {key}"))
        .collect();
    lines.extend(
        warnings
            .augment_limit
            .iter()
            .map(|names| format!("You are exceeding augment limit with: {names}")),
    );
    let place = match game {
        Game::Poe1 => "slot",
        Game::Poe2 => "socket group",
    };
    lines.extend(
        warnings
            .socket_limit
            .iter()
            .map(|slot| format!("You have too many gems in your {slot} {place}")),
    );
    if !warnings.missing_anoint.is_empty() {
        lines.push(format!(
            "You have eligible items missing an anoint: {}",
            warnings.missing_anoint.join(", ")
        ));
    }
    lines.extend(warnings.lineage_limit.iter().map(|limit| {
        format!(
            "You have too many {} lineage support gems allocated. Max allowed is {}. Locations: {}",
            limit.gem,
            limit.max,
            limit.groups.join(", ")
        )
    }));
    if let Some(groups) = warnings.gem_groups {
        lines.push(format!(
            "You have too many gem groups allocated. Max allowed is {}. You have {} \
             non-item/non-granted gem groups allocated.",
            groups.max, groups.used
        ));
    }
    lines
}
