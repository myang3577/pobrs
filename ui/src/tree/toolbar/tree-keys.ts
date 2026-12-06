// Pan offsets of zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { KeyboardEvent } from "react";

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
};

/**
 * Runs the action of a key pressed on the focused canvas. Keys from other elements and keys
 * with Ctrl, Alt, or Meta pass through, so typing and app shortcuts keep working.
 */
function handleTreeKey(event: KeyboardEvent<HTMLElement>, actions: TreeKeyActions): void {
  if (event.target !== event.currentTarget || event.ctrlKey || event.altKey || event.metaKey) {
    return;
  }
  const action = KEY_ACTIONS[event.key];
  if (action !== undefined) {
    event.preventDefault();
    action(actions);
  }
}

/** Keyboard help of the tree canvas. */
const TREE_KEY_HELP = "Arrow keys pan, + and - zoom, 0 resets the view, / searches, Esc clears";

export { PAN_STEP, TREE_KEY_HELP, handleTreeKey };
export type { TreeKeyActions };
