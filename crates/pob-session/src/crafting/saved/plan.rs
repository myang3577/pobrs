//! Plans with client ids.
//!
//! The engine numbers bases, modifiers, and tags by their positions in the game data, which change
//! with each client patch. A saved plan names every position that it uses, and it gets the new
//! positions when it loads.

use std::collections::BTreeMap;

use pob_craft::method::Method;
use pob_craft::plan::{Condition, CraftPlan, PlanStep};
use pob_craft::pool::{AffixId, TagId};
use pob_craft::target::Target;
use pob_craft::{item::ItemMod, poe1};
use pob_data_gen::crafting::mod_id;
use pob_data_gen::game_data::AffixSource;
use serde::{Deserialize, Serialize};

use crate::crafting::CraftingGame;

/// A plan in the settings file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPlan {
    /// The name that the user gave it.
    pub name: String,
    plan: CraftPlan,
    base: BaseKey,
    affixes: BTreeMap<AffixId, AffixKey>,
    tags: BTreeMap<TagId, String>,
}

/// Two bases can share the client id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BaseKey {
    base_id: Option<String>,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AffixKey {
    source: AffixSource,
    /// `ItemAffixDef::id`, or `Mods.Id` for a bench modifier, whose affix id is a number.
    id: String,
    /// Its lines, to name it when the game data no longer has it.
    text: String,
}

/// A saved plan with the positions of the loaded game data.
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredPlan {
    /// The plan. Its conditions and items do not have the modifiers that are gone. A wanted group
    /// without a modifier stays, and no item meets it.
    pub plan: CraftPlan,
    /// The modifiers, tags, and methods that the game data no longer has. The page must show them.
    /// The steps with such methods stay, and the simulation skips them.
    pub gone: Vec<String>,
}

/// The game data no longer has the base of a saved plan, so it cannot run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("The game data no longer has the base {0}")]
pub struct MissingBase(pub String);

/// The `Mods.Id` of the bench modifier with the affix id `affix_id`.
fn bench_mod_id<'a>(game: &'a CraftingGame, affix_id: &str) -> Option<&'a str> {
    let bench = &game.engine().data().bench;
    let def = bench.iter().find(|def| def.affix_id == affix_id)?;
    Some(&def.mod_id)
}

fn bench_affix_id<'a>(game: &'a CraftingGame, mod_id: &str) -> Option<&'a str> {
    let bench = &game.engine().data().bench;
    let def = bench.iter().find(|def| def.mod_id == mod_id)?;
    Some(&def.affix_id)
}

impl AffixKey {
    fn of(game: &CraftingGame, affix: AffixId) -> Self {
        let def = game.engine().affix(affix);
        let bench = match def.source {
            AffixSource::Master => bench_mod_id(game, &def.id),
            _ => None,
        };
        Self {
            source: def.source,
            id: bench.unwrap_or(&def.id).to_owned(),
            text: game.affix_text(affix),
        }
    }

    fn find(&self, game: &CraftingGame) -> Option<AffixId> {
        let id = match self.source {
            AffixSource::Master => bench_affix_id(game, &self.id)?,
            _ => &self.id,
        };
        let engine = game.engine();
        engine
            .affixes_with_mod_id(mod_id(id))
            .iter()
            .copied()
            .find(|&affix| {
                let def = engine.affix(affix);
                def.source == self.source && def.id == id
            })
    }
}

/// Replaces each modifier of the plan with `find`, and removes those without a result.
fn map_affixes(plan: &mut CraftPlan, find: &mut dyn FnMut(AffixId) -> Option<AffixId>) {
    plan.start.mods.retain_mut(|item_mod| match item_mod {
        ItemMod::Known { affix, .. } => replace(affix, find),
        ItemMod::Unrevealed { .. } => true,
    });
    plan.start
        .implicits
        .retain_mut(|affix| replace(affix, find));
    map_condition(&mut plan.goal, find);
    for step in &mut plan.steps {
        for condition in step
            .repeat_until
            .iter_mut()
            .chain(step.branches.iter_mut().map(|branch| &mut branch.when))
        {
            map_condition(condition, find);
        }
    }
}

