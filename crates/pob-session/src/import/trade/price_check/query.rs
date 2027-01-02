//! The query of a price check for the trade site.

use std::collections::BTreeMap;

use pob_build::trade::TradeStatus;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_trade::{Realm, cheapest_search_body, query_page_url};
use serde_json::{Map, Value, json};

use super::super::matching::StatIndex;
use super::super::similar::{range_value, stat_groups};
use super::category::{CANNON_IMPLICIT, is_trarthan_cannon, uses_base_in_stats};
use super::filter::{FilterKey, FilterTarget};
use super::{PriceCheck, PriceFilter, PriceItemKind, category, facts, mods};
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};

/// The ends of the ID of a transfigured gem, and what the trade site calls each one.
const TRANSFIGURED: [(&str, &str); 3] = [("AltX", "alt_x"), ("AltY", "alt_y"), ("AltZ", "alt_z")];
/// The lethal Valdo map mod left out when the item does not have it.
const VALDO_VOID: &str = "Players who Die in area are sent to the Void";

/// What the search looks for with each choice of filters.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ItemSearch {
    name: Option<Value>,
    base_type: Option<Value>,
    /// The filters that the user does not see.
    fixed: Vec<(FilterKey, &'static str)>,
    /// The trade stats that matching items must not have (`type: "not"`).
    excluded_stats: Vec<String>,
}

impl ItemSearch {
    /// The search of items of the kind of `item`.
    pub(super) fn new(
        game: Game,
        kind: PriceItemKind,
        item: &GameItem,
        index: &StatIndex,
        data: Option<&GameDataBundle>,
    ) -> Self {
        let mut search = Self {
            base_type: Some(base_type(game, kind, item, data)),
            ..Self::default()
        };
        if kind == PriceItemKind::Beast {
            return search;
        }
        if item.rarity == GameItemRarity::Unique {
            match &item.title {
                Some(title) => search.set_unique(game, item, title),
                // The data does not have a unique item with this base.
                None => search.fix("type_filters", "rarity", "unique"),
            }
        } else if !matches!(item.rarity, GameItemRarity::Gem | GameItemRarity::Other)
            && kind != PriceItemKind::Named
        {
            search.set_non_unique(game, kind, item, index);
        }
        if game == Game::Poe1 {
            search.fix_variant(kind, item, index);
        }
        search
    }

    fn set_non_unique(
        &mut self,
        game: Game,
        kind: PriceItemKind,
        item: &GameItem,
        index: &StatIndex,
    ) {
        if kind != PriceItemKind::Viscera {
            self.fix("type_filters", "rarity", rarity(game, kind, item));
            if !item.facts.has(GameItemState::Mirrored) {
                self.fix("misc_filters", "mirrored", "false");
            }
        }
        self.leave_out_worse_bases(game, kind, item);
        let category = category(game, item);
        if let Some(category) = category {
            self.fix("type_filters", "category", category);
            if kind != PriceItemKind::Base && !uses_base_in_stats(game, item, category) {
                self.base_type = None;
            }
        }
        if game == Game::Poe2
            && kind == PriceItemKind::Gear
            && category == Some("weapon.crossbow")
            && !is_trarthan_cannon(game, item)
        {
            self.exclude_stat(index, &["implicit"], CANNON_IMPLICIT);
        }
    }

    fn exclude_stat(&mut self, index: &StatIndex, types: &[&str], line: &str) {
        if let Some(stat) = index.find(types, line)
            && let Some(id) = stat.ids.into_iter().next()
        {
            self.excluded_stats.push(id);
        }
    }

    /// Leaves out the items that are a worse crafting base than `item`: a base with a bad
    /// fractured mod costs less than one without, and a split base or blueprint cannot be split.
    fn leave_out_worse_bases(&mut self, game: Game, kind: PriceItemKind, item: &GameItem) {
        let has_known_mods =
            item.rarity != GameItemRarity::Normal && !item.facts.has(GameItemState::Unidentified);
        if kind == PriceItemKind::Base
            && has_known_mods
            && !item.facts.has(GameItemState::Fractured)
        {
            self.fix("misc_filters", "fractured_item", "false");
        }
        let can_be_split = kind == PriceItemKind::Base || item.class == "Blueprints";
        if game == Game::Poe1 && can_be_split && can_split(item) {
            self.fix("misc_filters", "split", "false");
        }
    }

