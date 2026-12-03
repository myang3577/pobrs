// Saved builds and history of the in-memory backend. They mirror the Rust rules and errors.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView } from "./types";

const HISTORY_LIMIT = 50;
// The file name is the build name and ".xml". File systems limit it to 255 UTF-8 bytes.
const MAX_FILE_NAME_BYTES = 255;
const EXTENSION_BYTES = ".xml".length;
// Control characters, including the C1 range, and the characters that file systems reject.
// eslint-disable-next-line no-control-regex
const FORBIDDEN_NAME = /[\u0000-\u001F\u007F-\u009F/\\:*?"<>|]/u;
// Device names that Windows reserves, with or without an extension: CON, COM1, and so on.
const WINDOWS_RESERVED = /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$/iu;
const encoder = new TextEncoder();

function isWindowsReserved(name: string): boolean {
  return WINDOWS_RESERVED.test((name.split(".")[0] ?? "").trimEnd());
}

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

/** Rules for a build name. The first rule that matches rejects the name. */
const NAME_RULES: readonly (readonly [(name: string) => boolean, string])[] = [
  [(name) => name === "", "build name is empty"],
  [
    (name) => encoder.encode(name).length + EXTENSION_BYTES > MAX_FILE_NAME_BYTES,
    "build name is too long",
  ],
  [isWindowsReserved, "build name is a reserved device name"],
  [
    (name) => name.startsWith(".") || name.includes(".."),
    "build name cannot start with '.' or contain '..'",
  ],
  [(name) => FORBIDDEN_NAME.test(name), "build name contains a forbidden character"],
];

/** The trimmed name. Throws when the name can leave the builds directory or is not portable. */
function validSavedName(name: string): string {
  const trimmed = name.trim();
  const broken = NAME_RULES.find(([isBroken]) => isBroken(trimmed));
  if (broken !== undefined) {
    throw new Error(`invalid input: ${broken[1]}`);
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
