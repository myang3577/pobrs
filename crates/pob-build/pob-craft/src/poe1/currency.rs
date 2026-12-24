//! Currency items, by their client action.

use pob_data_gen::crafting::CurrencyDef;
use pob_data_gen::game_data::{AffixSource, AffixType};

use super::protection::Protection;
use super::subject::Subject;
use super::{implicits, influence};
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::method::{MethodGroup, NotUsable};
use crate::pool::{PoolRule, Slot};
use crate::sampler::unrevealed_slot;
use crate::step::{ModFilter, RollCount, Step};

/// Embers of The Searing Exarch. The number after it is the strength.
const EMBER: &str = "add_cleansing_fire_implicit_";
/// Ichors of The Eater of Worlds. The number after it is the strength.
const ICHOR: &str = "add_great_tangle_implicit_";

/// "Fracture a random modifier on a rare item with at least 4 modifiers".
const MIN_MODS_TO_FRACTURE: usize = 4;

/// `ClientStrings`, `TutorialPanelVeiledItemsContent1`: "When unveiling the modifier, you'll be
/// presented with three different options".
const UNVEIL_OPTIONS: u8 = 3;

/// The group of the currencies with a client action, or `None` when the action is not supported.
pub(super) fn group(action: &str) -> Option<MethodGroup> {
    Some(match action {
        "transmute_to_magic"
        | "reroll_magic"
        | "add_mod_to_magic"
        | "upgrade_magic_to_rare"
        | "transmute_to_rare"
        | "transmute_to_rare_with_sockets"
        | "reroll"
        | "add_mod_to_rare"
        | "remove_random_mod"
        | "convert_to_normal"
        | "fracture_random_mod" => MethodGroup::Currency,
        "add_influence_mod_to_rare" | "upgrade_influence_mod" => MethodGroup::Influence,
        "reroll_rare_eldritch" | "add_mod_to_rare_eldritch" | "remove_random_mod_eldritch" => {
            MethodGroup::Eldritch
        }
        "reroll_rare_veiled" | "replace_rare_mod_veiled" => MethodGroup::Hidden,
        "corrupt_item" | "add_mod_and_corrupt_rare_abyss_jewel" => MethodGroup::Corruption,
        _ if action.starts_with(EMBER) || action.starts_with(ICHOR) => MethodGroup::Eldritch,
        _ => return None,
    })
}

/// The steps of one currency item.
pub(super) fn steps(subject: &Subject<'_>, def: &CurrencyDef) -> Result<Vec<Step>, NotUsable> {
    let action = def.action.as_str();
    for (prefix, kind) in [(EMBER, AffixType::Exarch), (ICHOR, AffixType::Eater)] {
        if let Some(strength) = action.strip_prefix(prefix) {
            let strength = strength.parse().map_err(|_| NotUsable::Unknown)?;
            return implicits::eldritch(subject, kind, strength);
        }
    }
    match action {
        "transmute_to_magic" => {
            subject.check(&[Rarity::Normal])?;
            let empty = CraftItem {
                rarity: Rarity::Magic,
                ..subject.item.clone()
            };
            subject.check_rolls(&empty, &subject.rule())?;
            Ok(magic(subject, None, subject.rule()))
        }
        "reroll_magic" => {
            subject.check(&[Rarity::Magic])?;
            let protection = Protection::of(subject);
            Ok(magic(
                subject,
                protection.removable()?,
                protection.rule(subject),
            ))
        }
        "add_mod_to_magic" => add(subject, Rarity::Magic, None),
        "upgrade_magic_to_rare" => regal(subject),
        // The Orb of Binding also sets sockets, which are not a part of the item here.
        "transmute_to_rare" | "transmute_to_rare_with_sockets" => {
            subject.check_can_be_rare()?;
            subject.check(&[Rarity::Normal])?;
            Ok(subject.reforge(None, Vec::new(), subject.rule()))
        }
        "reroll" => {
            subject.check(&[Rarity::Rare])?;
            let protection = Protection::of(subject);
            let rule = protection.rule(subject);
            Ok(subject.reforge(protection.removable()?, Vec::new(), rule))
        }
        "add_mod_to_rare" => add(subject, Rarity::Rare, None),
        "remove_random_mod" => {
            subject.check(&[Rarity::Magic, Rarity::Rare])?;
            Ok(vec![remove(subject, Protection::of(subject).removable()?)?])
        }
        "convert_to_normal" => scour(subject),
        "fracture_random_mod" => fracture(subject),
        "add_influence_mod_to_rare" => influence::exalted(subject, def),
        "upgrade_influence_mod" => influence::dominance(subject),
        "reroll_rare_eldritch" => eldritch_reroll(subject),
        "add_mod_to_rare_eldritch" => {
            check_eldritch_base(subject)?;
            subject.check(&[Rarity::Rare])?;
            add(
                subject,
                Rarity::Rare,
                Some(implicits::dominant_side(subject)?),
            )
        }
        "remove_random_mod_eldritch" => {
            check_eldritch_base(subject)?;
            subject.check(&[Rarity::Magic, Rarity::Rare])?;
            let side = implicits::dominant_side(subject)?;
            let filter = Protection::of(subject).removable_on(side)?;
            Ok(vec![remove(subject, filter)?])
        }
        "reroll_rare_veiled" => veiled_reroll(subject),
        "replace_rare_mod_veiled" => veiled_replace(subject),
        "corrupt_item" => implicits::corrupt(subject),
        "add_mod_and_corrupt_rare_abyss_jewel" => corrupt_abyss_jewel(subject),
        _ => Err(NotUsable::Unknown),
    }
}

