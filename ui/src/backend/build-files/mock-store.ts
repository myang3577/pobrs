// Saved builds and folders of the in-memory backend. They mirror the Rust rules and errors.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SavedBuildList, SavedKind } from "../types";
import type { MockHistory } from "./mock-history";
import { markClean } from "./mock-history";

// The file name is the build name and ".xml". File systems limit it to 255 UTF-8 bytes.
const MAX_FILE_NAME_BYTES = 255;
const EXTENSION_BYTES = ".xml".length;
// Control characters, including the C1 range, and the characters that file systems reject.
// eslint-disable-next-line no-control-regex
const FORBIDDEN_NAME = /[\u0000-\u001F\u007F-\u009F/\\:*?"<>|]/u;
// Device names that Windows reserves, with or without an extension: CON, COM1, and so on.
const WINDOWS_RESERVED = /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$/iu;
const ONLY_DOTS = /^[.\s]+$/u;
/** Time of the last change of every mock file. */
const MODIFIED = Date.UTC(2026, 0, 1);
const encoder = new TextEncoder();

function isWindowsReserved(name: string): boolean {
  return WINDOWS_RESERVED.test((name.split(".")[0] ?? "").trimEnd());
}

/** Rules for a name. The first rule that matches rejects the name. */
const NAME_RULES: readonly (readonly [(name: string) => boolean, string])[] = [
  [(name) => name.trim() === "", "is empty"],
  [(name) => encoder.encode(name).length + EXTENSION_BYTES > MAX_FILE_NAME_BYTES, "is too long"],
  [isWindowsReserved, "is a reserved device name"],
  [(name) => ONLY_DOTS.test(name), "has only dots"],
  [(name) => FORBIDDEN_NAME.test(name), "contains a forbidden character"],
];

function checkName(kind: SavedKind, name: string): void {
  const broken = NAME_RULES.find(([isBroken]) => isBroken(name));
  if (broken !== undefined) {
    throw new Error(`invalid input: ${kind} name ${broken[1]}`);
  }
}

/** The path without blank space around its name. Throws when it can leave the builds directory. */
function validPath(kind: SavedKind, path: string): string {
  const parts = path.split("/");
  const name = (parts.pop() ?? "").trim();
  for (const part of parts) {
    checkName("folder", part);
  }
  checkName(kind, name);
  return [...parts, name].join("/");
}

/** The path of a new entry. Throws when its folder is missing or the path is taken. */
function newPath(history: MockHistory, kind: SavedKind, path: string): string {
  const valid = validPath(kind, path);
  const folder = valid.slice(0, Math.max(valid.lastIndexOf("/"), 0));
  if (folder !== "" && !history.folders.has(folder)) {
    throw new Error(`folder '${folder}' not found`);
  }
  const taken = kind === "folder" ? history.folders : history.saved;
  if (taken.has(valid)) {
    throw new Error(`'${valid}' already exists. Use another name, or delete it first.`);
  }
  return valid;
}

function savedList({ folders, saved }: MockHistory): SavedBuildList {
  return {
    builds: [...saved]
      .toSorted(([left], [right]) => left.localeCompare(right))
      .map(([path, build]) => ({
        ascend_class_name: build.ascend_class_name,
        class_name: build.class_name,
        game: build.game,
        level: build.level,
        modified: MODIFIED,
        path,
      })),
    folders: [...folders].toSorted().map((path) => ({ modified: MODIFIED, path })),
  };
}

/** The saved build at `path`. Throws when there is none. */
function savedBuild(history: MockHistory, path: string): BuildView {
  const build = history.saved.get(validPath("build", path));
  if (build === undefined) {
    throw new Error(`saved build '${path}' not found`);
  }
  return build;
}

function saveBuild(history: MockHistory, build: BuildView, path: string): void {
  let target = path.trim();
  if (history.activeName !== target) {
    target = newPath(history, "build", path);
  }
  history.saved.set(target, build);
  markClean(history, build, target);
}

/** The part of `path` after the entry at `from`. `undefined` when the path is not of the entry. */
function pathAfter(kind: SavedKind, from: string, path: string): string | undefined {
  const rest = path.slice(from.length);
  const belongs =
    path.startsWith(from) && (kind === "build" ? rest === "" : /^(?:\/|$)/u.test(rest));
  return belongs ? rest : undefined;
}

interface SavedMove {
  readonly kind: SavedKind;
  readonly from: string;
  /** Absent for a delete. */
  readonly to?: string | undefined;
  /** Whether the entry at `from` stays. */
  readonly keep: boolean;
}

/** The path after the move. `undefined` when the move deletes the entry at `path`. */
function movedPath({ kind, from, to }: SavedMove, path: string): string | undefined {
  const rest = pathAfter(kind, from, path);
  if (rest === undefined) {
    return path;
  }
  return to === undefined ? undefined : to + rest;
}

/** The paths of a collection after the move. */
function movedPaths(move: SavedMove, path: string): readonly string[] {
  const next = movedPath(move, path);
  const paths = move.keep ? [path, next] : [next];
  return paths.filter((candidate) => candidate !== undefined);
}

function moveBuilds({ saved }: MockHistory, move: SavedMove): void {
  const next = [...saved].flatMap(([path, build]) =>
    movedPaths(move, path).map((target) => [target, build] as const),
  );
  saved.clear();
  for (const [path, build] of next) {
    saved.set(path, build);
  }
}

function moveFolders({ folders }: MockHistory, move: SavedMove): void {
  const next = [...folders].flatMap((path) => movedPaths(move, path));
  folders.clear();
  for (const path of next) {
    folders.add(path);
  }
}

/** The active build follows a rename. A delete of its saved build makes it unsaved. */
function moveActive(history: MockHistory, move: SavedMove): void {
  if (history.activeName === null || move.keep) {
    return;
  }
  history.activeName = movedPath(move, history.activeName) ?? null;
  if (history.activeName === null) {
    history.cleanKey = "";
  }
}

/** Renames, copies, or deletes a saved build or folder. */
function moveSaved(history: MockHistory, request: SavedMove): void {
  const { kind, from, to } = request;
  const entries = kind === "folder" ? history.folders : history.saved;
  if (!entries.has(from)) {
    throw new Error(`'${from}' not found`);
  }
  const move = { ...request, to: to === undefined ? undefined : newPath(history, kind, to) };
  moveBuilds(history, move);
  if (kind === "folder") {
    moveFolders(history, move);
  }
  moveActive(history, move);
}

export { moveSaved, newPath, saveBuild, savedBuild, savedList };
