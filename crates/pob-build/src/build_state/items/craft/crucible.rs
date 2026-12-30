//! Eligibility, restoration, and editing of `PoE` 1 Crucible nodes.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{BaseItemDef, CrucibleCatalog, CrucibleMod, GameDataBundle};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::item::ParsedItem;

use super::super::controls::poe1_parse_options;
use super::super::reader::ItemReader;
use super::affix::comparison_slot;
use super::invalid;
use super::text::CraftText;
use super::unique_rules::ModRules;
use crate::ItemAffixPreviews;
use crate::build_state::items::display::{build_item_id, edited_item_ref};
use crate::{BuildError, BuildState};

const NODE_COUNT: usize = 5;

pub(super) type Selections = [String; NODE_COUNT];

/// A modifier offered for a Crucible node.
#[derive(Debug)]
pub struct CrucibleOption {
    /// Upstream modifier ID.
    pub id: String,
    /// Modifier lines and tier, as shown in the selector.
    pub label: String,
    /// Modifier lines.
    pub lines: Vec<String>,
}

/// The options and saved choice of one Crucible node.
#[derive(Debug, Default)]
pub struct CrucibleNode {
    /// Compatible modifiers in dropdown order.
    pub options: Vec<CrucibleOption>,
    /// ID matched from the existing item's Crucible lines, if present.
    pub selected: String,
}

fn has_weight(
    modifier: &CrucibleMod,
    base_tags: &[String],
    extra: &[&str],
    exclude: Option<&str>,
) -> bool {
    modifier
        .weights
        .iter()
        .find(|(tag, _)| {
            exclude != Some(tag) && (extra.contains(&tag.as_str()) || base_tags.contains(tag))
        })
        .is_some_and(|(_, weight)| *weight > 0)
}

/// Spawn tags that the title of a unique item adds (`casterTagCrucibleUniques` and
/// `minionTagCrucibleUniques` of upstream).
fn title_tags(item: &ParsedItem, catalog: &CrucibleCatalog) -> Vec<&'static str> {
    let Some(title) = &item.title else {
        return Vec::new();
    };
    [
        (&catalog.caster_uniques, "caster_unique_weapon"),
        (&catalog.minion_uniques, "minion_unique_weapon"),
    ]
    .into_iter()
    .filter(|(titles, _)| titles.contains(title))
    .map(|(_, tag)| tag)
    .collect()
}

fn eligible_mods<'a>(
    item: &ParsedItem,
    base: &'a BaseItemDef,
    data: &'a GameDataBundle,
    catalog: &'a CrucibleCatalog,
) -> impl Iterator<Item = &'a CrucibleMod> {
    let rules = ModRules::of_poe1(item, data);
    let extra = title_tags(item, catalog);
    let (only_support, shield, two_handed_sword) = (
        item.can_have_only_support_skills_crucible_tree,
        item.can_have_shield_crucible_tree,
        item.can_have_two_handed_sword_crucible_tree,
    );
    catalog.mods.iter().filter(move |modifier| {
        // Upstream checks the tags of the item's lines before the weights, except for the
        // support tree, which reads one weight.
        let allowed = rules.allows(&modifier.tags);
        if let Some(bases) = rules.valid_bases() {
            allowed
                && bases
                    .iter()
                    .any(|tags| has_weight(modifier, tags, &extra, None))
        } else if only_support {
            modifier
                .weights
                .iter()
                .any(|(tag, weight)| tag == "crucible_unique_staff" && *weight > 0)
        } else if shield {
            allowed
                && has_weight(
                    modifier,
                    &base.tags,
                    &["crucible_unique_helmet", "shield"],
                    None,
                )
        } else if two_handed_sword {
            allowed
                && has_weight(
                    modifier,
                    &base.tags,
                    &["two_hand_weapon"],
                    Some("one_hand_weapon"),
                )
        } else {
            allowed && has_weight(modifier, &base.tags, &extra, None)
        }
    })
}

/// Upstream's checkLineForAllocates substitutes the name from the active tree.
fn resolve_line(line: &str, tree: Option<&PassiveTreeData>) -> String {
    let node = line
        .strip_prefix("Allocates ")
        .and_then(|text| {
            text.split(|c: char| !c.is_ascii_digit())
                .find(|part| !part.is_empty())
        })
        .and_then(|id| id.parse().ok())
        .and_then(|id| tree?.node(id));
    node.map_or_else(
        || line.to_owned(),
        |node| format!("Allocates {}", node.name),
    )
}

