// Undo history of the in-memory backend. It mirrors the Rust rules.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ViewStateChange } from "../types";
import { copySetSnapshots, getSetSnapshots } from "../mock-build/sets";
import { loadoutsOf } from "../mock-build/sets/loadouts/metadata";
import { withViewChange } from "./view-state";

const HISTORY_LIMIT = 50;

/**
 * Stable JSON key of a build excluding session flags such as `can_undo` and `is_dirty`, and the
 * view state that does not make the build unsaved. The tree search, the Calcs skill, and most
 * options of the timeless finder do.
 */
function buildContentKey(build: BuildView): string {
  const {
    active_build_name: _name,
    can_redo: _redo,
    can_undo: _undo,
    // The display item is not part of the build.
    display_item: _display,
    is_dirty: _dirty,
    loadouts: _loadouts,
    path_attribute: _attribute,
    view_state: view,
    ...content
  } = build;
  // Upstream sets no `modFlag` for these options of the timeless finder.
  const {
    devotion_variant1: _first,
    devotion_variant2: _second,
    fallback_weight_mode: _fallback,
    socket_filter_distance: _distance,
    ...timeless
  } = view.timeless;
  const unsaved = { calcs: view.calcs, search: view.tree_view.search, timeless };
  return JSON.stringify({ content, sets: getSetSnapshots(build), unsaved });
}

/** Undo and redo stacks, dirty checkpoint, active saved name, and the saved builds. */
interface MockHistory {
  undo: BuildView[];
  redo: BuildView[];
  cleanKey: string;
  activeName: string | null;
  readonly saved: Map<string, BuildView>;
  readonly folders: Set<string>;
}

function createHistory(): MockHistory {
  return {
    activeName: null,
    cleanKey: "",
    folders: new Set(),
    redo: [],
    saved: new Map(),
    undo: [],
  };
}

function clearHistory(history: MockHistory): void {
  history.undo = [];
  history.redo = [];
}

/** Sets the clean checkpoint and saved name of the active build. */
function markClean(history: MockHistory, build: BuildView, name: string | null): void {
  history.cleanKey = buildContentKey(build);
  history.activeName = name;
}

/** The build with the undo, redo, dirty, and active saved name flags of the history. */
function withFlags(history: MockHistory, build: BuildView): BuildView {
  return copySetSnapshots(build, {
    ...build,
    active_build_name: history.activeName,
    can_redo: history.redo.length > 0,
    can_undo: history.undo.length > 0,
    is_dirty: buildContentKey(build) !== history.cleanKey,
    loadouts: loadoutsOf(build),
  });
}

/** Whether `build` is an unsaved and unedited copy of `template`. */
function isUntouchedCopy(history: MockHistory, build: BuildView, template: BuildView): boolean {
  const key = buildContentKey(build);
  return (
    history.activeName === null && key === history.cleanKey && key === buildContentKey(template)
  );
}

function pushBounded(stack: BuildView[], build: BuildView): void {
  stack.push(build);
  if (stack.length > HISTORY_LIMIT) {
    stack.shift();
  }
}

/** Records the build from before an edit that succeeded. */
function recordEdit(history: MockHistory, before: BuildView): void {
  pushBounded(history.undo, before);
  history.redo = [];
}

type Direction = "undo" | "redo";

const OPPOSITE: Readonly<Record<Direction, Direction>> = { redo: "undo", undo: "redo" };

/** Moves one step through the history. `current` goes on the other stack. The view stays. */
function stepHistory(history: MockHistory, current: BuildView, direction: Direction): BuildView {
  const snapshot = history[direction].pop();
  if (snapshot === undefined) {
    throw new Error(`invalid input: nothing to ${direction}`);
  }
  pushBounded(history[OPPOSITE[direction]], current);
  // The view state and the display item are not part of the build, so a step keeps them.
  return withFlags(
    history,
    copySetSnapshots(snapshot, {
      ...snapshot,
      display_item: current.display_item,
      view_state: current.view_state,
    }),
  );
}

/**
 * The build after a change of its view state, with the flags of the history. A change of the view
 * state is not an edit, so it has no history step.
 */
function withViewStateChange(
  history: MockHistory,
  build: BuildView,
  change: ViewStateChange,
): BuildView {
  return withFlags(history, copySetSnapshots(build, withViewChange(build, change)));
}

export {
  buildContentKey,
  clearHistory,
  createHistory,
  isUntouchedCopy,
  markClean,
  recordEdit,
  stepHistory,
  withFlags,
  withViewStateChange,
};
export type { Direction, MockHistory };
