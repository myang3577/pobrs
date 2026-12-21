//! Formats a hovered passive node for `Ctrl+C` clipboard copy.

use pob_core::Game;
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_session::views::tree::nodes::{MasteryEffectView, NodeChoice, TreeNodeKind, TreeNodeView};

/// The names and the extra stats of the variants that a variant node without a chosen variant
/// lists.
fn variant_lines(node: &TreeNodeView, replaced: bool) -> Vec<&str> {
    let Some(NodeChoice::Variant { variants }) = &node.choice else {
        return Vec::new();
    };
    if replaced {
        return Vec::new();
    }
    variants
        .iter()
        .flat_map(|variant| {
            let extra = variant
                .extra_stats(&node.stats)
                .map(|(_, line)| line.as_str());
            std::iter::once(variant.name.as_str()).chain(extra)
        })
        .collect()
}

/// Formats `node` for the clipboard (`# Name\nstat\n...`, with `(#id)` after the name in `PoE` 2).
/// A multiple-choice variant node that the build has not replaced lists its variants. Returns
/// `None` for jewel sockets.
#[must_use]
pub(crate) fn format_node_copy(
    game: Game,
    node: &TreeNodeView,
    replaced: bool,
    mastery_effect: Option<&MasteryEffectView>,
    timeless: Option<&TimelessNodeAnnotation>,
) -> Option<String> {
    if node.kind == TreeNodeKind::Socket {
        return None;
    }
    let name = timeless.map_or(node.name.as_str(), |t| t.display_name.as_str());
    let mut lines: Vec<&str> = Vec::new();
    let header = match game {
        Game::Poe1 => format!("# {name}"),
        Game::Poe2 => format!("# {name} (#{})", node.id),
    };
    lines.push(&header);

    if let Some(timeless) = timeless
        && timeless.replaced
    {
        lines.extend(timeless.stats.iter().map(String::as_str));
    } else {
        lines.extend(node.stats.iter().map(String::as_str));
        lines.extend(variant_lines(node, replaced));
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
    use pob_core::Game;
    use pob_core::tree_annotations::TimelessNodeAnnotation;
    use pob_session::views::tree::nodes::{
        MasteryEffectView, NodeChoice, NodeVariantView, TreeNodeKind, TreeNodeView,
    };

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
            format_node_copy(Game::Poe1, &notable, false, None, None).as_deref(),
            Some("# Heart of Oak\n+10% to maximum Life\n")
        );
        let socket = sample_node(TreeNodeKind::Socket);
        assert_eq!(
            format_node_copy(Game::Poe1, &socket, false, None, None),
            None
        );
    }

    #[test]
    fn poe2_copy_text_has_the_node_id() {
        let notable = sample_node(TreeNodeKind::Notable);
        assert_eq!(
            format_node_copy(Game::Poe2, &notable, false, None, None).as_deref(),
            Some("# Heart of Oak (#10)\n+10% to maximum Life\n")
        );
    }

    #[test]
    fn lists_the_variants_of_a_variant_node_without_a_chosen_variant() {
        let variant = |effect_id, name: &str, stats: &[&str]| NodeVariantView {
            effect_id,
            name: name.to_owned(),
            stats: stats.iter().map(|&line| line.to_owned()).collect(),
            reminder_text: Vec::new(),
            unsupported_lines: Vec::new(),
        };
        let mut node = sample_node(TreeNodeKind::Notable);
        node.choice = Some(NodeChoice::Variant {
            variants: vec![
                variant(1, "Redblade", &["+10% to maximum Life", "+20 to Strength"]),
                variant(2, "Brinerot", &["+20 to Dexterity"]),
            ],
        });
        assert_eq!(
            format_node_copy(Game::Poe2, &node, false, None, None).as_deref(),
            Some(
                "# Heart of Oak (#10)\n+10% to maximum Life\nRedblade\n+20 to Strength\n\
                 Brinerot\n+20 to Dexterity\n"
            )
        );
        assert_eq!(
            format_node_copy(Game::Poe2, &node, true, None, None).as_deref(),
            Some("# Heart of Oak (#10)\n+10% to maximum Life\n")
        );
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
            format_node_copy(Game::Poe1, &mastery, false, Some(&effect), None).as_deref(),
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
            format_node_copy(Game::Poe1, &notable, false, None, Some(&replaced)).as_deref(),
            Some("# Cult of Fire\n+30% Fire Damage\n")
        );
    }
}
