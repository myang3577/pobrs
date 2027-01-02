//! Corruption source and modifier option builders for `PoE` 1 and `PoE` 2.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use pob_poe1::item::ParsedItem;

use super::roll_ranges::{poe1_roll_ranges, poe2_roll_ranges};
use super::{
    CorruptModOption, CorruptSourceOptions, ItemCorruptOptions, SOURCE_CORRUPTED, SOURCE_GLIMPSE,
    SOURCE_SCOURGE,
};
use crate::BuildError;
use crate::build_state::items::controls::poe1_parse_options;
use crate::build_state::items::craft::affix::matching::affix_group_key;
use crate::build_state::items::craft::affix::pool::{EffectiveItemTags, affix_spawn_weight};
use crate::build_state::items::craft::special::resolve_base_and_tags;
use crate::build_state::items::craft::text::CraftText;

fn strip_parenthetical_groups(lower: &str) -> String {
    let mut out = String::with_capacity(lower.len());
    let mut rest = lower;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find(')') {
            out.push('$');
            rest = &after_open[close + 1..];
        } else {
            out.push('(');
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

/// Upstream default sort key (`ItemsTab.lua:3338-3339`):
/// `line:lower():gsub("%(.-%)","$"):gsub("[%+%-%%]",""):gsub("%d+","$")`.
fn corrupt_sort_key(line: &str) -> String {
    let no_parens = strip_parenthetical_groups(&line.to_ascii_lowercase());
    let mut out = String::with_capacity(no_parens.len());
    let mut in_digits = false;
    for ch in no_parens.chars() {
        if matches!(ch, '+' | '-' | '%') {
            in_digits = false;
        } else if ch.is_ascii_digit() {
            if !in_digits {
                out.push('$');
                in_digits = true;
            }
        } else {
            in_digits = false;
            out.push(ch);
        }
    }
    out
}

fn to_mod_option(affix: &ItemAffixDef) -> CorruptModOption {
    CorruptModOption {
        id: affix.id.clone(),
        group: affix_group_key(affix).to_owned(),
        families: affix.families.clone(),
        affix_type: affix.affix_type,
        label: affix.lines.join("/"),
        lines: affix.lines.clone(),
        level: affix.level,
    }
}

fn collect_sorted_options(
    data: &GameDataBundle,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
    source: AffixSource,
    affix_type: AffixType,
) -> Vec<CorruptModOption> {
    let mut mods: Vec<_> = data
        .item_affixes
        .iter()
        .filter(|affix| {
            affix.source == source
                && affix.affix_type == affix_type
                && affix_spawn_weight(affix, Some(base), tags).is_some()
        })
        .map(to_mod_option)
        .collect();
    mods.sort_by(|a, b| {
        let ka = corrupt_sort_key(a.lines.first().map_or("", String::as_str));
        let kb = corrupt_sort_key(b.lines.first().map_or("", String::as_str));
        ka.cmp(&kb)
            .then_with(|| a.level.cmp(&b.level))
            .then_with(|| a.id.cmp(&b.id))
    });
    mods
}

fn poe1_corrupt_sources(
    game_data: &crate::GameData,
    raw: &RawItem,
    editor: &CraftText,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
    unique: bool,
) -> Result<Vec<CorruptSourceOptions>, BuildError> {
    let data = &game_data.data;
    let parser = game_data.poe1_parser()?;
    let locked = ParsedItem::from_raw_item(raw, &poe1_parse_options(Some(data)), parser)
        .implicit_mods_locked;
    let slot_count = editor.max_corruptions(Game::Poe1).min(5);
    let mut sources = vec![
        CorruptSourceOptions {
            source: SOURCE_CORRUPTED.to_owned(),
            slot_count,
            mods: collect_sorted_options(
                data,
                base,
                tags,
                AffixSource::Corrupted,
                AffixType::Corrupted,
            ),
            downside_mods: Vec::new(),
            implicits_locked: locked,
        },
        CorruptSourceOptions {
            source: SOURCE_SCOURGE.to_owned(),
            slot_count: if unique { 4 } else { 3 },
            mods: collect_sorted_options(
                data,
                base,
                tags,
                AffixSource::Scourge,
                AffixType::ScourgeUpside,
            ),
            downside_mods: collect_sorted_options(
                data,
                base,
                tags,
                AffixSource::Scourge,
                AffixType::ScourgeDownside,
            ),
            implicits_locked: false,
        },
    ];
    if base.item_type == "Helmet" {
        let glimpse_opt = CorruptSourceOptions {
            source: SOURCE_GLIMPSE.to_owned(),
            slot_count,
            mods: collect_sorted_options(
                data,
                base,
                tags,
                AffixSource::GlimpseOfChaos,
                AffixType::Corrupted,
            ),
            downside_mods: Vec::new(),
            implicits_locked: locked,
        };
        let is_glimpse = unique
            && editor
                .properties
                .name
                .to_ascii_lowercase()
                .contains("glimpse of chaos");
        if is_glimpse {
            sources.insert(0, glimpse_opt);
        } else {
            sources.push(glimpse_opt);
        }
    }
    Ok(sources)
}

fn poe2_corrupt_sources(
    data: &GameDataBundle,
    name: &str,
    base: &BaseItemDef,
    tags: &EffectiveItemTags,
) -> (String, Vec<CorruptSourceOptions>) {
    let mut sources = vec![CorruptSourceOptions {
        source: SOURCE_CORRUPTED.to_owned(),
        slot_count: 2,
        mods: collect_sorted_options(
            data,
            base,
            tags,
            AffixSource::Corrupted,
            AffixType::Corrupted,
        ),
        downside_mods: Vec::new(),
        implicits_locked: false,
    }];
    let mut default_source = SOURCE_CORRUPTED.to_owned();
    if base.item_type == "Helmet" {
        let is_glimpse = name == SOURCE_GLIMPSE;
        if is_glimpse {
            SOURCE_GLIMPSE.clone_into(&mut default_source);
        }
        sources.push(CorruptSourceOptions {
            source: SOURCE_GLIMPSE.to_owned(),
            slot_count: if is_glimpse { 8 } else { 2 },
            mods: collect_sorted_options(
                data,
                base,
                tags,
                AffixSource::GlimpseOfChaos,
                AffixType::Corrupted,
            ),
            downside_mods: Vec::new(),
            implicits_locked: false,
        });
    }
    (default_source, sources)
}

pub(super) fn corrupt_options_for_item(
    doc: &BuildDocument,
    game_data: &crate::GameData,
    raw: &RawItem,
) -> Result<ItemCorruptOptions, BuildError> {
    let data = &game_data.data;
    let editor = CraftText::new(doc.game, raw, Some(game_data));
    let (base, tags) = resolve_base_and_tags(doc.game, raw, &editor, game_data)?;
    let unique = matches!(editor.properties.rarity.as_str(), "UNIQUE" | "RELIC");
    let roll_ranges = if unique {
        match doc.game {
            Game::Poe1 => poe1_roll_ranges(raw, data, game_data.poe1_parser()?),
            Game::Poe2 => poe2_roll_ranges(raw, data, game_data.poe2_parser()?),
        }
    } else {
        Vec::new()
    };
    let (default_source, sources) = match doc.game {
        Game::Poe1 => {
            let sources = poe1_corrupt_sources(game_data, raw, &editor, base, &tags, unique)?;
            (sources[0].source.clone(), sources)
        }
        Game::Poe2 => poe2_corrupt_sources(data, &editor.properties.name, base, &tags),
    };
    Ok(ItemCorruptOptions {
        can_roll_ranges: unique,
        default_source,
        sources,
        roll_ranges,
    })
}
