// Saved builds and history of the in-memory backend. They mirror the Rust rules and errors.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { copySetSnapshots, getSetSnapshots } from "../mock-build/sets";
import type { BuildView } from "../types";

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

/** Stable JSON key of a build excluding session flags such as `can_undo` and `is_dirty`. */
function buildContentKey(build: BuildView): string {
  const {
    active_build_name: _name,
    can_redo: _redo,
    can_undo: _undo,
    is_dirty: _dirty,
    path_attribute: _attribute,
    ...content
  } = build;
  return JSON.stringify({ content, sets: getSetSnapshots(build) });
}

/** Undo and redo stacks, dirty checkpoint, active saved name, and the saved builds. */
interface MockHistory {
  undo: BuildView[];
  redo: BuildView[];
  cleanKey: string;
  activeName: string | null;
  readonly saved: Map<string, BuildView>;
}

function createHistory(): MockHistory {
  return { activeName: null, cleanKey: "", redo: [], saved: new Map(), undo: [] };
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
  const trimmed = validSavedName(name);
  if (history.saved.has(trimmed) && history.activeName !== trimmed) {
    throw new Error(
      `A saved build named '${trimmed}' already exists. Use another name, or delete that build first.`,
    );
  }
  history.saved.set(trimmed, build);
  markClean(history, build, trimmed);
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

/** Deletes a saved build. The active build loses a deleted saved name and becomes unsaved. */
function deleteSavedBuild(history: MockHistory, name: string): readonly string[] {
  savedBuild(history, name);
  const trimmed = validSavedName(name);
  history.saved.delete(trimmed);
  if (history.activeName === trimmed) {
    history.activeName = null;
    history.cleanKey = "";
  }
  return savedNames(history);
}

export {
  buildContentKey,
  clearHistory,
  createHistory,
  deleteSavedBuild,
  isUntouchedCopy,
  markClean,
  recordEdit,
  saveBuild,
  savedBuild,
  savedNames,
  stepHistory,
  validSavedName,
  withFlags,
};
export type { Direction, MockHistory };

export { createMockLinkCommands } from "./mock-links";
export type { BuildLinkMocks } from "./mock-links";
