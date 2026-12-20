//! Gem listings and the gem-derived adjustments made by upstream at load time.

use std::collections::BTreeMap;

use pob_core::Game;

use super::super::gem_list::ExtractedGem;
use super::super::syntax::Table;
use super::truthy;
use crate::game_data::{GemDef, GemListing};

pub(super) fn encode(
    game: Game,
    gems: BTreeMap<String, ExtractedGem>,
    skills: &mut BTreeMap<String, Table>,
) -> Result<Vec<GemDef>, String> {
    let mut variants = BTreeMap::new();
    for (id, source) in gems {
        let mut gem = source.gem;
        let skill = skills
            .get(&gem.granted_effect_id)
            .ok_or_else(|| format!("gem {id} has no skill {}", gem.granted_effect_id))?;
        gem.is_lineage = truthy(skill.get("isLineage"));
        gem.listing = listing(game, skill);
        if gem.name.starts_with("Barbs I") {
            let suffix = match gem.name.as_str() {
                "Barbs II" => "Two",
                "Barbs III" => "Three",
                _ => "",
            };
            gem.additional_granted_effect_ids
                .push(format!("TriggeredBarbsPlayer{suffix}"));
        }
        for effect in &gem.additional_granted_effect_ids {
            if let Some(skill) = skills.get_mut(effect)
                && skill
                    .get("name")
                    .text()
                    .is_ok_and(|name| name == "Command: {0} ")
            {
                skill.set("name", "Command");
            }
        }
        if source.vaal {
            add_transfigured(&gem, skills, &mut variants)?;
        }
        variants.insert(id, gem);
    }
    Ok(variants.into_values().collect())
}

fn add_transfigured(
    gem: &GemDef,
    skills: &BTreeMap<String, Table>,
    variants: &mut BTreeMap<String, GemDef>,
) -> Result<(), String> {
    let secondary = gem
        .secondary_granted_effect_id
        .as_deref()
        .ok_or_else(|| format!("Vaal gem {} has no secondary effect", gem.id))?;
    for suffix in ["AltX", "AltY"] {
        let effect = format!("{secondary}{suffix}");
        if let Some(skill) = skills.get(&effect) {
            let mut variant = gem.clone();
            variant.id = format!("{}{suffix}", gem.id);
            variant.name = format!("Vaal {}", skill.get("baseTypeName").text()?);
            variant.secondary_granted_effect_id = Some(effect);
            variants.insert(variant.id.clone(), variant);
        }
    }
    Ok(())
}

fn listing(game: Game, skill: &Table) -> GemListing {
    let from_source =
        game == Game::Poe2 && (truthy(skill.get("fromItem")) || truthy(skill.get("fromTree")));
    let imbued = truthy(skill.get("imbuedOnly"));
    let legacy = truthy(skill.get("legacy"));
    if truthy(skill.get("hideFromGemList")) || from_source || (imbued && legacy) {
        GemListing::Hidden
    } else if imbued {
        GemListing::Imbued
    } else if legacy {
        GemListing::Legacy
    } else {
        GemListing::Listed
    }
}
