//! The filters for the levels, the sockets, and the states of an item.

use pob_core::Game;

use super::category::{category, uses_base_in_stats};
use super::filter::{FilterKey, FilterTarget, PriceFilter};
use super::icon::{FactIcon, VAAL_ORB};
use super::{PriceItemKind, mods};
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};

/// The group of the filters that `PoE` 1 has for the item level and the quality.
const MISC: &str = "misc_filters";
/// The group of the filters for the type of the item. `PoE` 2 has the item level and the quality
/// in it.
const TYPE: &str = "type_filters";

/// The quality that each player can give to an item.
const NORMAL_QUALITY: u32 = 20;
/// The categories of the `PoE` 2 weapons that have their own currency for quality.
const POE2_CASTER_WEAPONS: [&str; 3] = ["weapon.wand", "weapon.staff", "weapon.sceptre"];
/// The unidentified tier from which an item costs more than its base.
const HIGH_TIER: u32 = 5;
/// The unique items with a price that depends on their item level while they are not identified.
/// The easier version of a boss drops a lower level, which cannot have the best mods.
const PRICED_BY_LEVEL: [&str; 4] = [
    "From Nothing",
    "Pale Sovereign's Demand",
    "Prism of Belief",
    "Watcher's Eye",
];
/// The categories with mods that need no high item level.
const LOW_MOD_LEVELS: [&str; 6] = [
    "jewel",
    "flask",
    "flask.charm",
    "tincture",
    "azmeri.charm",
    "sanctum.relic",
];
/// The item levels from which a cluster jewel can have more passives, and the highest level with
/// the passives of the levels below them.
const CLUSTER_LEVELS: [(u32, Option<u32>); 5] = [
    (84, None),
    (75, None),
    (68, Some(74)),
    (50, Some(67)),
    (1, Some(49)),
];
/// The item levels from which the unique item Agnerod makes a better one.
const AGNEROD_LEVELS: [u32; 4] = [82, 80, 78, 75];
/// The number of memory strands from which an item costs more.
const MANY_STRANDS: u32 = 60;
/// The number of linked sockets that changes the price of an item, and the highest number.
const FIVE_LINKS: usize = 5;
const SIX_LINKS: usize = 6;
/// The number of support sockets from which a `PoE` 2 gem costs more.
const VALUABLE_GEM_SOCKETS: usize = 3;
/// The scale of stored experience in the popup, so that the number fits in its field.
const EXPERIENCE_MILLIONS: f64 = 1_000_000.0;
/// The item classes that a catalyst can improve in each game. `PoE` 2 has them in
/// `catalysts[].item_classes` of the game data; the `PoE` 1 client data has no such column.
const POE1_CATALYST_CLASSES: [&str; 3] = ["Amulets", "Belts", "Rings"];
pub(super) const POE2_CATALYST_CLASSES: [&str; 3] = ["Amulets", "Jewels", "Rings"];
/// The pseudo stat for the unrevealed mods of a `PoE` 2 item.
pub(super) const UNREVEALED_MODS: &str = "pseudo.pseudo_number_of_unrevealed_mods";

/// The influences and their pseudo stats.
pub(super) const INFLUENCES: [(GameItemState, &str, &str); 6] = [
    (
        GameItemState::Shaper,
        "Shaper influence",
        "pseudo.pseudo_has_shaper_influence",
    ),
    (
        GameItemState::Elder,
        "Elder influence",
        "pseudo.pseudo_has_elder_influence",
    ),
    (
        GameItemState::Crusader,
        "Crusader influence",
        "pseudo.pseudo_has_crusader_influence",
    ),
    (
        GameItemState::Hunter,
        "Hunter influence",
        "pseudo.pseudo_has_hunter_influence",
    ),
    (
        GameItemState::Redeemer,
        "Redeemer influence",
        "pseudo.pseudo_has_redeemer_influence",
    ),
    (
        GameItemState::Warlord,
        "Warlord influence",
        "pseudo.pseudo_has_warlord_influence",
    ),
];

/// The states that the trade site has a filter for.
const STATES: [(GameItemState, &str, &str); 6] = [
    (
        GameItemState::TwiceCorrupted,
        "Corrupted twice",
        "twice_corrupted",
    ),
    (GameItemState::Mirrored, "Mirrored", "mirrored"),
    (GameItemState::Split, "Split", "split"),
    (
        GameItemState::Synthesised,
        "Synthesised",
        "synthesised_item",
    ),
    (GameItemState::Fractured, "Fractured", "fractured_item"),
    (GameItemState::Sanctified, "Sanctified", "sanctified"),
];

