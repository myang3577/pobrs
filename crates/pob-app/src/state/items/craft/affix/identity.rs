//! The name and the level requirement that the affixes of a crafted item give (upstream
//! `ItemClass:Craft`).

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};

use super::matching::analyze_existing_mods;
use super::pool::{effective_item_tags, rollable_affix_candidates};
use crate::state::items::craft::identity::resolve_item_base;
use crate::state::items::craft::source::item_sources;
use crate::state::items::craft::text::CraftText;

/// Returns `raw` with the level requirement of its affixes and, for a magic item, the name that its
/// prefix and suffix give. Only a crafted magic or rare item changes: upstream keeps the level
/// requirement and the name of other items.
pub(in crate::state::items::craft) fn with_affix_identity(
    game: Game,
    raw: RawItem,
    data: &GameDataBundle,
) -> RawItem {
    let mut editor = CraftText::new(game, &raw, Some(data));
    let craft = &editor.properties;
    if !editor.crafted || !matches!(craft.rarity.as_str(), "MAGIC" | "RARE") {
        return raw;
    }
    let Some(base) = resolve_item_base(game, &raw.text, &craft.base_name, data) else {
        return raw;
    };
    let sources = item_sources(game, base, craft);
    let tags = effective_item_tags(game, base, craft, &raw.text, data);
    let candidates = rollable_affix_candidates(data, base, &sources, &tags);
    let existing = analyze_existing_mods(&editor.affix_match_lines(), &candidates);
    editor.write_affix_identity(base, &existing.affixes);
    editor.finish(game, &raw, Some(data))
}

/// The level requirement of `base` with `affixes`: each affix requires 80% of its level.
fn required_level(base: &BaseItemDef, affixes: &[&ItemAffixDef]) -> u32 {
    affixes
        .iter()
        .map(|affix| u32::from(affix.level) * 4 / 5)
        .fold(base.req_level, u32::max)
}

impl CraftText {
    fn write_affix_identity(&mut self, base: &BaseItemDef, affixes: &[&ItemAffixDef]) {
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
}
