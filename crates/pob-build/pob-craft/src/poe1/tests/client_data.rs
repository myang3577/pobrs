//! The committed client data: every method works on some base, or the test names the reason.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use pob_core::Game;
use pob_data_gen::crafting::{CraftingData, HarvestAction};
use pob_data_gen::game_data::AffixSource;
use pob_fixtures::{shipped_bundle, workspace_data_dir};

use super::fixtures::TestResult;
use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::method::{NotUsable, Rules};
use crate::poe1::subject::Subject;
use crate::poe1::{Method, influence};
use crate::pool::{AffixId, PoolRule, Slot};
use crate::sampler::Sampler;
use crate::step::{RollCount, Step};

/// Methods that no item can take, because the client does not hold their chances.
const WITHOUT_CHANCES: [&str; 3] = [
    "Randomise the Influence types on an Influenced Normal, Magic or Rare Item, as well as \
     reforging the item with new random modifiers",
    "Sanctified Fossil",
    "Tangled Fossil",
];

/// Conversions of groups that the client does not have for the other element.
const WITHOUT_COUNTERPART: [(&str, &str); 4] = [
    ("ChangeColdToFireDamage", "ColdDamageAvoidance"),
    (
        "ChangeColdToLightningDamage",
        "ColdDamageOverTimeMultiplier",
    ),
    (
        "ChangeFireToLightningDamage",
        "FireDamageOverTimeMultiplier",
    ),
    ("ChangeLightningToFireDamage", "LightningDamageAvoidance"),
];

