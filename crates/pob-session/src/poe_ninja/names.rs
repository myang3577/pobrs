//! The names that poe.ninja uses for gems and items.

use pob_core::Game;
use pob_core::compare::item_identity;

const SUPPORT_SUFFIX: &str = " Support";

/// The in-game name of a support gem, which poe.ninja uses. `PoE` 1 support gems end with
/// " Support" in game, but `name_spec` drops it. Assumption, not checked on poe.ninja: `PoE` 2
/// support gems have no suffix.
pub(super) fn support_name(game: Game, name_spec: &str) -> String {
    if game == Game::Poe2 || name_spec.ends_with(SUPPORT_SUFFIX) {
        return name_spec.to_owned();
    }
    format!("{name_spec}{SUPPORT_SUFFIX}")
}

/// The name of a unique item from its item text. `None` for other rarities. A relic is a unique
/// item with other art, so poe.ninja lists it by its unique name.
pub(super) fn unique_item_name(raw: &str) -> Option<String> {
    let (rarity, name, _) = item_identity(raw);
    if matches!(rarity.as_deref(), Some("UNIQUE" | "RELIC")) {
        name
    } else {
        None
    }
}
