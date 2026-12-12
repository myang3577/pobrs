import type { TimelessNodeAnnotation } from "../../../backend/tree-annotations";
import type { TreeNodeView } from "../../../backend/types";

/** Options for formatting a hovered passive node into clipboard text. */
interface NodeCopyContext {
  readonly activeMasteryStats?: readonly string[] | undefined;
  readonly timeless?: TimelessNodeAnnotation | undefined;
}

function nodeStatLines(node: TreeNodeView, context: NodeCopyContext): readonly string[] {
  if (context.timeless?.replaced === true) {
    return context.timeless.stats;
  }
  return [...node.stats, ...(context.activeMasteryStats ?? []), ...(context.timeless?.stats ?? [])];
}

/**
 * The clipboard text of a passive node, like upstream `PassiveTreeView.lua` Ctrl+C: `# name` and
 * the stat lines, each with a line break.
 */
function formatPassiveNodeText(node: TreeNodeView, context: NodeCopyContext = {}): string {
  const lines = [
    `# ${context.timeless?.display_name ?? node.name}`,
    ...nodeStatLines(node, context),
  ];
  return lines.map((line) => `${line}\n`).join("");
}

function activeMasteryStatsOf(
  node: TreeNodeView,
  masteryEffects: Readonly<Record<string, number>>,
): readonly string[] | undefined {
  if (node.kind !== "mastery") {
    return undefined;
  }
  const effectId = masteryEffects[String(node.id)];
  return node.mastery_effects.find((effect) => effect.id === effectId)?.stats;
}

export { activeMasteryStatsOf, formatPassiveNodeText };