pub(super) fn crafting() -> Result<&'static Crafting, String> {
    static CRAFTING: OnceLock<Result<Crafting, String>> = OnceLock::new();
    CRAFTING
        .get_or_init(|| {
            let bundle = shipped_bundle(Game::Poe1)?;
            let data = CraftingData::from_data_dir(&workspace_data_dir(), Game::Poe1)?;
            Crafting::new(
                data,
                &bundle.bases,
                &bundle.item_types,
                &bundle.item_affixes,
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The first base of each item type and sub type.
fn bases() -> Result<Vec<u32>, String> {
    let mut seen = BTreeSet::new();
    Ok((0_u32..)
        .zip(&shipped_bundle(Game::Poe1)?.bases)
        .filter(|(_, base)| seen.insert((&base.item_type, &base.sub_type)))
        .map(|(index, _)| index)
        .collect())
}

fn known(crafting: &Crafting, affix: AffixId, kind: ModKind) -> Option<ItemMod> {
    let slot = crafting.affix(affix).slot()?;
    Some(ItemMod::Known {
        affix,
        slot,
        kind,
        fractured: false,
    })
}

/// Items of `base` in the states that the methods need.
fn items(crafting: &Crafting, sampler: &mut Sampler<'_>, base: u32) -> Vec<CraftItem> {
    let of = |rarity| CraftItem {
        rarity,
        ..CraftItem::new(base, 100)
    };
    let source = match crafting.base(base).map(|base| base.def.item_type.as_str()) {
        Some("Jewel") => AffixSource::Jewel,
        _ => AffixSource::Explicit,
    };
    let mut roll = |mut item: CraftItem, count, rule| {
        let count = RollCount::Add(count);
        sampler.apply(&mut item, &[Step::Roll { count, rule }], &|_, _| 0);
        item
    };
    let rolled = roll(of(Rarity::Rare), 4, PoolRule::of(&[source]));
    let mut shaper = of(Rarity::Rare);
    shaper.add_influence(Influence::Shaper);
    let rule = PoolRule {
        weight_from: crafting.influence_tag_ids(base, Influence::Shaper).to_vec(),
        ..PoolRule::of(&[source])
    };
    let shaper = roll(shaper, 2, rule);
    let mut elder = of(Rarity::Rare);
    elder.add_influence(Influence::Elder);
    let mut crafted = of(Rarity::Rare);
    let bench = crafting.affixes_of(AffixSource::Master).first();
    crafted
        .mods
        .extend(bench.and_then(|&affix| known(crafting, affix, ModKind::Crafted)));
    let mut veiled = of(Rarity::Rare);
    veiled.mods.push(ItemMod::Unrevealed { slot: Slot::Suffix });
    let mut eldritch = rolled.clone();
    eldritch
        .implicits
        .extend(crafting.affixes_of(AffixSource::Eldritch).first());
    vec![
        of(Rarity::Normal),
        of(Rarity::Magic),
        of(Rarity::Rare),
        rolled,
        shaper,
        elder,
        crafted,
        veiled,
        eldritch,
    ]
}

/// The modifiers that a base with every influence can roll, each alone on a rare item.
fn single_mods(crafting: &Crafting, base: u32) -> Result<Vec<CraftItem>, String> {
    let mut item = CraftItem {
        rarity: Rarity::Rare,
        ..CraftItem::new(base, 100)
    };
    for influence in Influence::ALL {
        item.add_influence(influence);
    }
    let assumptions = crafting.equal_assumptions();
    let rule = Subject::new(crafting, &item, &assumptions)
        .map_err(|reason| reason.to_string())?
        .rule();
    Ok(crafting
        .build_pool(&item, &rule)
        .entries()
        .filter_map(|entry| known(crafting, entry.affix, ModKind::Rolled))
        .map(|item_mod| CraftItem {
            mods: vec![item_mod],
            ..item.clone()
        })
        .collect())
}

#[test]
fn every_method_works_on_some_base() -> TestResult {
    let crafting = crafting()?;
    let mut sampler = Sampler::new(crafting, 1);
    let mut usable: BTreeMap<String, bool> = BTreeMap::new();
    let mut without_chances = BTreeSet::new();
    let assumptions = crafting.equal_assumptions();
    for base in bases()? {
        let items = items(crafting, &mut sampler, base);
        for info in crafting.methods(&CraftItem::new(base, 100)) {
            let usable = usable.entry(info.name.clone()).or_default();
            if info.blocked == Some(NotUsable::UnknownChances) {
                without_chances.insert(info.name);
            }
            *usable = *usable
                || items
                    .iter()
                    .any(|item| crafting.steps(item, &info.method, &assumptions).is_ok());
        }
    }
    let data = crafting.data();
    let defined = data.essences.len() + data.fossils.len() + data.harvest.len() + data.bench.len();
    assert!(usable.len() > defined, "only {} methods", usable.len());
    usable.retain(|_, usable| !*usable);
    assert!(usable.keys().eq(&WITHOUT_CHANCES), "{usable:?}");
    assert!(without_chances.iter().eq(&WITHOUT_CHANCES));
    Ok(())
}

#[test]
fn every_conversion_has_a_result_on_some_base() -> TestResult {
    let crafting = crafting()?;
    let assumptions = crafting.equal_assumptions();
    let mut converts: BTreeMap<(&str, &str), bool> = BTreeMap::new();
    for base in bases()? {
        for item in single_mods(crafting, base)? {
            for def in &crafting.data().harvest {
                let HarvestAction::ConvertTag { groups, .. } = &def.action else {
                    continue;
                };
                let own = item
                    .affixes()
                    .map(|own| crafting.group_name(crafting.affix(own).group))
                    .find(|own| groups.iter().any(|group| group == own));
                let Some(own) = own else {
                    continue;
                };
                let craft = Method::Harvest(def.id.clone());
                let works = craft.steps(crafting, &item, &assumptions).is_ok();
                *converts.entry((&def.id, own)).or_default() |= works;
            }
        }
    }
    assert!(converts.len() > 200, "only {} conversions", converts.len());
    converts.retain(|_, works| !*works);
    assert!(converts.keys().eq(&WITHOUT_COUNTERPART), "{converts:?}");
    Ok(())
}

/// The influence modifiers of `item`, and whether the Orb of Dominance can upgrade each.
fn upgrades<'a>(crafting: &'a Crafting, item: &CraftItem) -> Result<Vec<(&'a str, bool)>, String> {
    let assumptions = crafting.equal_assumptions();
    let subject =
        Subject::new(crafting, item, &assumptions).map_err(|reason| reason.to_string())?;
    let tags = influence::own_tags(&subject);
    Ok(item
        .affixes()
        .filter(|&own| influence::is_of(crafting.affix(own), &tags))
        .map(|own| {
            let upgrade = influence::upgrade(&subject, own, &tags);
            (crafting.affix(own).id.as_str(), upgrade.is_some())
        })
        .collect())
}

#[test]
fn every_influence_modifier_of_armour_has_an_upgrade() -> TestResult {
    let crafting = crafting()?;
    let mut found = BTreeMap::new();
    for index in bases()? {
        let item_type = crafting.base(index).map(|base| base.def.item_type.as_str());
        if !matches!(
            item_type,
            Some("Body Armour" | "Boots" | "Gloves" | "Helmet")
        ) {
            continue;
        }
        for item in single_mods(crafting, index)? {
            found.extend(upgrades(crafting, &item)?);
        }
    }
    assert!(found.len() > 300, "only {} modifiers", found.len());
    found.retain(|_, upgrade| !*upgrade);
    // The client has no elevated modifier for it.
    let without = ["MaximumEnergyShieldLeechRateSuffixInfluence1"];
    assert!(found.keys().eq(&without), "{found:?}");
    Ok(())
}
