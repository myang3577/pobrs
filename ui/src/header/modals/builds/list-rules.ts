// The rows of the saved build list: the search and the sort of upstream `BuildListHelpers.lua`.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, SavedBuildEntry, SavedBuildList, SavedKind } from "../../../backend/types";

/** One row of the list. */
interface ListRow {
  readonly kind: SavedKind;
  readonly path: string;
  readonly name: string;
  /** Folder of the entry. Empty for the builds directory. */
  readonly folder: string;
  readonly modified: number | null;
  /** The character. Absent for a folder. */
  readonly build?: SavedBuildEntry;
}

type SortMode = "class" | "edited" | "level" | "name";

const SORT_LABELS: Readonly<Record<SortMode, string>> = {
  class: "Sort by Class",
  edited: "Sort by Last Edited",
  level: "Sort by Level",
  name: "Sort by Name",
};

const SORT_MODES: readonly SortMode[] = ["name", "class", "edited", "level"];

/** The example in the search box of upstream `BuildList.lua`, with a class of the game. */
const SEARCH_EXAMPLES: Readonly<Record<Game, string>> = {
  poe1: "(e.g. class:assassin myfilename)",
  poe2: "(e.g. class:invoker myfilename)",
};
/** Level that upstream shows for a file without a level. */
const DEFAULT_LEVEL = 1;
const CLASS_TERM = "class:";
const TEXT_THEN_NUMBER = /^(?<text>\D*)(?<number>\d+)/u;

function folderOf(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf("/"), 0));
}

function nameOf(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** Whether a name has the separator of paths. The user chooses the folder with the folder list. */
function hasSeparator(name: string): boolean {
  return name.includes("/");
}

/** The path of `name` in `folder`. */
function joinPath(folder: string, name: string): string {
  if (folder === "") {
    return name;
  }
  return `${folder}/${name}`;
}

function compareText(left: string, right: string): number {
  if (left === right) {
    return 0;
  }
  if (left < right) {
    return -1;
  }
  return 1;
}

/** The first result that is not equal. */
function firstDifference(...results: readonly number[]): number {
  return results.find((result) => result !== 0) ?? 0;
}

/** A text, and the number after it. */
interface TextPart {
  readonly text: string;
  readonly number: string;
}

/** The first part of a name. `undefined` when the name has no number. */
function firstPart(name: string): TextPart | undefined {
  const groups = TEXT_THEN_NUMBER.exec(name)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  return { number: groups["number"] ?? "", text: groups["text"] ?? "" };
}

function compareCaseLast(left: string, right: string): number {
  return firstDifference(
    compareText(left.toUpperCase(), right.toUpperCase()),
    compareText(left, right),
  );
}

function compareParts(left: TextPart, right: TextPart): number {
  return firstDifference(
    compareCaseLast(left.text, right.text),
    Number(left.number) - Number(right.number),
    compareText(left.number, right.number),
  );
}

/** Upstream `naturalSortCompare`: numbers in the text compare by value. */
function compareNatural(left: string, right: string): number {
  const leftPart = firstPart(left);
  const rightPart = firstPart(right);
  if (leftPart === undefined || rightPart === undefined) {
    return compareCaseLast(left, right);
  }
  const order = compareParts(leftPart, rightPart);
  if (order !== 0) {
    return order;
  }
  const length = leftPart.text.length + leftPart.number.length;
  return compareNatural(left.slice(length), right.slice(length));
}

/** Compares values that can be absent. An absent value comes first. */
function compareOptional<TValue>(
  left: TValue | null,
  right: TValue | null,
  compare: (one: TValue, other: TValue) => number,
): number {
  if (left === null || right === null) {
    return Number(left !== null) - Number(right !== null);
  }
  return compare(left, right);
}

function compareNumbers(left: number, right: number): number {
  return left - right;
}

/** The order of two builds in a sort mode, without the order of their names. */
function compareBuilds(left: ListRow, right: ListRow, mode: SortMode): number {
  if (mode === "level") {
    return compareOptional(left.build?.level ?? null, right.build?.level ?? null, compareNumbers);
  }
  if (mode === "class") {
    return firstDifference(
      compareOptional(left.build?.class_name ?? null, right.build?.class_name ?? null, compareText),
      compareOptional(
        left.build?.ascend_class_name ?? null,
        right.build?.ascend_class_name ?? null,
        compareText,
      ),
    );
  }
  return 0;
}

function compareRows(left: ListRow, right: ListRow, mode: SortMode): number {
  if (left.kind !== right.kind) {
    return Number(right.kind === "folder") - Number(left.kind === "folder");
  }
  let order = 0;
  if (mode === "edited") {
    order = (right.modified ?? 0) - (left.modified ?? 0);
  } else if (left.kind === "build") {
    order = compareBuilds(left, right, mode);
  }
  return firstDifference(order, compareNatural(left.path, right.path));
}

function includesText(values: readonly (string | null | undefined)[], text: string): boolean {
  return values.some((value) => (value ?? "").toLowerCase().includes(text));
}

/** The name of a folder. The search of `class:` also matches it, but not a build name. */
function folderName(row: ListRow): string | undefined {
  if (row.kind === "folder") {
    return row.name;
  }
  return undefined;
}

function matchesTerm(row: ListRow, term: string): boolean {
  const characters = [row.build?.class_name, row.build?.ascend_class_name];
  if (term.startsWith(CLASS_TERM)) {
    const className = term.slice(CLASS_TERM.length);
    return className === "" || includesText([...characters, folderName(row)], className);
  }
  return includesText([...characters, joinPath(row.folder, ""), row.name], term);
}

function rowsOf(list: SavedBuildList): readonly ListRow[] {
  return [
    ...list.folders.map(({ path, modified }) => ({
      folder: folderOf(path),
      kind: "folder" as const,
      modified,
      name: nameOf(path),
      path,
    })),
    ...list.builds.map((build) => ({
      build,
      folder: folderOf(build.path),
      kind: "build" as const,
      modified: build.modified,
      name: nameOf(build.path),
      path: build.path,
    })),
  ];
}

interface ListQuery {
  /** The open folder. Empty for the builds directory. */
  readonly folder: string;
  /** Search words. Each one must match. They also search the folders of the open folder. */
  readonly search: string;
  readonly sort: SortMode;
}

/** The rows to show, in order. */
function visibleRows(list: SavedBuildList, query: ListQuery): readonly ListRow[] {
  const terms = query.search.toLowerCase().split(/\s+/u).filter(Boolean);
  const below = joinPath(query.folder, "");
  return rowsOf(list)
    .filter((row) => {
      if (terms.length === 0) {
        return row.folder === query.folder;
      }
      return row.path.startsWith(below) && terms.every((term) => matchesTerm(row, term));
    })
    .toSorted((left, right) => compareRows(left, right, query.sort));
}

/** Whether no build and no folder is in the folder at `path`. */
function isEmptyFolder(list: SavedBuildList, path: string): boolean {
  const below = joinPath(path, "");
  return ![...list.builds, ...list.folders].some((entry) => entry.path.startsWith(below));
}

/** The character of a build, like the upstream list: `Level 92 Invoker`. */
function characterText(build: SavedBuildEntry): string {
  return `Level ${build.level ?? DEFAULT_LEVEL} ${build.ascend_class_name ?? build.class_name ?? "?"}`;
}

export {
  SEARCH_EXAMPLES,
  SORT_LABELS,
  SORT_MODES,
  characterText,
  compareNatural,
  folderOf,
  hasSeparator,
  isEmptyFolder,
  joinPath,
  nameOf,
  visibleRows,
};
export type { ListQuery, ListRow, SortMode };