    /// Leaves out the gems and the maps of `PoE` 1 that have the type of `item` but are different.
    fn fix_variant(&mut self, kind: PriceItemKind, item: &GameItem, index: &StatIndex) {
        match kind {
            // The corruption can add a support gem to a gem.
            PriceItemKind::Gem if item.facts.has(GameItemState::Corrupted) => {
                let is_imbued = has_line(item, "Supported by Level ");
                self.fix("misc_filters", "gem_imbued", yes_or_no(is_imbued));
            }
            PriceItemKind::Map | PriceItemKind::MapBase => {
                let is = |name: &str| yes_or_no(item.base_type.contains(name));
                self.fix("map_filters", "map_blighted", is("Blighted Map"));
                self.fix("map_filters", "map_uberblighted", is("Blight-ravaged Map"));
                let is_valdo = item
                    .property("Reward")
                    .is_some_and(|reward| reward.starts_with("Foil "));
                if kind == PriceItemKind::Map && is_valdo && !has_line(item, VALDO_VOID) {
                    self.exclude_stat(index, &["explicit"], VALDO_VOID);
                }
            }
            _ => {}
        }
    }

    fn set_unique(&mut self, game: Game, item: &GameItem, title: &str) {
        let name = title.strip_prefix("Foulborn ");
        if game == Game::Poe1 {
            self.fix("misc_filters", "foulborn_item", yes_or_no(name.is_some()));
            let is_vestigial = has_line(item, "Vestigial ");
            self.fix("misc_filters", "vestigial", yes_or_no(is_vestigial));
        }
        let name = name.unwrap_or(title);
        let is_tiered_map =
            game == Game::Poe1 && item.class == "Maps" && is_map_with_tier(&item.base_type);
        self.name = Some(if is_tiered_map {
            variant(name, "map")
        } else {
            json!(name)
        });
    }

    fn fix(&mut self, group: &'static str, key: &'static str, option: &'static str) {
        self.fixed.push((FilterKey(group, key), option));
    }
}

/// The rarity of the items that a player can buy in place of `item`, which is not unique.
fn rarity(game: Game, kind: PriceItemKind, item: &GameItem) -> &'static str {
    let is_jewel = matches!(category(game, item), Some("jewel" | "jewel.abyss"));
    match (game, item.rarity) {
        // A player cannot make a normal item from another item in `PoE` 2.
        (Game::Poe2, GameItemRarity::Normal) if kind == PriceItemKind::Base => "normal",
        // The Adorned improves only magic jewels.
        (_, GameItemRarity::Magic) if is_jewel && kind == PriceItemKind::Gear => "magic",
        _ => "nonunique",
    }
}

/// Whether a `PoE` 1 item can still be split by a beastcraft.
fn can_split(item: &GameItem) -> bool {
    mods::can_craft(item)
        && !item.facts.has(GameItemState::Split)
        && !item.facts.has(GameItemState::Fractured)
        && !item.facts.has(GameItemState::Synthesised)
        && !facts::has_influence(item)
}

/// Whether a line of the text of `item` starts with `start`.
fn has_line(item: &GameItem, start: &str) -> bool {
    item.text.lines().any(|line| line.starts_with(start))
}

/// The option of a filter of the trade site.
const fn yes_or_no(is_yes: bool) -> &'static str {
    if is_yes { "true" } else { "false" }
}

/// A name that the trade site has for more than one item.
fn variant(name: &str, discriminator: &str) -> Value {
    json!({ "option": name, "discriminator": discriminator })
}

/// Whether the trade site has the map `name` as a tier of its item `Map`. Each other map, such as
/// `Vaal Temple Map`, has a type of its own.
fn is_map_with_tier(name: &str) -> bool {
    let map = name.split(" (Tier ").next().unwrap_or(name);
    matches!(map, "Map" | "Blighted Map" | "Blight-ravaged Map")
}

/// The type of `item` for the trade site.
fn base_type(
    game: Game,
    kind: PriceItemKind,
    item: &GameItem,
    data: Option<&GameDataBundle>,
) -> Value {
    match (game, kind) {
        (Game::Poe1, PriceItemKind::Map | PriceItemKind::MapBase | PriceItemKind::Unique)
            if item.class == "Maps" && is_map_with_tier(&item.base_type) =>
        {
            variant("Map", "map")
        }
        (Game::Poe1, PriceItemKind::Gem) => data
            .and_then(|data| transfigured_gem(&item.base_type, data))
            .unwrap_or_else(|| json!(item.base_type)),
        // The level of an uncut gem has a filter of its own.
        (_, PriceItemKind::Named) => {
            let name = item.base_type.split(" (Level ").next();
            json!(name.unwrap_or(&item.base_type))
        }
        _ => json!(item.base_type),
    }
}

/// The type of a transfigured gem: the trade site has it as a variant of the normal gem.
fn transfigured_gem(name: &str, data: &GameDataBundle) -> Option<Value> {
    let gem = data.gem_by_name(name)?;
    let (_, discriminator) = TRANSFIGURED.iter().find(|(end, _)| gem.id.ends_with(end))?;
    let normal = data.gem_by_id(&gem.game_id)?;
    Some(variant(&normal.name, discriminator))
}

