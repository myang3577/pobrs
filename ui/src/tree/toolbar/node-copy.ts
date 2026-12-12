// Zero is the length of an absent list.
/* oxlint-disable eslint/no-magic-numbers */

import type { TimelessNodeAnnotation } from "../../backend/tree-annotations";
import type { TreeNodeView } from "../../backend/types";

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

/** Formats a passive node's name, stats, recipe, and reminder lines for clipboard copy. */
function formatPassiveNodeText(node: TreeNodeView, context: NodeCopyContext = {}): string {
  const lines = [context.timeless?.display_name ?? node.name, ...nodeStatLines(node, context)];
  if (node.recipe !== undefined && node.recipe.length > 0) {
    lines.push(`Recipe: ${node.recipe.join(", ")}`);
  }
  if (node.reminder_text !== undefined && node.reminder_text.length > 0) {
    lines.push(...node.reminder_text);
  }
  return lines.join("\n");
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