const fn type_group(game: Game) -> &'static str {
    match game {
        Game::Poe1 => MISC,
        Game::Poe2 => TYPE,
    }
}

/// The highest item level that a mod of `game` needs. A higher level does not change the price.
const fn highest_mod_level(game: Game) -> u32 {
    match game {
        Game::Poe1 => 86,
        Game::Poe2 => 82,
    }
}

fn state(text: &str, on: bool, key: &'static str, option: &'static str) -> PriceFilter {
    PriceFilter::fixed(
        text,
        on,
        FilterTarget::Choice(FilterKey(MISC, key), option.into()),
    )
}

fn item_level(game: Game, item: &GameItem, on: bool) -> Option<PriceFilter> {
    let level = item.facts.item_level?;
    if category(game, item) == Some("jewel.cluster") {
        let (min, max) = CLUSTER_LEVELS.iter().find(|(min, _)| *min <= level)?;
        let filter = at_least_level(game, on, *min);
        return Some(match max {
            Some(max) => filter.at_most(f64::from(*max)),
            None => filter,
        });
    }
    let level = level.min(highest_mod_level(game));
    Some(at_least_level(game, on, level))
}

/// The tier of a map or a waystone.
pub(super) fn map_tier(game: Game, tier: u32) -> PriceFilter {
    let text = match game {
        Game::Poe1 => "Map tier",
        Game::Poe2 => "Waystone tier",
    };
    let target = FilterTarget::Property(FilterKey("map_filters", "map_tier"));
    PriceFilter::exactly(text, true, f64::from(tier), target).fact()
}

fn at_least_level(game: Game, on: bool, level: u32) -> PriceFilter {
    let key = FilterKey(type_group(game), "ilvl");
    PriceFilter::at_least("Item level", on, f64::from(level), key)
}

/// The filters for an item with hidden mods.
fn unidentified(game: Game, item: &GameItem) -> Vec<PriceFilter> {
    let mut filters = Vec::new();
    if !item.facts.has(GameItemState::Unidentified) {
        return filters;
    }
    let is_unique = item.rarity == GameItemRarity::Unique;
    let title = item.title.as_deref();
    if title.is_some_and(|title| PRICED_BY_LEVEL.contains(&title)) {
        let level = item.facts.item_level;
        filters.extend(level.map(|level| at_least_level(game, true, level)));
    }
    if let Some(tier) = item.facts.unidentified_tier {
        let key = FilterKey(MISC, "unidentified_tier");
        let is_high = tier >= HIGH_TIER;
        filters.push(PriceFilter::at_least(
            "Unidentified tier",
            is_high,
            f64::from(tier),
            key,
        ));
    }
    if is_unique || item.facts.unidentified_tier.is_none() {
        // Few players sell an item that is not unique without its mods.
        filters.push(state("Unidentified", is_unique, "identified", "false"));
    }
    filters
}

fn quality(game: Game, item: &GameItem, on: bool) -> PriceFilter {
    let quality = f64::from(item.facts.quality.unwrap_or(0));
    let key = FilterKey(type_group(game), "quality");
    PriceFilter::at_least("Quality", on, quality, key).with_icon(quality_icon(game, item))
}

/// The currency that improves the quality of `item`.
fn quality_icon(game: Game, item: &GameItem) -> Option<FactIcon> {
    if item.rarity == GameItemRarity::Gem {
        return Some(FactIcon::Currency("Gemcutter's Prism"));
    }
    let category = category(game, item)?;
    if game == Game::Poe2 && POE2_CASTER_WEAPONS.contains(&category) {
        return Some(FactIcon::Currency("Arcanist's Etcher"));
    }
    let group = category
        .split_once('.')
        .map_or(category, |(group, _)| group);
    Some(FactIcon::Currency(match group {
        "weapon" => "Blacksmith's Whetstone",
        "armour" => "Armourer's Scrap",
        "flask" => "Glassblower's Bauble",
        _ => return None,
    }))
}

fn corrupted(on: bool) -> PriceFilter {
    state("Corrupted", on, "corrupted", "true").with_icon(FactIcon::Currency(VAAL_ORB))
}

fn not_corrupted(on: bool) -> PriceFilter {
    state("Not corrupted", on, "corrupted", "false").with_icon(FactIcon::Unused(VAAL_ORB))
}

/// The filter for an item with a price that depends on its corruption.
fn corruption(item: &GameItem) -> PriceFilter {
    if item.facts.has(GameItemState::Corrupted) {
        corrupted(true)
    } else {
        not_corrupted(true)
    }
}