fn roll_one(rule: PoolRule) -> Step {
    Step::Roll {
        count: RollCount::Add(1),
        rule,
    }
}

/// Makes a magic item with new modifiers.
fn magic(subject: &Subject<'_>, removes: Option<ModFilter>, rule: PoolRule) -> Vec<Step> {
    removes
        .map(Step::Clear)
        .into_iter()
        .chain([
            Step::SetRarity(Rarity::Magic),
            Step::Roll {
                count: RollCount::Total(subject.assumptions.magic_mods.clone()),
                rule,
            },
        ])
        .collect()
}

/// Adds one modifier to an item of `rarity`.
fn add(subject: &Subject<'_>, rarity: Rarity, slot: Option<Slot>) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[rarity])?;
    let rule = PoolRule {
        slot,
        ..Protection::of(subject).rule(subject)
    };
    subject.check_rolls(subject.item, &rule)?;
    Ok(vec![roll_one(rule)])
}

fn regal(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    subject.check_can_be_rare()?;
    subject.check(&[Rarity::Magic])?;
    Ok(vec![
        Step::SetRarity(Rarity::Rare),
        roll_one(Protection::of(subject).rule(subject)),
    ])
}

/// Removes one modifier that matches `filter`.
fn remove(subject: &Subject<'_>, filter: Option<ModFilter>) -> Result<Step, NotUsable> {
    let filter = filter.ok_or(NotUsable::NothingToChange)?;
    if filter.positions(subject.crafting, subject.item).is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    Ok(Step::Remove {
        count: 1,
        filter,
        lowest_level: false,
    })
}

/// Removes the modifiers. The item gets the lowest rarity that holds those that stay.
fn scour(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    let filter = Protection::of(subject)
        .removable()?
        .ok_or(NotUsable::NothingToChange)?;
    let left = subject.rare_without(Some(&filter));
    let rarity = lowest_rarity(subject, &left);
    if left.mods.len() == subject.item.mods.len() && rarity == subject.item.rarity {
        return Err(NotUsable::NothingToChange);
    }
    Ok(vec![Step::Clear(filter), Step::SetRarity(rarity)])
}

fn lowest_rarity(subject: &Subject<'_>, item: &CraftItem) -> Rarity {
    let holds = |rarity: &Rarity| {
        subject.crafting.is_valid(&CraftItem {
            rarity: *rarity,
            ..item.clone()
        })
    };
    [Rarity::Normal, Rarity::Magic]
        .into_iter()
        .find(holds)
        .unwrap_or(Rarity::Rare)
}

