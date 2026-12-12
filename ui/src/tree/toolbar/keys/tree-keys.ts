// Pan offsets of zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { activeMasteryStatsOf, formatPassiveNodeText } from "./node-copy";
import { isModalOpen, isTextEditing } from "../../../state/use-history-shortcuts";
import { useCallback, useEffect, useEffectEvent } from "react";
import type { KeyboardEvent } from "react";
import type { TimelessNodeAnnotation } from "../../../backend/tree-annotations";
import type { TreeNodeView } from "../../../backend/types";
import { writeClipboardText } from "../../../shared/clipboard";

/** Canvas pixels that one arrow key press moves the tree. */
const PAN_STEP = 80;

/** A step to the previous (`-1`) or the next (`1`) tree spec. */
type SpecStep = -1 | 1;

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
  /** Activates the previous (`-1`) or next (`1`) tree spec. */
  readonly onStepSpec?: ((step: SpecStep) => void) | undefined;
  /** Opens the tree spec manager. */
  readonly onManageSpecs?: (() => void) | undefined;
}

/** The keys that the whole Tree tab handles, also when the canvas has no focus. */
type TabKeyActions = Pick<
  TreeKeyActions,
  "onCopyHoveredNode" | "onFocusSearch" | "onManageSpecs" | "onStepSpec" | "onTogglePower"
>;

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
  ArrowLeft: (actions) => {
    actions.onPan(PAN_STEP, 0);
  },
  ArrowRight: (actions) => {
    actions.onPan(-PAN_STEP, 0);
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

/** Whether the event is Ctrl or Cmd with `letter`, without Alt or Shift. */
function isCtrlKey(event: KeyLike, letter: string): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    event.shiftKey !== true &&
    event.key.toLowerCase() === letter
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

const SPEC_STEPS: Readonly<Record<string, SpecStep>> = { ArrowDown: 1, ArrowUp: -1 };

/** The step of an unmodified Up or Down key, which switches the tree spec like upstream. */
function specStepOf(event: KeyLike): SpecStep | undefined {
  if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey === true) {
    return undefined;
  }
  return SPEC_STEPS[event.key];
}

function specStepAction(
  step: SpecStep | undefined,
  onStepSpec: ((step: SpecStep) => void) | undefined,
): (() => void) | undefined {
  if (step === undefined || onStepSpec === undefined) {
    return undefined;
  }
  return (): void => {
    onStepSpec(step);
  };
}

/** The action of a Ctrl+F, Ctrl+M, P, Up, or Down press. */
function tabKeyAction(event: KeyLike, actions: TabKeyActions): (() => void) | undefined {
  if (isCtrlKey(event, "f")) {
    return actions.onFocusSearch;
  }
  if (isCtrlKey(event, "m")) {
    return actions.onManageSpecs;
  }
  if (isPowerToggleKey(event)) {
    return actions.onTogglePower;
  }
  return specStepAction(specStepOf(event), actions.onStepSpec);
}

/**
 * Runs the shortcuts that upstream `TreeTab.lua` handles in the whole tab: Ctrl+C copies the
 * hovered node, Ctrl+F focuses the search, Ctrl+M opens the spec manager, P toggles node power,
 * and Up or Down switches the spec. Returns whether a shortcut ran.
 */
function runTabKey(
  event: KeyLike & { readonly preventDefault: () => void },
  actions: TabKeyActions,
): boolean {
  if (isCtrlKey(event, "c")) {
    tryCopyHovered(event, actions.onCopyHoveredNode);
    return true;
  }
  const run = tabKeyAction(event, actions);
  if (run === undefined) {
    return false;
  }
  event.preventDefault();
  run();
  return true;
}

function runUnmodifiedCanvasKey(event: KeyboardEvent<HTMLElement>, actions: TreeKeyActions): void {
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
  if (event.target !== event.currentTarget || isModalOpen()) {
    return;
  }
  if (runTabKey(event, actions) || event.ctrlKey || event.altKey || event.metaKey) {
    return;
  }
  runUnmodifiedCanvasKey(event, actions);
}

/**
 * Handles the tab shortcuts when focus is elsewhere on the Tree tab, outside text inputs and
 * modals.
 */
function handleDocumentTreeKey(event: globalThis.KeyboardEvent, actions: TabKeyActions): void {
  if (event.defaultPrevented || isTextEditing(event.target) || isModalOpen()) {
    return;
  }
  runTabKey(event, actions);
}

/** Input for wiring canvas and document-level passive tree keyboard shortcuts. */
interface TreeShortcutsInput extends Omit<TreeKeyActions, "onCopyHoveredNode"> {
  readonly hoveredNode: TreeNodeView | undefined;
  readonly masteryEffects: Readonly<Record<string, number>>;
  readonly timeless: ReadonlyMap<number, TimelessNodeAnnotation> | undefined;
}

/** Wires focused canvas hotkeys and tab-wide `P` / `Ctrl+C` shortcuts for the passive tree. */
function useTreeShortcuts(input: TreeShortcutsInput): (event: KeyboardEvent<HTMLElement>) => void {
  const copyHoveredNode = useCallback((): boolean => {
    // Upstream copies no jewel socket.
    if (input.hoveredNode === undefined || input.hoveredNode.kind === "socket") {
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
      onFocusSearch: input.onFocusSearch,
      onManageSpecs: input.onManageSpecs,
      onStepSpec: input.onStepSpec,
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
        onManageSpecs: input.onManageSpecs,
        onPan: input.onPan,
        onReset: input.onReset,
        onStepSpec: input.onStepSpec,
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
  "Left/Right pan, Up/Down switch the tree, +/- or PageUp/PageDown zoom, Ctrl-click zooms in and Ctrl-right-click out, 0 resets view, / or Ctrl+F searches, Ctrl+M manages trees, P toggles power, Hold Shift to trace a path, Ctrl+C copies hovered node, Esc clears";

export { PAN_STEP, TREE_KEY_HELP, handleDocumentTreeKey, handleTreeKey, useTreeShortcuts };
export type { SpecStep, TreeKeyActions };
