//! The client names of methods, items, and modifiers.

use pob_craft::item::CraftItem;
use pob_craft::method::{Cost, Method};
use pob_craft::pool::AffixId;
use pob_craft::{poe1, poe2};

use super::CraftingGame;
use crate::views::items::crafting::affixes::without_numbers;

/// `CurrencyItems.Action` of the Vaal Orb.
const CORRUPT: &str = "corrupt_item";

impl CraftingGame {
    /// The id of the base of `item` in the prices. The name when the data has no id.
    pub(super) fn price_id(&self, item: &CraftItem) -> String {
        let base = self.engine().base(item.base).map(|base| &base.def);
        let base_id = base.and_then(|base| base.base_id.clone());
        base_id.unwrap_or_else(|| self.base_name(item).to_owned())
    }

    /// The name of the item with the client id `base_id`. The id when the data has no name.
    #[must_use]
    pub fn item_name<'a>(&'a self, base_id: &'a str) -> &'a str {
        if let Some(name) = self.item_names().get(base_id) {
            return name;
        }
        let bases = &self.game_data().data.bases;
        bases
            .iter()
            .find(|base| base.base_id.as_deref() == Some(base_id))
            .map_or(base_id, |base| &base.name)
    }

    /// The name of `method`, or `None` when the game data does not have it.
    #[must_use]
    pub fn method_name(&self, method: &Method) -> Option<String> {
        match method {
            Method::Poe1(method) => self.poe1_name(method),
            Method::Poe2(method) => self.poe2_name(method),
        }
    }

    /// The name of the currency `id`. The engine has only one outcome of a Vaal Orb, so the name
    /// says which one.
    fn currency_name(&self, id: &str, outcome: &str) -> Option<String> {
        let name = self.item_names().get(id)?;
        let currencies = &self.engine().data().currencies;
        let corrupts = currencies
            .iter()
            .any(|def| def.base_id == id && def.action == CORRUPT);
        Some(if corrupts {
            format!("{name}: {outcome}")
        } else {
            name.clone()
        })
    }

    fn poe1_name(&self, method: &poe1::Method) -> Option<String> {
        let data = self.engine().data();
        let known = |id: &str| self.item_names().get(id).cloned();
        match method {
            poe1::Method::Currency(id) => self.currency_name(id, "implicit outcome"),
            poe1::Method::Essence(id) => known(id),
            poe1::Method::Awakener(influence) => {
                let orb = self.engine().cost(&Method::Poe1(method.clone()));
                let name = known(&orb.first()?.base_id)?;
                Some(format!("{name} ({})", influence.name()))
            }
            poe1::Method::Fossils { resonator, fossils } => {
                known(resonator)?;
                let names: Vec<String> =
                    fossils.iter().map(|id| known(id)).collect::<Option<_>>()?;
                Some(names.join(" + "))
            }
            poe1::Method::Harvest(id) => {
                let def = data.harvest.iter().find(|def| def.id == *id)?;
                Some(def.description.clone())
            }
            poe1::Method::Bench(_) => Some(self.affix_text(method.bench_affix(self.engine())?)),
            poe1::Method::RemoveCrafted => Some("Remove Crafted Modifiers".to_owned()),
            poe1::Method::Unveil => Some("Unveil".to_owned()),
        }
    }

    fn poe2_name(&self, method: &poe2::Method) -> Option<String> {
        let omens = method.omens().iter();
        std::iter::once(self.currency_name(method.base_id(), "enchantment outcome"))
            .chain(omens.map(|id| self.item_names().get(id).cloned()))
            .collect::<Option<Vec<_>>>()
            .map(|names| names.join(" + "))
    }

    /// The items that one use of `method` costs: `4x Orb of Alteration, 1x Chaos Orb`. Empty when
    /// it costs nothing.
    #[must_use]
    pub fn cost_text(&self, cost: &[Cost]) -> String {
        let items: Vec<String> = cost
            .iter()
            .map(|line| format!("{}x {}", line.count, self.item_name(&line.base_id)))
            .collect();
        items.join(", ")
    }

    /// The lines of a modifier with the ranges of its values.
    #[must_use]
    pub fn affix_lines(&self, affix: AffixId) -> &[String] {
        &self.affix_def(affix).lines
    }

    /// The lines of a modifier in one text.
    #[must_use]
    pub fn affix_text(&self, affix: AffixId) -> String {
        self.affix_lines(affix).join(", ")
    }

    /// The text of all tiers of a modifier: its lines with `#` in place of each number.
    #[must_use]
    pub fn tier_group_text(&self, affix: AffixId) -> String {
        without_numbers(&self.affix_text(affix))
    }

    /// The name of the base of `item`.
    #[must_use]
    pub fn base_name(&self, item: &CraftItem) -> &str {
        self.engine()
            .base(item.base)
            .map_or("", |base| &base.def.name)
    }
}