impl PriceFilter {
    /// The filters of the trade stats of the filter. `None` for a filter of a property.
    fn stat_filters(&self) -> Option<Vec<Value>> {
        match &self.target {
            FilterTarget::Stats { ids, invert } => {
                let value = range_value(self.min, self.max, *invert);
                let filters = ids.iter().map(|id| match &value {
                    Some(value) => json!({ "id": id, "value": value }),
                    None => json!({ "id": id }),
                });
                Some(filters.collect())
            }
            FilterTarget::StatValue { id, value } => {
                Some(vec![json!({ "id": id, "value": value })])
            }
            FilterTarget::Property(_)
            | FilterTarget::ScaledProperty(..)
            | FilterTarget::Choice(..)
            | FilterTarget::BaseType(_)
            | FilterTarget::Duplicates { .. } => None,
        }
    }

    /// The group of stats for a number of duplicates: a stat with three copies has two, because it
    /// has at least two copies and at least three.
    fn duplicates_group(&self) -> Option<Value> {
        let FilterTarget::Duplicates { ids, slots } = &self.target else {
            return None;
        };
        let value = range_value(self.min, self.max, false)?;
        // A maximum needs one more, to see the items that have too many.
        let highest = self.max.map(|max| max + 1.0).or(self.min)?;
        let copies = (2..=*slots).filter(|copies| f64::from(copies - 2) < highest);
        let filters: Vec<Value> = copies
            .flat_map(|copies| {
                let ids = ids.iter();
                ids.map(move |id| json!({ "id": id, "value": { "min": copies } }))
            })
            .collect();
        (!filters.is_empty())
            .then(|| json!({ "type": "count", "value": value, "filters": filters }))
    }

    /// The key and the value of a filter of a property. `None` without a value.
    fn property_filter(&self) -> Option<(FilterKey, Value)> {
        match &self.target {
            FilterTarget::Property(key) => Some((*key, range_value(self.min, self.max, false)?)),
            FilterTarget::ScaledProperty(key, scale) => {
                let scale = |value: f64| (value * scale).round();
                let value = range_value(self.min.map(scale), self.max.map(scale), false)?;
                Some((*key, value))
            }
            FilterTarget::Choice(key, option) => Some((*key, json!({ "option": option.as_ref() }))),
            FilterTarget::Stats { .. }
            | FilterTarget::StatValue { .. }
            | FilterTarget::BaseType(_)
            | FilterTarget::Duplicates { .. } => None,
        }
    }
}

impl PriceCheck {
    /// The query of the trade site for the filters that are on: instant buyout listings only.
    #[must_use]
    pub fn query(&self) -> Value {
        let on = || self.filters.iter().filter(|filter| filter.on);
        let mut stats = stat_groups(on().filter_map(PriceFilter::stat_filters));
        stats.extend(on().filter_map(PriceFilter::duplicates_group));
        if !self.search.excluded_stats.is_empty() {
            let filters: Vec<Value> = self
                .search
                .excluded_stats
                .iter()
                .map(|id| json!({ "id": id }))
                .collect();
            stats.push(json!({ "type": "not", "filters": filters }));
        }
        let mut query = json!({
            "status": { "option": TradeStatus::Securable.id() },
            "stats": stats,
        });
        for (key, value) in [
            ("name", &self.search.name),
            ("type", &self.search.base_type),
        ] {
            if let Some(value) = value {
                query[key] = value.clone();
            }
        }
        for filter in on() {
            if let FilterTarget::BaseType(name) = &filter.target {
                query["type"] = json!(name);
            }
        }
        let fixed = self.search.fixed.iter();
        let fixed = fixed.map(|(key, option)| (*key, json!({ "option": option })));
        let mut groups: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
        for (FilterKey(group, key), value) in
            fixed.chain(on().filter_map(PriceFilter::property_filter))
        {
            groups
                .entry(group)
                .or_default()
                .insert(key.to_owned(), value);
        }
        if !groups.is_empty() {
            let groups = groups.into_iter();
            query["filters"] = groups
                .map(|(group, filters)| (group.to_owned(), json!({ "filters": filters })))
                .collect();
        }
        query
    }

    /// The API body of the search, for `pob_trade::TradeClient::search`. The cheapest listing is
    /// first.
    #[must_use]
    pub fn body(&self) -> Value {
        cheapest_search_body(self.game, &self.query())
    }

    /// The page of the trade site that opens the same search in `league`.
    #[must_use]
    pub fn page_url(&self, league: &str) -> String {
        query_page_url(Realm::of_game(self.game)[0], league, &self.query())
    }
}