/// The facts that are the value of the item.
pub(super) fn first_filters(game: Game, kind: PriceItemKind, item: &GameItem) -> Vec<PriceFilter> {
    let level = item.facts.gem_level.map(|level| {
        let key = FilterKey(MISC, "gem_level");
        PriceFilter::at_least("Gem level", true, f64::from(level), key)
    });
    match kind {
        PriceItemKind::Gem => {
            let has_quality = item.facts.quality.is_some();
            let mut filters: Vec<PriceFilter> = level.into_iter().collect();
            filters.push(quality(game, item, has_quality));
            filters.push(corruption(item));
            if game == Game::Poe2 && item.facts.sockets > 0 {
                let key = FilterKey(MISC, "gem_sockets");
                let sockets = count(item.facts.sockets);
                let on = item.facts.sockets >= VALUABLE_GEM_SOCKETS;
                filters.push(
                    PriceFilter::at_least("Sockets", on, sockets, key)
                        .with_icon(FactIcon::Currency("Lesser Jeweller's Orb")),
                );
            }
            filters
        }
        // The level of an item such as a wombgift is the level of the items that it makes.
        PriceItemKind::Named => level
            .into_iter()
            .chain(
                item.facts
                    .item_level
                    .filter(|_| game == Game::Poe1 && item.rarity == GameItemRarity::Other)
                    .map(|level| at_least_level(game, true, level)),
            )
            .collect(),
        PriceItemKind::Base => {
            let category = category(game, item);
            let on = item.class != "Idols"
                && !category.is_some_and(|category| LOW_MOD_LEVELS.contains(&category));
            let mut filters: Vec<PriceFilter> = item_level(game, item, on).into_iter().collect();
            filters.extend(influences(item, true));
            filters
        }
        PriceItemKind::Unique => item
            .facts
            .map_tier
            .map(|tier| map_tier(game, tier))
            .into_iter()
            .collect(),
        PriceItemKind::Gear
        | PriceItemKind::Map
        | PriceItemKind::MapBase
        | PriceItemKind::Area
        | PriceItemKind::Beast
        | PriceItemKind::Viscera => Vec::new(),
    }
}

/// The other facts, after the mods.
pub(super) fn last_filters(game: Game, kind: PriceItemKind, item: &GameItem) -> Vec<PriceFilter> {
    let mut filters = Vec::new();
    match kind {
        PriceItemKind::Gem
        | PriceItemKind::Named
        | PriceItemKind::Beast
        | PriceItemKind::Viscera => return filters,
        PriceItemKind::Gear => {
            filters.extend(base(game, item));
            // A player who reveals the mod wants the best ones.
            filters.extend(item_level(game, item, mods::has_veiled(item)));
            filters.extend(influences(item, false));
        }
        PriceItemKind::Unique => filters.extend(agnerod(game, item)),
        PriceItemKind::Base | PriceItemKind::Map | PriceItemKind::MapBase | PriceItemKind::Area => {
        }
    }
    filters.extend(veiled(game, item));
    filters.extend(memory_strands(kind, item));
    filters.extend(unidentified(game, item));
    filters.extend(corruption_filter(game, kind, item));
    if item
        .facts
        .quality
        .is_some_and(|quality| quality > NORMAL_QUALITY)
    {
        let on = kind == PriceItemKind::Base
            || matches!(category(game, item), Some("flask" | "tincture"));
        filters.push(quality(game, item, on));
    } else {
        filters.extend(no_quality(game, kind, item));
    }
    filters.extend(sockets(game, item));
    if item.facts.has(GameItemState::Foil) {
        let target = FilterTarget::Choice(FilterKey(TYPE, "rarity"), "uniquefoil".into());
        filters.push(PriceFilter::fixed("Foil", true, target));
    }
    filters.extend(
        STATES
            .iter()
            .filter(|(known, ..)| item.facts.has(*known))
            .map(|(known, text, key)| {
                // They stay on a base, and a base without them has a different price.
                let stays = matches!(
                    known,
                    GameItemState::Fractured | GameItemState::Synthesised | GameItemState::Mirrored
                );
                let on = kind == PriceItemKind::Base && stays;
                state(text, on, key, "true").with_icon(FactIcon::of_state(game, *known))
            }),
    );
    filters
}

