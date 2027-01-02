//! Art that the tree data places on the tree: group backgrounds, class and ascendancy
//! backgrounds, and the image-only nodes.

use pob_data_gen::tree::{AscendancyFlavour, PassiveTreeData};
use rustc_hash::FxHashSet;

use crate::geometry::{Point, Size};

/// Decorative art behind a passive tree group (`PoE` 1).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupBackground {
    /// The group center in tree units.
    pub center: Point,
    /// Upstream background image key (for example `PSGroupBackground3`).
    pub image: String,
    /// Whether the art is the upper half of a symmetric image, mirrored below the center.
    pub is_half_image: bool,
}

/// Positioned background art of a base class or an ascendancy (`PoE` 2).
#[derive(Debug, Clone, PartialEq)]
pub struct ClassBackground {
    /// Base class display name.
    pub class_name: String,
    /// Ascendancy display name, or `None` for a base class background.
    pub ascendancy_name: Option<String>,
    /// The center in tree units.
    pub center: Point,
    /// The size of the tree data, in tree units. Upstream draws the art at twice this size.
    pub size: Size,
    /// Upstream sprite key (for example `ClassesStormweaver`).
    pub image: String,
    /// The text on the art of an ascendancy.
    pub flavour: Option<AscendancyFlavour>,
}

/// The art of an image-only node (`PoE` 2). Upstream draws it faintly behind the groups.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageNode {
    /// The position in tree units.
    pub position: Point,
    /// Upstream sprite key of the art.
    pub image: String,
    /// Nodes that must all be allocated before the art shows. Empty when it always shows.
    pub unlock_nodes: Vec<u32>,
}

/// The backgrounds of the groups that have a shown node, each moved by the `offset` of its
/// group in tree units.
pub(super) fn group_backgrounds(
    tree: &PassiveTreeData,
    visible_groups: &FxHashSet<u32>,
    offset: impl Fn(u32) -> Point,
) -> Vec<GroupBackground> {
    tree.groups
        .iter()
        .filter(|group| visible_groups.contains(&group.id))
        .filter_map(|group| {
            let background = group.background.as_ref()?;
            let offset = offset(group.id);
            Some(GroupBackground {
                center: Point::new(group.x + offset.x, group.y + offset.y),
                image: background.image.clone(),
                is_half_image: background.is_half_image,
            })
        })
        .collect()
}

/// The backgrounds of each class, then of its ascendancies.
pub(super) fn class_backgrounds(tree: &PassiveTreeData) -> Vec<ClassBackground> {
    let mut backgrounds = Vec::new();
    for class in &tree.classes {
        let owned = std::iter::once((None, class.background.as_ref())).chain(
            class
                .ascendancies
                .iter()
                .map(|asc| (Some(asc), asc.background.as_ref())),
        );
        for (ascendancy, background) in owned {
            if let Some(bg) = background {
                backgrounds.push(ClassBackground {
                    class_name: class.name.clone(),
                    ascendancy_name: ascendancy.map(|asc| asc.name.clone()),
                    center: Point::new(bg.x, bg.y),
                    size: Size::new(bg.width, bg.height),
                    image: bg.image.clone(),
                    flavour: ascendancy.and_then(|asc| asc.flavour.clone()),
                });
            }
        }
    }
    backgrounds
}

/// The image-only nodes of `tree`, at their positions.
pub(super) fn image_nodes(tree: &PassiveTreeData) -> Vec<ImageNode> {
    tree.image_nodes
        .iter()
        .filter_map(|image| {
            let group = tree
                .groups
                .iter()
                .find(|group| group.id == image.group_id)?;
            let (x, y) = tree
                .orbits()
                .position(group, image.orbit, image.orbit_index);
            Some(ImageNode {
                position: Point::new(x, y),
                image: image.image.clone(),
                unlock_nodes: image.unlock_nodes.clone(),
            })
        })
        .collect()
}
