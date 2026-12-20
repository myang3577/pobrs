//! Attribute choices, variant passives, and class-specific versions of passives.

use std::collections::BTreeMap;

use pob_core::item::escape_ggg_string;

use super::super::super::{AttributeOption, NodeVariant, SwitchOption, VariantRequirement};
use super::super::graph::nonempty;
use super::source::{Node, Override, Overrides, SourceTree};
use super::{node_id, stats};

const ATTRIBUTES: [u32; 3] = [26297, 14927, 57022];

pub(super) fn attributes(source: &SourceTree) -> Result<Vec<AttributeOption>, String> {
    if !source
        .nodes
        .values()
        .any(|node| node.flags.generic_attribute.enabled())
    {
        return Ok(Vec::new());
    }
    ATTRIBUTES
        .iter()
        .map(|id| {
            let option = find_override(source, *id)?;
            Ok(AttributeOption {
                name: option.name.clone(),
                stats: stats(&option.stats),
                icon: nonempty(option.icon.clone()),
                unlocked_by: Vec::new(),
            })
        })
        .collect()
}

pub(super) fn variants(
    source: &SourceTree,
    node: &Node,
    key: &str,
) -> Result<Vec<NodeVariant>, String> {
    if !node.flags.multiple_choice_variant.enabled() {
        return Ok(Vec::new());
    }
    node.variant_effects
        .as_ref()
        .ok_or_else(|| format!("node {key} has no variantEffects field"))?
        .iter()
        .map(|variant| {
            let option = find_override(source, variant.effect)?;
            Ok(NodeVariant {
                effect_id: variant.effect,
                name: escape_ggg_string(&option.name),
                icon: nonempty(option.icon.clone()),
                stats: stats(&option.stats),
                reminder_text: Vec::new(),
            })
        })
        .collect()
}

fn find_override(source: &SourceTree, id: u32) -> Result<&Override, String> {
    source
        .skill_overrides
        .get(&id)
        .and_then(Overrides::first)
        .ok_or_else(|| format!("missing passive skill override {id}"))
}

pub(super) fn requirement(
    source: &SourceTree,
    node: &Node,
    string_id: &str,
) -> Result<Option<VariantRequirement>, String> {
    if let Some(suffix) = string_id.strip_prefix("AscendancyDuelist1BlankNotable")
        && suffix.starts_with(|ch: char| ch.is_ascii_digit())
    {
        let from = node
            .r#in
            .first()
            .ok_or_else(|| format!("missing source for {string_id}"))?;
        return Ok(Some(VariantRequirement {
            node_id: node_id(from)?,
            effect_id: None,
        }));
    }

    let Some([effect_id]) = node
        .unlock_constraint
        .as_ref()
        .map(|constraint| constraint.nodes.as_slice())
    else {
        return Ok(None);
    };
    let parent = node.out.iter().rev().find(|target| {
        source.node(target).is_some_and(|linked| {
            linked
                .variant_effects
                .iter()
                .flatten()
                .any(|variant| variant.effect == *effect_id)
        })
    });
    parent
        .map(|target| {
            Ok(VariantRequirement {
                node_id: node_id(target)?,
                effect_id: Some(*effect_id),
            })
        })
        .transpose()
}

pub(super) fn switch_options(
    source: &SourceTree,
) -> Result<BTreeMap<u32, BTreeMap<String, SwitchOption>>, String> {
    let mut options = BTreeMap::new();
    for class in &source.classes {
        add_switch_options(source, &class.name, &class.override_pairs, &mut options)?;
        for ascendancy in &class.ascendancies {
            if let Some(name) = &ascendancy.name {
                add_switch_options(source, name, &ascendancy.override_pairs, &mut options)?;
            }
        }
    }
    Ok(options)
}

fn add_switch_options(
    source: &SourceTree,
    name: &str,
    pairs: &BTreeMap<u32, u32>,
    options: &mut BTreeMap<u32, BTreeMap<String, SwitchOption>>,
) -> Result<(), String> {
    for (&id, &option) in pairs {
        if source.passive(id).is_none() {
            continue;
        }
        let replacement =
            find_override(source, option).map_err(|err| format!("{name} passive {id}: {err}"))?;
        options.entry(id).or_default().insert(
            name.to_owned(),
            SwitchOption {
                name: escape_ggg_string(&replacement.name),
                stats: stats(&replacement.stats),
            },
        );
    }
    Ok(())
}
