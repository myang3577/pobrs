//! Passive selections and notes from a build planner file.

use std::collections::{BTreeMap, HashMap};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};
use serde_json::Value;

use super::wire;
use crate::build_state::passive::start_nodes;
use crate::{PassiveAttribute, active_spec, is_attribute_node};

#[derive(Default)]
pub(super) struct TreeReport {
    pub(super) warnings: Vec<String>,
    pub(super) attributes: BTreeMap<u32, PassiveAttribute>,
}

pub(super) fn read(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    file: &Value,
) -> (TreeSpec, TreeReport) {
    let nodes: HashMap<_, _> = tree
        .nodes
        .iter()
        .filter_map(|node| node.string_id.as_deref().map(|id| (id, node)))
        .collect();
    let mut spec = TreeSpec {
        title: wire::title(file),
        tree_version: Some(tree.tree_version.clone()),
        ..TreeSpec::default()
    };
    let mut report = TreeReport::default();
    let mut unknown = 0;
    let mut sets = BTreeMap::new();
    for entry in wire::final_entries(&file["passives"]) {
        let Some(node) = wire::id(entry).and_then(|id| nodes.get(id).copied()) else {
            unknown += 1;
            continue;
        };
        if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
            continue;
        }
        let set = weapon_set(entry);
        sets.entry(node.id)
            .and_modify(|merged| *merged = merged_weapon_set(*merged, set))
            .or_insert_with(|| {
                spec.nodes.push(node.id);
                set
            });
        if let Some(note) = entry["additional_text"].as_str() {
            read_note(&mut spec, &mut report, node, note);
        }
        if is_attribute_node(node) {
            report.attributes.entry(node.id).or_default();
        }
    }
    select_class(doc, tree, file, &mut spec, &mut report);
    let starts = start_nodes(tree, &spec);
    spec.nodes.extend(starts);
    for (id, set) in sets {
        if (1..=3).contains(&set) {
            spec.weapon_sets.entry(set).or_default().push(id);
        }
    }
    if unknown != 0 {
        report
            .warnings
            .push(format!("{unknown} unknown passive(s) were skipped."));
    }
    (spec, report)
}

fn weapon_set(entry: &Value) -> u32 {
    let set = &entry["weapon_set"];
    set.as_u64()
        .and_then(|set| u32::try_from(set).ok())
        .or_else(|| set.as_str().and_then(|set| set.parse().ok()))
        .unwrap_or_default()
}

/// The weapon set of a passive that a file lists more than once. Two different sets together are
/// both sets, which is set 0.
const fn merged_weapon_set(first: u32, second: u32) -> u32 {
    if first == second { first } else { 0 }
}

fn select_class(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    file: &Value,
    spec: &mut TreeSpec,
    report: &mut TreeReport,
) {
    let ascendancy = file["ascendancy"].as_str();
    for class in &tree.classes {
        if let Some((index, asc)) = class
            .ascendancies
            .iter()
            .enumerate()
            .find(|(_, asc)| ascendancy.is_some() && asc.internal_id.as_deref() == ascendancy)
        {
            spec.class_id = Some(class.id);
            spec.class_internal_id = Some(class.id);
            spec.ascend_class_id = u32::try_from(index + 1).ok();
            spec.ascendancy_internal_id.clone_from(&asc.internal_id);
            return;
        }
    }
    let current = active_spec(doc).and_then(|spec| spec.class_internal_id.or(spec.class_id));
    if let Some(class) = infer_class(tree, &spec.nodes, current) {
        spec.class_id = Some(class.id);
        spec.class_internal_id = Some(class.id);
        spec.ascend_class_id = Some(0);
        report.warnings.push(match ascendancy {
            Some(name) => format!(
                "Unknown ascendancy '{name}', so the class was guessed from the tree as {}.",
                class.name
            ),
            None => format!(
                "The file has no ascendancy, so the class was guessed from the tree as {}.",
                class.name
            ),
        });
    }
}

fn infer_class<'a>(
    tree: &'a PassiveTreeData,
    nodes: &[u32],
    current: Option<u32>,
) -> Option<&'a TreeClass> {
    let current = tree.classes.iter().find(|class| Some(class.id) == current);
    let mut linked = nodes
        .iter()
        .filter_map(|&id| tree.node(id))
        .flat_map(|node| node.out_edges.iter().chain(&node.in_edges))
        .flat_map(|&id| {
            tree.classes
                .iter()
                .filter(move |class| class.start_node == Some(id))
        });
    let first = linked.next();
    if current.is_some_and(|current| first == Some(current) || linked.any(|class| class == current))
    {
        return current;
    }
    first.or(current).or_else(|| tree.classes.first())
}

fn read_note(spec: &mut TreeSpec, report: &mut TreeReport, node: &TreeNode, text: &str) {
    if is_attribute_node(node)
        && let Some(attribute) = recommended_attribute(text)
    {
        report.attributes.insert(node.id, attribute);
        if text.strip_prefix("Allocate ") == Some(attribute.name()) {
            return;
        }
    }
    spec.node_notes.insert(node.id, strip_markup(text));
}

fn recommended_attribute(note: &str) -> Option<PassiveAttribute> {
    use PassiveAttribute::{Dexterity, Intelligence, Strength};

    if let Some(attribute) = note
        .strip_prefix("Allocate ")
        .and_then(PassiveAttribute::from_name)
    {
        return Some(attribute);
    }
    for (color, attribute) in [
        ("<rgb(200, 103, 110)>", Strength),
        ("<rgb(134, 189, 163)>", Dexterity),
        ("<rgb(162, 207, 251)>", Intelligence),
    ] {
        if note.contains(color) {
            return Some(attribute);
        }
    }
    let text = note.to_ascii_lowercase();
    [Strength, Dexterity, Intelligence]
        .into_iter()
        .find(|attribute| text.contains(&attribute.name().to_ascii_lowercase()))
}

fn strip_markup(mut note: &str) -> String {
    let mut text = String::new();
    while let Some((before, from_tag)) = note.split_once('<') {
        text.push_str(before);
        if let Some((tag, rest)) = from_tag.split_once(">{")
            && !tag.contains(['<', '>', '{', '}'])
        {
            note = rest;
        } else {
            text.push('<');
            note = from_tag;
        }
    }
    text.push_str(note);
    text.retain(|ch| !matches!(ch, '\r' | '{' | '}'));
    text
}
