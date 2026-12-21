//! The main tree and the mechanic sub-trees of the Atlas (`AtlasPassiveSkillSubTrees`), with the
//! point budget of each: the number of its nodes that cost a point.

use std::collections::BTreeMap;

use pob_game_files::DatRow;

use super::super::super::PassiveTreeData;
use super::super::super::atlas::{AtlasNodeInfo, AtlasSubtree};
use super::tables::{Tables, clean_text};
use crate::assets::game_files::{OpenInstall, key, read_table, text};
use crate::extract::tables::col_int;

/// The start node and the point budget of the main tree.
pub(super) struct MainTree {
    pub(super) start_node: u32,
    pub(super) points: u32,
}

/// What a sub-tree `Description` says around the display name: `Grants Atziri's Temple Atlas
/// passive points on completion`.
const NAME_PREFIX: &str = "Grants ";
const NAME_SUFFIX: &str = " passive points on completion";

pub(super) fn build(
    install: &OpenInstall,
    tables: &Tables,
    tree: &PassiveTreeData,
    node_info: &BTreeMap<u32, AtlasNodeInfo>,
) -> Result<(MainTree, Vec<AtlasSubtree>), String> {
    let mut points: BTreeMap<u32, u32> = BTreeMap::new();
    let mut by_subtree: BTreeMap<Option<usize>, u32> = BTreeMap::new();
    for node in &tree.nodes {
        let root = node_info
            .get(&node.id)
            .map(|info| info.root)
            .ok_or_else(|| format!("atlas node {} has no root", node.id))?;
        let costs = points.entry(root).or_default();
        if node.id != root && !node.free_allocate {
            *costs += 1;
        }
        let subtree = key(tables.skill(node.id)?, "AtlasSubTree")?;
        if *by_subtree.entry(subtree).or_insert(root) != root {
            return Err(format!(
                "atlas node {} is in sub-tree {subtree:?} of another tree",
                node.id
            ));
        }
    }
    let budget = |root: u32| points.get(&root).copied().unwrap_or_default();
    let main_start = by_subtree
        .get(&None)
        .copied()
        .ok_or("the atlas graph has no main tree")?;
    let mut subtrees = Vec::new();
    for row in read_table(install, "AtlasPassiveSkillSubTrees")?.rows() {
        let id = text(row, "Id")?;
        let start_node = by_subtree
            .get(&Some(row.index()))
            .copied()
            .ok_or_else(|| format!("atlas sub-tree {id} has no nodes in the graph"))?;
        subtrees.push(subtree(tables, row, id, start_node, budget(start_node))?);
    }
    if by_subtree.len() != subtrees.len() + 1 {
        return Err("atlas nodes name a sub-tree that the sub-tree table lacks".to_owned());
    }
    let main = MainTree {
        start_node: main_start,
        points: budget(main_start),
    };
    Ok((main, subtrees))
}

fn subtree(
    tables: &Tables,
    row: DatRow<'_>,
    id: String,
    start_node: u32,
    points: u32,
) -> Result<AtlasSubtree, String> {
    let name = display_name(&text(row, "Description")?)
        .ok_or_else(|| format!("atlas sub-tree {id} has no display name"))?;
    let background = text(row, "UI_Background")?
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let source = key(row, "PointSource")?
        .map(|source| tables.client_string(source))
        .transpose()?
        .unwrap_or_default();
    let point_source = point_source(&source)
        .ok_or_else(|| format!("atlas sub-tree {id} has no point source text"))?;
    let scale = match row.get("BackgroundScale").map_err(|err| err.to_string())? {
        pob_game_files::Value::Float(scale) => f64::from(scale),
        other => return Err(format!("BackgroundScale holds {other:?}, not a float")),
    };
    Ok(AtlasSubtree {
        id,
        name,
        start_node,
        points,
        background,
        illustration_offset: [
            f64::from(col_int(row, "IllustrationX")?),
            f64::from(col_int(row, "IllustrationY")?),
        ],
        background_scale: scale,
        point_source,
    })
}

/// The display name in a sub-tree `Description` such as `Grants Atziri's Temple Atlas passive
/// points on completion`: the words before the last word (`Atlas`) of the middle part.
fn display_name(description: &str) -> Option<String> {
    let middle = description
        .trim()
        .strip_prefix(NAME_PREFIX)?
        .strip_suffix(NAME_SUFFIX)?;
    let (name, _) = middle.rsplit_once(' ')?;
    let name = clean_text(name);
    (!name.is_empty()).then_some(name)
}

/// The body of a points popup: the text after its title line, without markup.
fn point_source(popup: &str) -> Option<String> {
    let (_, body) = popup.split_once('\n')?;
    let text = clean_text(body);
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::{display_name, point_source};

    #[test]
    fn display_names_drop_the_wording_around_them() {
        let temple = "Grants Atziri's Temple Atlas passive points on completion";
        assert_eq!(display_name(temple).as_deref(), Some("Atziri's Temple"));
        // The last word is dropped whatever it is: the client spells it differently in places.
        let other_word = "Grants Delirium Realm passive points on completion";
        assert_eq!(display_name(other_word).as_deref(), Some("Delirium"));
        assert_eq!(display_name("Grants points"), None);
    }

    #[test]
    fn point_sources_are_the_popup_body_without_markup() {
        let popup = "<size:+5>{<title>{Breach Skill Points Acquired}}\r\n<grey>{Complete maps near \
                     the Monastery.\nGain an [BonusMapEvent|Ancient Modifier] point.}";
        assert_eq!(
            point_source(popup).as_deref(),
            Some("Complete maps near the Monastery.\nGain an Ancient Modifier point.")
        );
        assert_eq!(point_source("Title only"), None);
    }
}