fn fracture(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Rare])?;
    influence::check_can_fracture(subject)?;
    if unrevealed_slot(subject.item).is_some() {
        return Err(NotUsable::Unrevealed);
    }
    if subject.item.mods.len() < MIN_MODS_TO_FRACTURE {
        return Err(NotUsable::NothingToChange);
    }
    Ok(vec![Step::Fracture(ModFilter::default())])
}

fn check_eldritch_base(subject: &Subject<'_>) -> Result<(), NotUsable> {
    subject
        .implicit_pool(AffixSource::Eldritch, AffixType::Exarch, |_| true)
        .map(|_| ())
}

/// Rolls the modifiers of the dominant side again. The new total has the chances of a new rare
/// item, which always leaves at least one modifier for the side.
fn eldritch_reroll(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    check_eldritch_base(subject)?;
    subject.check(&[Rarity::Rare])?;
    let side = implicits::dominant_side(subject)?;
    let protection = Protection::of(subject);
    let rule = PoolRule {
        slot: Some(side),
        ..protection.rule(subject)
    };
    let removes = protection.removable_on(side)?;
    subject.check_rolls(&subject.rare_without(removes.as_ref()), &rule)?;
    Ok(subject.reforge(removes, Vec::new(), rule))
}

/// Checks that the base can have veiled modifiers and that the item has none.
fn check_veiled(subject: &Subject<'_>) -> Result<(), NotUsable> {
    let veiled = PoolRule::of(&[AffixSource::Veiled]);
    let pool = subject.crafting.build_pool(subject.item, &veiled);
    if pool.entries().next().is_none() {
        return Err(NotUsable::ItemClass);
    }
    subject.check(&[Rarity::Rare])?;
    // `ClientStrings`, `ItemErrorHasVeiledMod`: "This item already has a veiled Mod."
    if unrevealed_slot(subject.item).is_some() {
        return Err(NotUsable::Unrevealed);
    }
    Ok(())
}

fn veiled_reroll(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    check_veiled(subject)?;
    let protection = Protection::of(subject);
    let removes = protection.removable()?;
    let left = subject.rare_without(removes.as_ref());
    if subject.crafting.open_sides(&left, None).is_empty() {
        return Err(NotUsable::NoOpenSlot);
    }
    let veiled = Step::AddUnrevealed {
        count: RollCount::Add(1),
        slot: None,
    };
    Ok(subject.reforge(removes, vec![veiled], protection.rule(subject)))
}

fn veiled_replace(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    check_veiled(subject)?;
    let removes = remove(subject, Protection::of(subject).removable()?)?;
    Ok(vec![
        removes,
        Step::AddUnrevealed {
            count: RollCount::Add(1),
            slot: None,
        },
    ])
}

/// Reveals the veiled modifier.
pub(super) fn unveil(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    let slot = unrevealed_slot(subject.item).ok_or(NotUsable::NothingToReveal)?;
    let rule = PoolRule {
        slot: Some(slot),
        ..PoolRule::of(&[AffixSource::Veiled])
    };
    // The veiled modifier holds the slot that the revealed one takes.
    let mut open = subject.item.clone();
    open.mods
        .retain(|item_mod| !matches!(item_mod, ItemMod::Unrevealed { .. }));
    subject.check_rolls(&open, &rule)?;
    Ok(vec![Step::Reveal {
        guaranteed: Vec::new(),
        rerolls: 0,
        options: UNVEIL_OPTIONS,
        rule,
        kind: ModKind::Rolled,
    }])
}

/// Adds a modifier and corrupts the jewel, "even if it is already at maximum Modifier count": a
/// corrupted abyss jewel has room for more modifiers.
fn corrupt_abyss_jewel(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    if subject.base.def.sub_type.as_deref() != Some("Abyss") {
        return Err(NotUsable::ItemClass);
    }
    subject.check(&[Rarity::Rare])?;
    let rule = Protection::of(subject).rule(subject);
    let mut corrupted = subject.item.clone();
    corrupted.corrupted = true;
    subject.check_rolls(&corrupted, &rule)?;
    Ok(vec![Step::Corrupt, roll_one(rule)])
}