fn corruption_filter(game: Game, kind: PriceItemKind, item: &GameItem) -> Option<PriceFilter> {
    let is_magic_jewel = item.rarity == GameItemRarity::Magic
        && matches!(category(game, item), Some("jewel" | "jewel.abyss"));
    let is_rollable_area = matches!(
        item.class.as_str(),
        "Blueprints" | "Contracts" | "Expedition Logbooks"
    );
    match (kind, item.facts.has(GameItemState::Corrupted)) {
        (PriceItemKind::Unique, _) => Some(corruption(item)),
        (_, true) => Some(corrupted(kind == PriceItemKind::Base || is_magic_jewel)),
        // A corrupted item has no use as a crafting base, and a corrupted heist or logbook cannot
        // be rolled or split.
        (PriceItemKind::Base | PriceItemKind::MapBase, false) => Some(not_corrupted(true)),
        (PriceItemKind::Area, false) if is_rollable_area => Some(not_corrupted(true)),
        (PriceItemKind::Gear, false) => Some(not_corrupted(false)),
        _ => None,
    }
}

/// Whether `item` has a `PoE` 1 conqueror, Shaper, or Elder influence.
pub(super) fn has_influence(item: &GameItem) -> bool {
    INFLUENCES.iter().any(|(state, ..)| item.facts.has(*state))
}

/// The base of an item that the search finds by its category. A player who wants to craft needs the
/// same base.
fn base(game: Game, item: &GameItem) -> Option<PriceFilter> {
    category(game, item).filter(|category| !uses_base_in_stats(game, item, category))?;
    let target = FilterTarget::BaseType(item.base_type.clone());
    Some(PriceFilter::fixed(
        format!("Base: {}", item.base_type),
        false,
        target,
    ))
}

/// The filter for a magic item as a crafting base. `keeps_mod` tells that the search has one of
/// its mods: a rare item with the same mod has other mods that the player does not want. Without
/// such a mod, an Orb of Scouring makes each `PoE` 1 item the same base. `PoE` 2 has no such orb.
/// The Adorned improves only magic jewels.
pub(super) fn magic(game: Game, item: &GameItem, keeps_mod: bool) -> Option<PriceFilter> {
    let is_magic =
        item.rarity == GameItemRarity::Magic && !item.facts.has(GameItemState::Unidentified);
    let is_jewel = matches!(category(game, item), Some("jewel" | "jewel.abyss"));
    let target = FilterTarget::Choice(FilterKey(TYPE, "rarity"), "magic".into());
    let on = game == Game::Poe2 || is_jewel || keeps_mod;
    is_magic.then(|| PriceFilter::fixed("Magic", on, target).fact())
}

/// The item level of one of the Agnerod staves: it sets the tier of the Vinktar Square.
fn agnerod(game: Game, item: &GameItem) -> Option<PriceFilter> {
    let title = item.title.as_deref()?;
    let level = item.facts.item_level?;
    let step = AGNEROD_LEVELS.iter().find(|step| **step <= level)?;
    title
        .starts_with("Agnerod")
        .then(|| at_least_level(game, true, *step))
}

/// The filter for an item without catalyst quality: catalysts raise the values of mods, so the
/// trade site otherwise compares the item with worse items that have quality.
fn no_quality(game: Game, kind: PriceItemKind, item: &GameItem) -> Option<PriceFilter> {
    if !matches!(kind, PriceItemKind::Gear | PriceItemKind::Unique)
        || item.facts.has(GameItemState::Unidentified)
        || !mods::can_craft(item)
    {
        return None;
    }
    let classes = match game {
        Game::Poe1 => &POE1_CATALYST_CLASSES[..],
        Game::Poe2 => &POE2_CATALYST_CLASSES[..],
    };
    if !classes.contains(&item.class.as_str()) || has_quality_line(item) {
        return None;
    }
    let target = FilterTarget::Property(FilterKey(type_group(game), "quality"));
    Some(PriceFilter {
        max: Some(0.0),
        ..PriceFilter::fixed("No quality", !mods::has_veiled(item), target)
    })
}

/// Whether the text of `item` has a normal quality line or a catalyst quality line.
fn has_quality_line(item: &GameItem) -> bool {
    item.text.lines().any(|line| {
        let line = line.trim();
        line.starts_with("Quality:") || line.starts_with("Quality (")
    })
}

