//! Formats a hovered passive node for `Ctrl+C` clipboard copy.

use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_workbench::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};

/// Formats `node` for the clipboard (`# Name\nstat\n...`). Returns `None` for jewel sockets.
#[must_use]
pub(crate) fn format_node_copy(
    node: &TreeNodeView,
    mastery_effect: Option<&MasteryEffectView>,
    timeless: Option<&TimelessNodeAnnotation>,
) -> Option<String> {
    if node.kind == TreeNodeKind::Socket {
        return None;
    }
    let name = timeless.map_or(node.name.as_str(), |t| t.display_name.as_str());
    let mut lines: Vec<&str> = Vec::new();
    let header = format!("# {name}");
    lines.push(&header);

    if let Some(timeless) = timeless
        && timeless.replaced
    {
        lines.extend(timeless.stats.iter().map(String::as_str));
    } else {
        lines.extend(node.stats.iter().map(String::as_str));
        if node.kind == TreeNodeKind::Mastery
            && let Some(effect) = mastery_effect
        {
            lines.extend(effect.stats.iter().map(String::as_str));
        }
        if let Some(timeless) = timeless {
            lines.extend(timeless.stats.iter().map(String::as_str));
        }
    }

    let mut out = String::new();
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use pob_core::tree_annotations::TimelessNodeAnnotation;
    use pob_workbench::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};

    use super::format_node_copy;
    use crate::tabs::tree::model::test_tree_node;

    fn sample_node(kind: TreeNodeKind) -> TreeNodeView {
        let mut node = test_tree_node(10, kind, "Heart of Oak");
        node.stats = vec!["+10% to maximum Life".to_owned()];
        node
    }

    #[test]
    fn formats_notable_and_skips_sockets() {
        let notable = sample_node(TreeNodeKind::Notable);
        assert_eq!(
            format_node_copy(&notable, None, None).as_deref(),
            Some("# Heart of Oak\n+10% to maximum Life\n")
        );
        let socket = sample_node(TreeNodeKind::Socket);
        assert_eq!(format_node_copy(&socket, None, None), None);
    }

    #[test]
    fn includes_mastery_effect_and_timeless_changes() {
        let mut mastery = sample_node(TreeNodeKind::Mastery);
        mastery.stats.clear();
        let effect = MasteryEffectView {
            id: 5,
            stats: vec!["+50 to maximum Life".to_owned()],
            unsupported_lines: Vec::new(),
        };
        assert_eq!(
            format_node_copy(&mastery, Some(&effect), None).as_deref(),
            Some("# Heart of Oak\n+50 to maximum Life\n")
        );

        let notable = sample_node(TreeNodeKind::Notable);
        let replaced = TimelessNodeAnnotation {
            node_id: 10,
            original_name: "Heart of Oak".to_owned(),
            display_name: "Cult of Fire".to_owned(),
            stats: vec!["+30% Fire Damage".to_owned()],
            replaced: true,
            jewel_name: "Glorious Vanity".to_owned(),
        };
        assert_eq!(
            format_node_copy(&notable, None, Some(&replaced)).as_deref(),
            Some("# Cult of Fire\n+30% Fire Damage\n")
        );
    }
}
