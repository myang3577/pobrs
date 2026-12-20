//! The path and the stat previews of the hovered node.

use super::click::MIN_MULTI_NODE_PATH;
use crate::layout::NodeStyle;
use crate::scene::NodeSet;

/// The number of nodes of `path` that are not allocated. A path in the main tree can promote
/// allocated weapon set nodes, which cost no point.
#[must_use]
pub fn count_unallocated_nodes(path: &[u32], allocated: &NodeSet) -> usize {
    path.iter().filter(|id| !allocated.contains(id)).count()
}

/// The stat change that the tooltip of a hovered node shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewRequest<'a> {
    /// The change of a click on the node: of allocating it, or of removing it and the nodes
    /// that depend on it.
    Node(u32),
    /// The change of allocating the nodes of the path.
    Path(&'a [u32]),
}

/// The stat change to preview for the hovered node `id` of `kind`, with `path` the path to it
/// (empty for an allocated node). When `granted` is `true`, the node is not tree-allocated and is
/// granted by an item, so its single-node removal preview is requested regardless of pathing.
/// `None` when no path reaches a non-granted node, and for an allocated mastery, whose click
/// opens its effects.
#[must_use]
pub fn preview_request(
    id: u32,
    kind: NodeStyle,
    path: Option<&[u32]>,
    granted: bool,
) -> Option<PreviewRequest<'_>> {
    if granted {
        return Some(PreviewRequest::Node(id));
    }
    let path = path?;
    if path.is_empty() && kind == NodeStyle::Mastery {
        return None;
    }
    if path.len() >= MIN_MULTI_NODE_PATH {
        return Some(PreviewRequest::Path(path));
    }
    Some(PreviewRequest::Node(id))
}

/// Whether the hovered node of `kind` also needs the stat change of the node alone, as upstream
/// `PassiveTreeView:AddNodeTooltip` shows it: of an allocated node without the nodes that depend
/// on it, or of an unallocated node at the end of a longer path without the path. `path` is the
/// path to the node, empty for an allocated node, `None` when no path reaches it. Granted nodes
/// show only their single-node removal diff.
#[must_use]
pub fn needs_alone_preview(kind: NodeStyle, path: Option<&[u32]>, granted: bool) -> bool {
    if granted {
        return false;
    }
    match path {
        None => false,
        // A click on an allocated mastery opens its effects, so it has no preview.
        Some([]) => kind != NodeStyle::Mastery,
        Some(path) => path.len() >= MIN_MULTI_NODE_PATH,
    }
}

#[cfg(test)]
mod tests {
    use super::{PreviewRequest, needs_alone_preview, preview_request};
    use crate::layout::NodeStyle;

    #[test]
    fn previews_a_path_a_node_or_nothing() {
        let long = [2, 3, 4];
        assert_eq!(
            preview_request(4, NodeStyle::Normal, Some(&long), false),
            Some(PreviewRequest::Path(&long))
        );
        assert_eq!(
            preview_request(4, NodeStyle::Normal, Some(&[4]), false),
            Some(PreviewRequest::Node(4))
        );
        assert_eq!(
            preview_request(4, NodeStyle::Normal, Some(&[]), false),
            Some(PreviewRequest::Node(4))
        );
        assert_eq!(
            preview_request(4, NodeStyle::Mastery, Some(&[]), false),
            None
        );
        assert_eq!(preview_request(4, NodeStyle::Normal, None, false), None);
        assert_eq!(
            preview_request(4, NodeStyle::Notable, Some(&long), true),
            Some(PreviewRequest::Node(4))
        );
        assert_eq!(
            preview_request(4, NodeStyle::Notable, None, true),
            Some(PreviewRequest::Node(4))
        );
    }

    #[test]
    fn previews_the_node_alone_when_it_differs_from_the_click() {
        assert!(needs_alone_preview(NodeStyle::Normal, Some(&[]), false));
        assert!(!needs_alone_preview(NodeStyle::Mastery, Some(&[]), false));
        assert!(!needs_alone_preview(NodeStyle::Normal, Some(&[4]), false));
        assert!(needs_alone_preview(NodeStyle::Normal, Some(&[3, 4]), false));
        assert!(!needs_alone_preview(NodeStyle::Normal, None, false));
        assert!(!needs_alone_preview(
            NodeStyle::Notable,
            Some(&[3, 4]),
            true
        ));
        assert!(!needs_alone_preview(NodeStyle::Notable, None, true));
    }
}
