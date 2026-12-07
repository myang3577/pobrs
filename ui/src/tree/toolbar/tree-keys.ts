// Pan offsets of zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen, isTextEditing } from "../../state/use-history-shortcuts";
import { useCallback, useEffect, useEffectEvent } from "react";
import type { KeyboardEvent } from "react";
import type { TimelessNodeAnnotation } from "../../backend/tree-annotations";
import type { TreeNodeView } from "../../backend/types";
import { writeClipboardText } from "../../shared/clipboard";

/** Canvas pixels that one arrow key press moves the tree. */
const PAN_STEP = 80;

/** The view and search actions that the focused tree canvas runs from the keyboard. */
interface TreeKeyActions {
  readonly onPan: (dx: number, dy: number) => void;
  readonly onZoomIn: () => void;
  readonly onZoomOut: () => void;
  readonly onReset: () => void;
  readonly onFocusSearch: () => void;
  /** Clears the search and closes the mastery selector. */
  readonly onEscape: () => void;
  /** Toggles the node power heatmap on or off. */
  readonly onTogglePower?: (() => void) | undefined;
  /** Copies the hovered node text; returns `true` when a hovered node was copied. */
  readonly onCopyHoveredNode?: (() => boolean) | undefined;
}

const KEY_ACTIONS: Readonly<Record<string, (actions: TreeKeyActions) => void>> = {
  "+": (actions) => {
    actions.onZoomIn();
  },
  "-": (actions) => {
    actions.onZoomOut();
  },
  "/": (actions) => {
    actions.onFocusSearch();
  },
  "0": (actions) => {
    actions.onReset();
  },
  "=": (actions) => {
    actions.onZoomIn();
  },
  ArrowDown: (actions) => {
    actions.onPan(0, -PAN_STEP);
  },
  ArrowLeft: (actions) => {
    actions.onPan(PAN_STEP, 0);
  },
  ArrowRight: (actions) => {
    actions.onPan(-PAN_STEP, 0);
  },
  ArrowUp: (actions) => {
    actions.onPan(0, PAN_STEP);
  },
  Escape: (actions) => {
    actions.onEscape();
  },
  PageDown: (actions) => {
    actions.onZoomOut();
  },
  PageUp: (actions) => {
    actions.onZoomIn();
  },
};

interface KeyLike {
  readonly altKey: boolean;
  readonly ctrlKey: boolean;
  readonly key: string;
  readonly metaKey: boolean;
  readonly repeat?: boolean | undefined;
  readonly shiftKey?: boolean | undefined;
}

function isCopyKey(event: KeyLike): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    event.shiftKey !== true &&
    event.key.toLowerCase() === "c"
  );
}

function isPowerToggleKey(event: KeyLike): boolean {
  return (
    !event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    event.repeat !== true &&
    event.key.toLowerCase() === "p"
  );
}

function hasTextSelection(): boolean {
  return (globalThis.getSelection()?.toString() ?? "") !== "";
}

function tryCopyHovered(
  event: { readonly preventDefault: () => void },
  onCopyHoveredNode: (() => boolean) | undefined,
): void {
  if (!hasTextSelection() && !isModalOpen() && onCopyHoveredNode?.() === true) {
    event.preventDefault();
  }
}

function runUnmodifiedCanvasKey(event: KeyboardEvent<HTMLElement>, actions: TreeKeyActions): void {
  if (isPowerToggleKey(event)) {
    if (actions.onTogglePower !== undefined) {
      event.preventDefault();
      actions.onTogglePower();
    }
    return;
  }
  const action = KEY_ACTIONS[event.key];
  if (action !== undefined) {
    event.preventDefault();
    action(actions);
  }
}

/**
 * Runs the action of a key pressed on the focused canvas. Keys from other elements and unrelated
 * modified keys pass through, so typing and app shortcuts keep working.
 */
function handleTreeKey(event: KeyboardEvent<HTMLElement>, actions: TreeKeyActions): void {
  if (event.target !== event.currentTarget) {
    return;
  }
  if (isCopyKey(event)) {
    tryCopyHovered(event, actions.onCopyHoveredNode);
    return;
  }
  if (event.ctrlKey || event.altKey || event.metaKey || isModalOpen()) {
    return;
  }
  runUnmodifiedCanvasKey(event, actions);
}

/**
 * Handles tree-level shortcuts (`P` to toggle Node Power and `Ctrl/Cmd+C` to copy a hovered node)
 * when focus is elsewhere on the Tree tab, outside text inputs and modals.
 */
function handleDocumentTreeKey(
  event: globalThis.KeyboardEvent,
  actions: Pick<TreeKeyActions, "onCopyHoveredNode" | "onTogglePower">,
): void {
  if (event.defaultPrevented || isTextEditing(event.target) || isModalOpen()) {
    return;
  }
  if (isCopyKey(event)) {
    tryCopyHovered(event, actions.onCopyHoveredNode);
    return;
  }
  if (isPowerToggleKey(event) && actions.onTogglePower !== undefined) {
    event.preventDefault();
    actions.onTogglePower();
  }
}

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

/** Input for wiring canvas and document-level passive tree keyboard shortcuts. */
interface TreeShortcutsInput extends Omit<TreeKeyActions, "onCopyHoveredNode"> {
  readonly hoveredNode: TreeNodeView | undefined;
  readonly masteryEffects: Readonly<Record<string, number>>;
  readonly timeless: ReadonlyMap<number, TimelessNodeAnnotation> | undefined;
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

/** Wires focused canvas hotkeys and tab-wide `P` / `Ctrl+C` shortcuts for the passive tree. */
function useTreeShortcuts(input: TreeShortcutsInput): (event: KeyboardEvent<HTMLElement>) => void {
  const copyHoveredNode = useCallback((): boolean => {
    if (input.hoveredNode === undefined) {
      return false;
    }
    const text = formatPassiveNodeText(input.hoveredNode, {
      activeMasteryStats: activeMasteryStatsOf(input.hoveredNode, input.masteryEffects),
      timeless: input.timeless?.get(input.hoveredNode.id),
    });
    void writeClipboardText(text);
    return true;
  }, [input.hoveredNode, input.masteryEffects, input.timeless]);

  const onDocumentKeyDown = useEffectEvent((event: globalThis.KeyboardEvent): void => {
    handleDocumentTreeKey(event, {
      onCopyHoveredNode: copyHoveredNode,
      onTogglePower: input.onTogglePower,
    });
  });

  useEffect(() => {
    document.addEventListener("keydown", onDocumentKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onDocumentKeyDown);
    };
  }, []);

  return useCallback(
    (event: KeyboardEvent<HTMLElement>) => {
      handleTreeKey(event, {
        onCopyHoveredNode: copyHoveredNode,
        onEscape: input.onEscape,
        onFocusSearch: input.onFocusSearch,
        onPan: input.onPan,
        onReset: input.onReset,
        onTogglePower: input.onTogglePower,
        onZoomIn: input.onZoomIn,
        onZoomOut: input.onZoomOut,
      });
    },
    [copyHoveredNode, input],
  );
}

/** Keyboard help of the tree canvas. */
const TREE_KEY_HELP =
  "Arrow keys pan, +/- or PageUp/PageDown zoom, 0 resets view, / searches, P toggles power, Ctrl+C copies hovered node, Esc clears";

export {
  PAN_STEP,
  TREE_KEY_HELP,
  formatPassiveNodeText,
  handleDocumentTreeKey,
  handleTreeKey,
  useTreeShortcuts,
};
export type { TreeKeyActions };
