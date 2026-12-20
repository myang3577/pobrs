//! The `PoE` 2 weapon and equipment skills (`character_melee_skills` and
//! `character_skill_display_mods`), with the gem `gameId` of each resolved to its granted effect as
//! upstream `Modules/Data.lua` does.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::game_data::{CharacterSkillDisplayMod, GemDef};

/// The gem base item ids of each main-hand and off-hand item class.
pub(super) type MeleeGems = BTreeMap<String, BTreeMap<String, Vec<String>>>;

/// A skill that an implicit line of a base item grants.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DisplayGem {
    game_id: String,
    off_hand_only: bool,
}

/// The display skills of each item type, by implicit line.
pub(super) type DisplayGems = BTreeMap<String, BTreeMap<String, DisplayGem>>;

/// The granted effect of each gem `gameId`. The first gem in id order wins.
fn effects_by_game_id(gems: &[GemDef]) -> HashMap<&str, &str> {
    let mut sorted: Vec<&GemDef> = gems.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut effects = HashMap::new();
    for gem in sorted {
        effects
            .entry(gem.game_id.as_str())
            .or_insert(gem.granted_effect_id.as_str());
    }
    effects
}

/// The default attack skills by weapon classes. A gem that is not in `gems` has no skill.
pub(super) fn melee_skills(gems: &[GemDef], raw: &MeleeGems) -> Result<MeleeGems, String> {
    if raw.is_empty() {
        return Err("the extracted character melee skills are empty".to_owned());
    }
    let effects = effects_by_game_id(gems);
    Ok(raw
        .iter()
        .map(|(main_hand, off_hands)| {
            let off_hands = off_hands
                .iter()
                .map(|(off_hand, game_ids)| {
                    let skills = game_ids
                        .iter()
                        .filter_map(|id| effects.get(id.as_str()).map(|&skill| skill.to_owned()))
                        .collect();
                    (off_hand.clone(), skills)
                })
                .collect();
            (main_hand.clone(), off_hands)
        })
        .collect())
}

/// The skills of equipment implicits by item type and lowercase line.
pub(super) fn display_mods(
    gems: &[GemDef],
    raw: &DisplayGems,
) -> Result<BTreeMap<String, BTreeMap<String, CharacterSkillDisplayMod>>, String> {
    let effects = effects_by_game_id(gems);
    raw.iter()
        .map(|(item_type, lines)| {
            let lines = lines
                .iter()
                .map(|(line, grant)| {
                    let skill_id = effects
                        .get(grant.game_id.as_str())
                        .ok_or_else(|| format!("no gem has gameId {}", grant.game_id))?;
                    let grant = CharacterSkillDisplayMod {
                        skill_id: (*skill_id).to_owned(),
                        off_hand_only: grant.off_hand_only,
                    };
                    Ok((line.to_ascii_lowercase(), grant))
                })
                .collect::<Result<_, String>>()?;
            Ok((item_type.clone(), lines))
        })
        .collect()
}