/// Whether every item of `base` can have a Crucible tree.
fn has_crucible_tree(base: &BaseItemDef) -> bool {
    base.weapon.is_some() || base.item_type == "Shield"
}

fn eligible_base<'a>(item: &ParsedItem, data: &'a GameDataBundle) -> Option<&'a BaseItemDef> {
    let base = data.base_by_name(item.base_name.as_deref()?)?;
    (has_crucible_tree(base) || item.can_have_shield_crucible_tree).then_some(base)
}

/// The Crucible modifiers that a normal item of `base` can have, each with its lines. The
/// modifiers of unique items are not among them.
#[must_use]
pub fn base_crucible_mods<'a>(
    game_data: &'a crate::GameData,
    base: &'a BaseItemDef,
) -> Vec<(&'a CrucibleMod, Vec<String>)> {
    let data = &game_data.data;
    let Some(catalog) = data.crucible.as_ref().filter(|_| has_crucible_tree(base)) else {
        return Vec::new();
    };
    let lines = |modifier: &CrucibleMod| {
        let lines = modifier.lines.iter();
        lines
            .map(|line| resolve_line(line, Some(&game_data.tree)))
            .collect()
    };
    eligible_mods(&ParsedItem::default(), base, data, catalog)
        .map(|modifier| (modifier, lines(modifier)))
        .collect()
}

fn nodes_for(
    item: &ParsedItem,
    data: &GameDataBundle,
    tree: Option<&PassiveTreeData>,
) -> Option<[CrucibleNode; NODE_COUNT]> {
    let base = eligible_base(item, data)?;
    let mut nodes: [CrucibleNode; NODE_COUNT] = std::array::from_fn(|_| CrucibleNode::default());
    for modifier in eligible_mods(item, base, data, data.crucible.as_ref()?) {
        let lines: Vec<_> = modifier
            .lines
            .iter()
            .map(|line| resolve_line(line, tree))
            .collect();
        let label = format!("{} - Tier: {}", lines.join("/"), modifier.tier);
        let mut locations = modifier
            .locations
            .iter()
            .filter_map(|position| position.checked_sub(1));
        if let Some(first) = locations.next()
            && lines
                .iter()
                .all(|line| item.crucible_mods.iter().any(|saved| &saved.text == line))
        {
            let second = locations.next().unwrap_or(first);
            let position = if nodes.get(first)?.selected.is_empty() {
                first
            } else {
                second
            };
            nodes.get_mut(position)?.selected.clone_from(&modifier.id);
        }
        for position in &modifier.locations {
            nodes
                .get_mut(position.checked_sub(1)?)?
                .options
                .push(CrucibleOption {
                    id: modifier.id.clone(),
                    label: label.clone(),
                    lines: lines.clone(),
                });
        }
    }
    Some(nodes)
}

pub(super) fn set_nodes(
    game: Game,
    editor: &mut CraftText,
    original: &RawItem,
    game_data: Option<&crate::GameData>,
    tree: Option<&PassiveTreeData>,
    selections: &Selections,
) -> Result<(), BuildError> {
    let game_data = game_data
        .filter(|gd| game == Game::Poe1 && gd.data.crucible.is_some())
        .ok_or_else(|| invalid("Crucible requires PoE 1 Crucible data"))?;
    let data = &game_data.data;
    let parser = game_data.poe1_parser()?;
    let mut raw = original.clone();
    raw.text = editor.current_text();
    let item = ParsedItem::from_raw_item(&raw, &poe1_parse_options(Some(data)), parser);
    let base = eligible_base(&item, data)
        .ok_or_else(|| invalid("this item cannot have a Crucible tree"))?;
    let catalog = data
        .crucible
        .as_ref()
        .ok_or_else(|| invalid("missing Crucible catalog"))?;
    let mut entries = Vec::new();
    for (index, id) in selections.iter().enumerate() {
        if id.is_empty() {
            continue;
        }
        let modifier = eligible_mods(&item, base, data, catalog)
            .find(|modifier| &modifier.id == id && modifier.locations.contains(&(index + 1)))
            .ok_or_else(|| {
                invalid(format!(
                    "invalid Crucible modifier '{id}' for node {}",
                    index + 1
                ))
            })?;
        entries.push(modifier);
    }
    editor.clear_crucible();
    for modifier in entries {
        insert_crucible_mod(editor, modifier, tree);
    }
    editor.refresh_implicit_header();
    Ok(())
}

