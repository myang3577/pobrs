//! The item that a method changes, with what most methods read from it.

use pob_data_gen::game_data::{AffixSource, AffixType};

use crate::item::{CraftItem, Rarity};
use crate::method::{Assumptions, NotUsable, check_open};
use crate::pool::{Affix, AffixId, ItemTags, PoolRule, TagId, TagSet, spawn_weight};
use crate::step::{ModFilter, RollCount, Step};
use crate::{Base, Crafting};

/// An item before a method.
pub(super) struct Subject<'a> {
    pub(super) crafting: &'a Crafting,
    pub(super) item: &'a CraftItem,
    pub(super) base: &'a Base,
    pub(super) assumptions: &'a Assumptions,
}

/// Tags of an item without regard to elevated modifiers, which no roll adds.
struct PlainTags(TagSet);

impl ItemTags<TagId> for PlainTags {
    fn has(&self, tag: TagId) -> bool {
        self.0.contains(tag)
    }

    fn is_influence_tag(&self, _tag: TagId) -> bool {
        false
    }
}

/// The tables that `base` rolls its modifiers from.
pub(crate) fn sources_of(base: &Base) -> &'static [AffixSource] {
    match (base.def.item_type.as_str(), base.def.sub_type.as_deref()) {
        ("Jewel", Some("Abyss")) => &[AffixSource::AbyssJewel],
        ("Jewel", Some("Charm")) => &[AffixSource::Charm],
        ("Jewel", Some("Cluster")) => &[AffixSource::ClusterJewel],
        ("Jewel", _) => &[AffixSource::Jewel],
        ("Flask", _) => &[AffixSource::Flask],
        ("Graft", _) => &[AffixSource::Graft],
        ("Tincture", _) => &[AffixSource::Tincture],
        _ => &[AffixSource::Explicit],
    }
}

impl<'a> Subject<'a> {
    pub(super) fn new(
        crafting: &'a Crafting,
        item: &'a CraftItem,
        assumptions: &'a Assumptions,
    ) -> Result<Self, NotUsable> {
        Ok(Self {
            crafting,
            item,
            base: crafting.base(item.base).ok_or(NotUsable::Unknown)?,
            assumptions,
        })
    }

    /// The tables that the base rolls its modifiers from.
    pub(super) fn sources(&self) -> &'static [AffixSource] {
        sources_of(self.base)
    }

    /// The rule of a normal roll.
    pub(super) fn rule(&self) -> PoolRule {
        PoolRule::of(self.sources())
    }

    /// Whether the client id of the item class is one of `classes`.
    pub(super) fn has_class(&self, classes: &[String]) -> bool {
        self.base
            .classes
            .iter()
            .any(|class| classes.contains(class))
    }

    /// Checks that the item can change and has one of `rarities`. Flasks and tinctures are never
    /// rare.
    pub(super) fn check(&self, rarities: &[Rarity]) -> Result<(), NotUsable> {
        let never_rare = matches!(self.base.def.item_type.as_str(), "Flask" | "Tincture");
        if never_rare && rarities == [Rarity::Rare] {
            return Err(NotUsable::ItemClass);
        }
        check_open(self.item, rarities)
    }

    /// Checks that a method that makes rare items works on the base.
    pub(super) fn check_can_be_rare(&self) -> Result<(), NotUsable> {
        match self.base.def.item_type.as_str() {
            "Flask" | "Tincture" => Err(NotUsable::ItemClass),
            _ => Ok(()),
        }
    }

    /// The modifier with the client id `id`. The one of the item's own pool comes first, because
    /// other tables repeat it.
    pub(super) fn affix_with_mod_id(&self, id: &str) -> Option<AffixId> {
        let affixes = self.crafting.affixes_with_mod_id(id);
        let source = |id: AffixId| self.crafting.affix(id).source;
        affixes
            .iter()
            .copied()
            .find(|&affix| self.sources().contains(&source(affix)))
            .or_else(|| affixes.first().copied())
    }

    /// The modifiers of `among` that can spawn on the item, with their weights.
    pub(super) fn spawnable(
        &self,
        among: impl IntoIterator<Item = AffixId>,
    ) -> Vec<(AffixId, u32)> {
        let tags = PlainTags(self.crafting.item_tags(self.item));
        let weight = |affix: &Affix| {
            let weights = affix.weights.iter().copied();
            spawn_weight(weights, affix.multipliers.iter().copied(), false, &tags)
        };
        among
            .into_iter()
            .filter_map(|id| Some((id, weight(self.crafting.affix(id))?.0)))
            .collect()
    }

    /// The implicit modifiers of `source` and `kind` that can spawn on the item.
    pub(super) fn implicit_pool(
        &self,
        source: AffixSource,
        kind: AffixType,
        fits: impl Fn(&Affix) -> bool,
    ) -> Result<Vec<(AffixId, u32)>, NotUsable> {
        let of_kind = self
            .crafting
            .affixes_of(source)
            .iter()
            .copied()
            .filter(|&id| {
                let affix = self.crafting.affix(id);
                affix.kind == kind && fits(affix)
            });
        let mut pool = self.spawnable(of_kind);
        if pool.is_empty() {
            return Err(NotUsable::ItemClass);
        }
        pool.retain(|&(id, _)| self.crafting.affix(id).level <= self.item.item_level);
        if pool.is_empty() {
            return Err(NotUsable::ItemLevel);
        }
        Ok(pool)
    }

    /// The rare item that is left after `removes`.
    pub(super) fn rare_without(&self, removes: Option<&ModFilter>) -> CraftItem {
        let mut left = self.item.clone();
        left.rarity = Rarity::Rare;
        if let Some(filter) = removes {
            left.mods
                .retain(|item_mod| !filter.matches(self.crafting, *item_mod));
        }
        left
    }

    /// Checks that one of `affixes` fits on `item`.
    pub(super) fn check_fits(
        &self,
        item: &CraftItem,
        affixes: &[(AffixId, u32)],
    ) -> Result<(), NotUsable> {
        if !self.crafting.open_affixes(item, affixes).is_empty() {
            return Ok(());
        }
        let has_slot = affixes.iter().any(|&(affix, _)| {
            self.crafting
                .affix(affix)
                .slot()
                .is_some_and(|slot| self.crafting.open_slots(item, slot) > 0)
        });
        Err(if has_slot {
            NotUsable::TakenFamily
        } else {
            NotUsable::NoOpenSlot
        })
    }

    /// Checks that `rule` can add a modifier to `item`.
    pub(super) fn check_rolls(&self, item: &CraftItem, rule: &PoolRule) -> Result<(), NotUsable> {
        if self.crafting.open_sides(item, rule.slot).is_empty() {
            return Err(NotUsable::NoOpenSlot);
        }
        let pool = self.crafting.build_pool(item, rule);
        if self.crafting.open_entries(item, &pool).is_empty() {
            return Err(NotUsable::EmptyPool);
        }
        Ok(())
    }

    /// The steps that remove modifiers, make the item rare, do the steps `first`, and fill the item
    /// from the pool of `rule`.
    pub(super) fn reforge(
        &self,
        removes: Option<ModFilter>,
        first: Vec<Step>,
        rule: PoolRule,
    ) -> Vec<Step> {
        removes
            .map(Step::Clear)
            .into_iter()
            .chain([Step::SetRarity(Rarity::Rare)])
            .chain(first)
            .chain([Step::Roll {
                count: RollCount::Total(self.assumptions.rare_mods.clone()),
                rule,
            }])
            .collect()
    }
}