/// The experience in a Facetor's Lens (`PoE` 1). It is a stat with a slider, not a fact.
pub(super) fn stored_experience(game: Game, item: &GameItem) -> Option<PriceFilter> {
    if game != Game::Poe1 {
        return None;
    }
    let digits: String = item
        .property("Stored Experience")?
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' '))
        .filter(char::is_ascii_digit)
        .collect();
    let experience = digits.parse::<f64>().ok().filter(|value| *value > 0.0)?;
    let key = FilterKey(MISC, "stored_experience");
    Some(PriceFilter::as_good_as(
        "Stored experience (millions)",
        true,
        experience / EXPERIENCE_MILLIONS,
        false,
        FilterTarget::ScaledProperty(key, EXPERIENCE_MILLIONS),
    ))
}

/// The filter for an item with a mod that its owner can still choose.
fn veiled(game: Game, item: &GameItem) -> Option<PriceFilter> {
    match game {
        Game::Poe1 => mods::has_veiled(item).then(|| state("Veiled", true, "veiled", "true")),
        Game::Poe2 => {
            let count = mods::unrevealed_mods(item);
            let target = FilterTarget::Stats {
                ids: vec![UNREVEALED_MODS.to_owned()],
                invert: false,
            };
            (count > 0).then(|| PriceFilter::count("Unrevealed mods", true, count, target))
        }
    }
}

/// The memory strands of an item. Only a player who crafts the item can use them.
fn memory_strands(kind: PriceItemKind, item: &GameItem) -> Option<PriceFilter> {
    let strands: u32 = item.property("Memory Strands")?.parse().ok()?;
    let target = FilterTarget::Property(FilterKey(MISC, "memory_level"));
    let on = kind == PriceItemKind::Base && strands >= MANY_STRANDS;
    Some(PriceFilter::as_good_as(
        "Memory strands",
        on,
        f64::from(strands),
        false,
        target,
    ))
}

fn influences(item: &GameItem, on: bool) -> impl Iterator<Item = PriceFilter> {
    let known = INFLUENCES
        .iter()
        .filter(|(state, ..)| item.facts.has(*state));
    known.map(move |(known, text, id)| {
        let target = FilterTarget::Stats {
            ids: vec![(*id).to_owned()],
            invert: false,
        };
        // Only `PoE` 1 has influences.
        PriceFilter::fixed(*text, on, target).with_icon(FactIcon::of_state(Game::Poe1, *known))
    })
}

/// The links of a `PoE` 1 item, or the sockets of a `PoE` 2 item.
fn sockets(game: Game, item: &GameItem) -> Option<PriceFilter> {
    let (sockets, links) = (item.facts.sockets, item.facts.links);
    match game {
        Game::Poe1 => (links >= FIVE_LINKS).then(|| {
            let key = FilterKey("socket_filters", "links");
            PriceFilter::at_least("Linked sockets", links >= SIX_LINKS, count(links), key)
                .with_icon(FactIcon::Currency("Orb of Fusing"))
        }),
        Game::Poe2 => (sockets > 0).then(|| {
            let key = FilterKey("equipment_filters", "total_augment_sockets");
            PriceFilter::at_least("Sockets", false, count(sockets), key)
                .with_icon(FactIcon::Currency("Artificer's Orb"))
        }),
    }
}

fn count(sockets: usize) -> f64 {
    u32::try_from(sockets).map_or(0.0, f64::from)
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::{FactIcon, quality_icon};
    use crate::views::items::clipboard::game_item::GameItem;

    #[test]
    fn quality_has_the_icon_of_the_currency_for_the_item_class() {
        let icon = |game, class: &str| {
            let text = format!(
                "Item Class: {class}\nRarity: Rare\nGale Loop\nSome Base\n--------\n\
                 Quality: +28% (augmented)\n--------\nItem Level: 80\n"
            );
            quality_icon(game, &GameItem::read(&text, None)?)
        };
        for (game, class, name) in [
            (Game::Poe1, "Wands", "Blacksmith's Whetstone"),
            (Game::Poe1, "Bows", "Blacksmith's Whetstone"),
            (Game::Poe1, "Utility Flasks", "Glassblower's Bauble"),
            (Game::Poe1, "Gloves", "Armourer's Scrap"),
            (Game::Poe2, "Wands", "Arcanist's Etcher"),
            (Game::Poe2, "Staves", "Arcanist's Etcher"),
            (Game::Poe2, "Sceptres", "Arcanist's Etcher"),
            (Game::Poe2, "Quarterstaves", "Blacksmith's Whetstone"),
            (Game::Poe2, "Foci", "Armourer's Scrap"),
        ] {
            assert_eq!(
                icon(game, class),
                Some(FactIcon::Currency(name)),
                "{game} {class}"
            );
        }
        assert_eq!(icon(Game::Poe1, "Rings"), None);
    }
}