/// Adds the lines of `modifier` to the item, with its tags.
fn insert_crucible_mod(
    editor: &mut CraftText,
    modifier: &CrucibleMod,
    tree: Option<&PassiveTreeData>,
) {
    let tags = if modifier.tags.is_empty() {
        String::new()
    } else {
        format!("{{tags:{}}}", modifier.tags.join(","))
    };
    for line in &modifier.lines {
        editor.insert_mod(
            format!("{{crucible}}{tags}{}", resolve_line(line, tree)),
            false,
        );
    }
}

impl BuildState {
    /// Compatible Crucible node modifiers and saved selections for a build item.
    /// # Errors
    /// Returns an error if there is no active build or the item does not exist.
    pub fn crucible_nodes(
        &self,
        item_id: u32,
    ) -> Result<Option<[CrucibleNode; NODE_COUNT]>, BuildError> {
        let doc = self.active_build_ref()?;
        let raw = edited_item_ref(self, item_id)?;
        let Some(game_data) = self
            .game_data(Game::Poe1)
            .filter(|_| doc.game == Game::Poe1)
        else {
            return Ok(None);
        };
        let reader = ItemReader::new(Game::Poe1, Some(game_data));
        let item = ParsedItem::from_raw_item(raw, reader.poe1_options(), game_data.poe1_parser()?);
        Ok(nodes_for(&item, &game_data.data, self.active_tree()?))
    }

    /// The text of `item_id` with the lines of each Crucible modifier of `mod_ids` added, and the
    /// slot that compares them: the hover compare of the node lists (upstream
    /// `ItemsTabClass:AddModComparisonTooltip`). A text is `None` for a modifier that the item
    /// cannot have.
    /// # Errors
    /// Returns an error for a missing build, item, or game data.
    pub fn crucible_mod_previews(
        &self,
        item_id: u32,
        mod_ids: &[String],
    ) -> Result<ItemAffixPreviews, BuildError> {
        let (doc, game_data, raw) = self.item_and_data(item_id)?;
        let data = &game_data.data;
        let tree = self.active_tree()?;
        let item = if let Ok(parser) = game_data.poe1_parser() {
            Some(ParsedItem::from_raw_item(
                raw,
                &poe1_parse_options(Some(data)),
                parser,
            ))
        } else {
            None
        };
        let eligible: Vec<_> = match (
            item.as_ref().and_then(|i| eligible_base(i, data)),
            &data.crucible,
        ) {
            (Some(base), Some(catalog)) if doc.game == Game::Poe1 => item
                .as_ref()
                .map_or_default(|i| eligible_mods(i, base, data, catalog).collect()),
            _ => Vec::new(),
        };
        let texts = mod_ids
            .iter()
            .map(|id| {
                let modifier = eligible.iter().find(|modifier| &modifier.id == id)?;
                let mut editor = CraftText::new(doc.game, raw, Some(game_data));
                insert_crucible_mod(&mut editor, modifier, tree);
                editor.refresh_implicit_header();
                Some(editor.finish(doc.game, raw, Some(game_data)).text)
            })
            .collect();
        Ok(ItemAffixPreviews {
            slot: comparison_slot(self, doc, build_item_id(self, item_id), raw, data),
            base: raw.text.clone(),
            texts,
        })
    }

    /// Item text after applying the selected Crucible nodes to a copy.
    /// # Errors
    /// Returns an error for a missing build, item, game data, or invalid selection.
    pub fn crucible_preview(
        &self,
        item_id: u32,
        selections: &[String; NODE_COUNT],
    ) -> Result<String, BuildError> {
        let (doc, game_data, raw) = self.item_and_data(item_id)?;
        let mut editor = CraftText::new(doc.game, raw, Some(game_data));
        set_nodes(
            doc.game,
            &mut editor,
            raw,
            Some(game_data),
            self.active_tree()?,
            selections,
        )?;
        Ok(editor.finish(doc.game, raw, Some(game_data)).text)
    }
}

#[cfg(test)]
mod tests;
