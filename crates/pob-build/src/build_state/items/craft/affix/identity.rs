//! The name and the level requirement that the affixes of a crafted item give (upstream
//! `ItemClass:Craft`).

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{AffixType, BaseItemDef};

use super::matching::{MatchedAffix, analyze_existing_mods};
use super::pool::{effective_item_tags, rollable_affix_candidates};
use super::rolls::{AffixText, rolls_spec, separate};
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::source::{is_craft_table, item_sources};
use crate::build_state::items::craft::text::CraftText;

/// Returns `raw` with the level requirement of its affixes, its `Prefix:` and `Suffix:` lines, and,
/// for a magic item, the name that its prefix and suffix give. Only a crafted magic or rare item
/// changes: upstream keeps the level requirement and the name of other items.
///
/// `set_rolls` are the rolls that an edit gave to an affix, by affix id. The other affixes keep
/// their rolls.
pub(in crate::build_state::items::craft) fn with_affix_identity(
    game: Game,
    raw: RawItem,
    game_data: &crate::GameData,
    set_rolls: Option<(&str, &[f64])>,
) -> RawItem {
    let data = &game_data.data;
    let mut editor = CraftText::new(game, &raw, Some(game_data));
    let craft = &editor.properties;
    if !editor.crafted || !matches!(craft.rarity.as_str(), "MAGIC" | "RARE") {
        return raw;
    }
    let Some(base) = resolve_item_base(game, &raw.text, &craft.base_name, game_data) else {
        return raw;
    };
    let sources = item_sources(game, base, craft);
    let tags = effective_item_tags(game, base, craft, &raw.text, game_data);
    let candidates = rollable_affix_candidates(data, base, &sources, &tags);
    let (lines, starts): (Vec<_>, Vec<_>) = editor.affix_match_entries().into_iter().unzip();
    let existing = analyze_existing_mods(&lines, &candidates);
    // Upstream crafts from the affix slots only. A bench craft stays a crafted line, so it gives
    // no name and no level requirement.
    let slotted: Vec<MatchedAffix<'_>> = existing
        .affixes
        .into_iter()
        .filter(|matched| is_craft_table(game, matched.affix.source))
        .collect();
    let saved = editor.slot_line_rolls();
    let rolls: Vec<Vec<f64>> = slotted
        .iter()
        .map(|matched| match set_rolls {
            Some((id, rolls)) if id == matched.affix.id => rolls.to_vec(),
            _ => {
                let positions: Vec<usize> = matched
                    .lines
                    .iter()
                    .filter_map(|&line| starts.get(line).copied())
                    .collect();
                let text = AffixText {
                    matched,
                    positions,
                    saved: &saved,
                };
                editor.affix_rolls(game, &text, data)
            }
        })
        .collect();
    editor.write_affix_identity(base, &slotted);
    editor.write_affix_slots(game, base, &slotted, &rolls);
    editor.finish(game, &raw, Some(game_data))
}

/// The level requirement of `base` with `affixes`: each affix requires 80% of its level.
fn required_level(base: &BaseItemDef, affixes: &[MatchedAffix<'_>]) -> u32 {
    affixes
        .iter()
        .map(|matched| u32::from(matched.affix.level) * 4 / 5)
        .fold(base.req_level, u32::max)
}

impl CraftText {
    /// Removes what affixes gave the item: the slots, and a level requirement above that of `base`.
    pub(super) fn clear_affix_identity(&mut self, base: &BaseItemDef) {
        self.set_properties(is_affix_slot, []);
        let is_level = |line: &str| line.starts_with("LevelReq:");
        if self
            .current_text()
            .lines()
            .any(|line| is_level(line.trim()))
        {
            self.set_properties(is_level, [format!("LevelReq: {}", base.req_level)]);
        }
    }

    fn write_affix_identity(&mut self, base: &BaseItemDef, affixes: &[MatchedAffix<'_>]) {
        let level = required_level(base, affixes);
        self.set_properties(
            |line| line.starts_with("LevelReq:"),
            [format!("LevelReq: {level}")],
        );
        if self.properties.rarity != "MAGIC" || self.identity.unidentified {
            return;
        }
        let Some(name_line) = self.identity.name_line else {
            return;
        };
        let names = |affix_type| {
            affixes
                .iter()
                .map(|matched| matched.affix)
                .filter(move |affix| affix.affix_type == affix_type)
                .map(|affix| affix.affix_name.as_str())
        };
        // Upstream puts each prefix before the earlier ones.
        let name: Vec<_> = names(AffixType::Prefix)
            .rev()
            .chain([base.name.as_str()])
            .chain(names(AffixType::Suffix))
            .filter(|part| !part.is_empty())
            .collect();
        self.replace_line(name_line, name.join(" "));
    }

    /// Writes `Crafted: true` and the affix slots, as upstream `ItemClass:BuildRaw` saves a
    /// crafted item: each slot up to the limit, with `None` for an empty slot. An affix whose
    /// values roll separately keeps its `rolls` on its slot line.
    fn write_affix_slots(
        &mut self,
        game: Game,
        base: &BaseItemDef,
        affixes: &[MatchedAffix<'_>],
        rolls: &[Vec<f64>],
    ) {
        let per_type = crafted_slots_per_type(
            game,
            &self.properties.rarity,
            base,
            self.properties.corrupted,
        );
        let slots = |affix_type, label| {
            let mut lines: Vec<String> = affixes
                .iter()
                .zip(rolls)
                .filter(|(matched, _)| matched.affix.affix_type == affix_type)
                .map(|(matched, rolls)| {
                    let fractured = if matched.fractured { "{fractured}" } else { "" };
                    let rolls = if separate(rolls) {
                        rolls_spec(rolls)
                    } else {
                        String::new()
                    };
                    format!("{label}: {fractured}{rolls}{}", matched.affix.id)
                })
                .collect();
            let empty = per_type.saturating_sub(lines.len());
            lines.extend(std::iter::repeat_n(format!("{label}: None"), empty));
            lines
        };
        let lines = ["Crafted: true".to_owned()]
            .into_iter()
            .chain(slots(AffixType::Prefix, "Prefix"))
            .chain(slots(AffixType::Suffix, "Suffix"));
        self.set_properties(is_affix_slot, lines);
    }
}

/// Whether `line` marks a crafted item or names the affix of a slot.
fn is_affix_slot(line: &str) -> bool {
    ["Crafted:", "Prefix:", "Suffix:"]
        .iter()
        .any(|key| line.starts_with(key))
}

/// The prefix and the suffix slots of a crafted item (upstream `affixLimit / 2`).
pub(super) fn crafted_slots_per_type(
    game: Game,
    rarity: &str,
    base: &BaseItemDef,
    corrupted: bool,
) -> usize {
    let corrupted_abyss = corrupted && base.sub_type.as_deref() == Some("Abyss");
    let small = (base.item_type == "Jewel" && !corrupted_abyss)
        || (game == Game::Poe1 && base.item_type == "Graft");
    match rarity {
        "MAGIC" => 1,
        "RARE" if small => 2,
        "RARE" => 3,
        _ => 0,
    }
}
