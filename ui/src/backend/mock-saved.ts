// Saved builds and history of the in-memory backend. They mirror the Rust rules and errors.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView } from "./types";

const HISTORY_LIMIT = 50;
const MAX_NAME_LENGTH = 100;
// Control characters and the characters that file systems reject.
// eslint-disable-next-line no-control-regex
const FORBIDDEN_NAME = /[\u0000-\u001F\u007F/\\:*?"<>|]/u;

/** Undo and redo stacks, and the saved builds. */
interface MockHistory {
  undo: BuildView[];
  redo: BuildView[];
  readonly saved: Map<string, BuildView>;
}

function createHistory(): MockHistory {
  return { redo: [], saved: new Map(), undo: [] };
}

function clearHistory(history: MockHistory): void {
  history.undo = [];
  history.redo = [];
}

/** The build with the undo and redo flags of the history. */
function withFlags(history: MockHistory, build: BuildView): BuildView {
  return { ...build, can_redo: history.redo.length > 0, can_undo: history.undo.length > 0 };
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

/** Moves one step through the history. `current` goes on the other stack. */
function stepHistory(history: MockHistory, current: BuildView, direction: Direction): BuildView {
  const snapshot = history[direction].pop();
  if (snapshot === undefined) {
    throw new Error(`invalid input: nothing to ${direction}`);
  }
  pushBounded(history[OPPOSITE[direction]], current);
  return withFlags(history, snapshot);
}

/** The trimmed name. Throws when the name can leave the builds directory. */
function validSavedName(name: string): string {
  const trimmed = name.trim();
  if (trimmed === "") {
    throw new Error("invalid input: build name is empty");
  }
  if (trimmed.length > MAX_NAME_LENGTH) {
    throw new Error("invalid input: build name is too long");
  }
  if (trimmed.startsWith(".") || trimmed.includes("..")) {
    throw new Error("invalid input: build name cannot start with '.' or contain '..'");
  }
  if (FORBIDDEN_NAME.test(trimmed)) {
    throw new Error("invalid input: build name contains a forbidden character");
  }
  return trimmed;
}

function savedNames(history: MockHistory): readonly string[] {
  return [...history.saved.keys()].toSorted();
}

function saveBuild(history: MockHistory, build: BuildView, name: string): readonly string[] {
  history.saved.set(validSavedName(name), build);
  return savedNames(history);
}

function savedBuild(history: MockHistory, name: string): BuildView {
  const trimmed = validSavedName(name);
  const build = history.saved.get(trimmed);
  if (build === undefined) {
    throw new Error(`saved build '${trimmed}' not found`);
  }
  return build;
}

function deleteSavedBuild(history: MockHistory, name: string): readonly string[] {
  savedBuild(history, name);
  history.saved.delete(validSavedName(name));
  return savedNames(history);
}

export {
  clearHistory,
  createHistory,
  deleteSavedBuild,
  recordEdit,
  saveBuild,
  savedBuild,
  savedNames,
  stepHistory,
  withFlags,
};
export type { Direction, MockHistory };