fn replace(affix: &mut AffixId, find: &mut dyn FnMut(AffixId) -> Option<AffixId>) -> bool {
    find(*affix).is_some_and(|new| {
        *affix = new;
        true
    })
}

fn map_condition(condition: &mut Condition, find: &mut dyn FnMut(AffixId) -> Option<AffixId>) {
    match condition {
        Condition::Has(Target {
            required, blocked, ..
        }) => {
            for group in required {
                group.0.retain_mut(|affix| replace(affix, find));
            }
            blocked.retain_mut(|affix| replace(affix, find));
        }
        Condition::All(parts) | Condition::Any(parts) => {
            for part in parts {
                map_condition(part, find);
            }
        }
        Condition::Not(part) => map_condition(part, find),
        Condition::Rarity(_)
        | Condition::OpenPrefixes(..)
        | Condition::OpenSuffixes(..)
        | Condition::Mods(..) => {}
    }
}

/// Replaces the id of the bench option of `step` with `find`.
fn map_bench(step: &mut PlanStep, find: impl Fn(&str) -> Option<String>) {
    if let Method::Poe1(poe1::Method::Bench(id)) = &mut step.method
        && let Some(new) = find(id)
    {
        *id = new;
    }
}

impl SavedPlan {
    /// `plan` with the client ids of all that it uses.
    ///
    /// # Panics
    ///
    /// Panics when `plan` is not for the game data of `game` ([`CraftPlan::check`]).
    #[must_use]
    pub fn new(game: &CraftingGame, name: String, mut plan: CraftPlan) -> Self {
        let engine = game.engine();
        let base = engine.base(plan.start.base).map(|base| &base.def);
        let mut affixes = BTreeMap::new();
        map_affixes(&mut plan, &mut |affix| {
            affixes.insert(affix, AffixKey::of(game, affix));
            Some(affix)
        });
        for step in &mut plan.steps {
            map_bench(step, |id| bench_mod_id(game, id).map(str::to_owned));
        }
        let tags = plan.start.extra_tags.iter();
        Self {
            name,
            base: BaseKey {
                base_id: base.and_then(|base| base.base_id.clone()),
                name: base.map_or_default(|base| base.name.clone()),
            },
            affixes,
            tags: tags
                .map(|&tag| (tag, engine.tag_name(tag).to_owned()))
                .collect(),
            plan,
        }
    }

    /// The plan with the positions of the game data of `game`.
    ///
    /// # Errors
    ///
    /// Returns an error when the game data no longer has the base.
    pub fn restore(&self, game: &CraftingGame) -> Result<RestoredPlan, MissingBase> {
        let bases = &game.game_data().data.bases;
        let base = bases
            .iter()
            .position(|def| def.base_id == self.base.base_id && def.name == self.base.name)
            .and_then(|index| u32::try_from(index).ok())
            .ok_or_else(|| MissingBase(self.base.name.clone()))?;
        let mut plan = self.plan.clone();
        let mut gone = Vec::new();
        plan.start.base = base;
        let mut report = |text: String| {
            if !gone.contains(&text) {
                gone.push(text);
            }
        };
        plan.start.extra_tags = self
            .tags
            .values()
            .filter_map(|name| {
                let tag = game.engine().tag(name);
                if tag.is_none() {
                    report(name.clone());
                }
                tag
            })
            .collect();
        plan.start.extra_tags.sort_unstable();
        map_affixes(&mut plan, &mut |affix| {
            let key = self.affixes.get(&affix)?;
            let found = key.find(game);
            if found.is_none() {
                report(key.text.clone());
            }
            found
        });
        for (number, step) in (1..).zip(&mut plan.steps) {
            map_bench(step, |id| bench_affix_id(game, id).map(str::to_owned));
            if game.method_name(&step.method).is_none() {
                report(format!("The method of step {number}"));
            }
        }
        Ok(RestoredPlan { plan, gone })
    }
}
