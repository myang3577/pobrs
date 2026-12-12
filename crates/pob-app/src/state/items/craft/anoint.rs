//! Anoints (`PoE` 1) and instilled modifiers (`PoE` 2): `Allocates <Notable>` lines.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::{Deserialize, Serialize};

use super::identity::{resolve_base, resolve_item_type};
use super::text::CraftText;
use super::{ItemCraftPatch, TaggedModLine, checked_text, contains_word, invalid};
use crate::AppError;
use pob_poe2::item::{Item, LineFlag, parse_mod_line};

/// A change of one anoint of an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnointPatch {
    /// Zero-based number of the anoint.
    pub slot: usize,
    /// Notable to allocate. `None` clears the anoint.
    pub notable: Option<String>,
}

fn has_anoint_mod_line(game: Game, line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    if lower.contains("can be anointed") {
        return true;
    }
    game == Game::Poe2 && lower == "raven-touched"
}

fn is_talisman_poe1(
    base_name: &str,
    base: Option<&pob_data_gen::game_data::BaseItemDef>,
    has_talisman_tier: bool,
) -> bool {
    if let Some(base) = base {
        return base.sub_type.as_deref() == Some("Talisman")
            || base.tags.iter().any(|tag| tag == "talisman");
    }
    has_talisman_tier || contains_word(base_name, "talisman")
}

pub(super) fn item_can_anoint(
    game: Game,
    base_name: &str,
    item_class: Option<&str>,
    raw_text: &str,
    mods: &[TaggedModLine],
    data: Option<&GameDataBundle>,
    base_changed: bool,
) -> bool {
    let base = data.and_then(|bundle| resolve_base(base_name, bundle));
    let has_talisman_tier = !base_changed
        && raw_text
            .lines()
            .any(|line| line.trim().starts_with("Talisman Tier:"));
    if game == Game::Poe1 && is_talisman_poe1(base_name, base, has_talisman_tier) {
        return false;
    }
    let item_type = resolve_item_type(game, base_name, item_class, raw_text, data);
    if item_type.as_deref() == Some("Amulet") {
        return true;
    }
    if game == Game::Poe1 && base.is_some_and(|def| def.sub_type.as_deref() == Some("Blightcore")) {
        return true;
    }
    let implicit_grants = base
        .and_then(|def| def.implicit.as_deref())
        .is_some_and(|text| text.lines().any(|line| has_anoint_mod_line(game, line)));
    implicit_grants
        || mods
            .iter()
            .any(|line| has_anoint_mod_line(game, &line.text))
        || raw_text.lines().any(|line| has_anoint_mod_line(game, line))
}

/// Number of enchantments that the modifiers of an item allow (`Item.lua:1232-1242`).
pub(super) fn enchant_limit<'a>(lines: impl Iterator<Item = &'a str>) -> usize {
    let limit = |text: &str| match text.to_ascii_lowercase().as_str() {
        "can have a second enchantment modifier"
        | "can have 1 additional enchantment modifiers" => 2,
        "can have 2 additional enchantment modifiers" => 3,
        "can have 3 additional enchantment modifiers" => 4,
        _ => 1,
    };
    lines.map(limit).max().unwrap_or(1)
}

/// Number of instills that the selected item variant allows (`Item.lua:1286-1295`).
pub(super) fn instill_limit(item: &Item) -> usize {
    [
        &item.enchant_lines,
        &item.implicit_lines,
        &item.explicit_lines,
    ]
    .into_iter()
    .flatten()
    .filter(|line| !line.has(LineFlag::Disabled) && item.is_line_active(line))
    .map(|line| match line.line.to_ascii_lowercase().as_str() {
        "can have 1 additional instilled modifier"
        | "can have an additional instilled modifier" => 2,
        "can have 2 additional instilled modifiers" => 3,
        "can have 3 additional instilled modifiers" => 4,
        _ => 1,
    })
    .max()
    .unwrap_or(1)
}

pub(super) fn anointed_node(text: &str) -> Option<&str> {
    let (verb, name) = text.split_once(' ')?;
    (verb.eq_ignore_ascii_case("Allocates") && !name.to_ascii_lowercase().contains(" if "))
        .then_some(name.trim())
}

/// Rewrites or clears anoint number `slot` (zero-based, an `Allocates <Notable>` line) on `raw`
/// using the crafting editor.
pub(in crate::state) fn rewrite_item_anoint(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    slot: usize,
    notable: Option<&str>,
) -> RawItem {
    let mut editor = CraftText::new(game, raw, data);
    let patch = ItemCraftPatch {
        anoint: Some(AnointPatch {
            slot,
            notable: notable.map(str::to_owned),
        }),
        ..ItemCraftPatch::default()
    };
    let _ = editor.edit_mods(game, &patch, notable);
    editor.finish(game, raw, data)
}

fn resolve_anoint<'a>(
    notable: &'a str,
    tree: Option<&'a PassiveTreeData>,
) -> Result<&'a str, AppError> {
    let notable = checked_text(notable)?;
    let Some(tree) = tree else { return Ok(notable) };
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == NodeKind::Notable
                && node.ascendancy_name.is_none()
                && node.name.eq_ignore_ascii_case(notable)
        })
        .map(|node| node.name.as_str())
        .ok_or_else(|| invalid(format!("unknown notable '{notable}'")))
}

/// The notable of the anoint of `patch`, if it sets one.
pub(super) fn checked_notable<'a>(
    game: Game,
    editor: &CraftText,
    patch: &'a ItemCraftPatch,
    data: Option<&GameDataBundle>,
    tree: Option<&'a PassiveTreeData>,
) -> Result<Option<&'a str>, AppError> {
    let Some(anoint) = &patch.anoint else {
        return Ok(None);
    };
    let Some(name) = anoint.notable.as_deref() else {
        return Ok(None);
    };
    let base_name = patch
        .base_name
        .as_deref()
        .unwrap_or(&editor.properties.base_name);
    let item_class = patch
        .base_name
        .is_none()
        .then(|| editor.item_class())
        .flatten();
    let mods = &editor.properties.mods;
    let can_anoint = item_can_anoint(
        game,
        base_name,
        item_class,
        &editor.current_text(),
        mods,
        data,
        patch.base_name.is_some(),
    );
    if !can_anoint || anoint.slot >= editor.enchant_limit {
        return Err(invalid(format!(
            "this item has no anoint {}",
            anoint.slot + 1
        )));
    }
    resolve_anoint(name, tree).map(Some)
}

impl CraftText {
    /// Sets or clears the anoint with the number `slot`. Returns whether the item changed.
    pub(super) fn replace_anoint(
        &mut self,
        game: Game,
        slot: usize,
        notable: Option<&str>,
    ) -> bool {
        let anoint = self
            .source_lines()
            .filter(|(index, _)| {
                let line = parse_mod_line(self.text_at(*index));
                anointed_node(&line.line).is_some()
            })
            .nth(slot);
        let tag = if game == Game::Poe1 {
            "crafted"
        } else {
            "enchant"
        };
        let text = notable.map(|notable| format!("{{{tag}}}Allocates {notable}"));
        match (anoint, text) {
            (Some((index, _)), Some(text)) => self.replace_line(index, text),
            (Some((_, lines)), None) => self.remove_source(&lines),
            (None, Some(text)) => self.insert_mod(text, true),
            (None, None) => return false,
        }
        true
    }
}
