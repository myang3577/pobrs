// Level values, paths, and dates of the rows read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { ListQuery, SortMode } from "./list-rules";
import type { SavedBuildEntry, SavedBuildList } from "../../../backend/types";
import {
  characterText,
  compareNatural,
  folderOf,
  joinPath,
  nameOf,
  visibleRows,
} from "./list-rules";
import { describe, expect, it } from "vitest";

function entry(path: string, extra: Partial<SavedBuildEntry> = {}): SavedBuildEntry {
  return {
    ascend_class_name: null,
    class_name: null,
    game: "poe1",
    level: null,
    modified: 0,
    path,
    ...extra,
  };
}

const LIST: SavedBuildList = {
  builds: [
    entry("build 10", {
      ascend_class_name: "Assassin",
      class_name: "Shadow",
      level: 90,
      modified: 3,
    }),
    entry("Build 2", { class_name: "Shadow", level: 5, modified: 1 }),
    entry("empty", { modified: 2 }),
    entry("Boss/uber", { ascend_class_name: "Champion", class_name: "Duelist", level: 100 }),
    entry("Boss/Old/witchy", { class_name: "Ranger", level: 1 }),
  ],
  folders: [
    { modified: 5, path: "Boss" },
    { modified: 9, path: "Witch builds" },
    { modified: 1, path: "Boss/Old" },
  ],
};

function paths(query: Partial<ListQuery>): readonly string[] {
  return visibleRows(LIST, { folder: "", search: "", sort: "name", ...query }).map(
    (row) => row.path,
  );
}

describe(compareNatural, () => {
  it("sorts like naturalSortCompare of upstream", () => {
    const sorted = [
      "9",
      "10",
      "a",
      "A2",
      "a02",
      "a2",
      "a2 b",
      "a2b",
      "a10",
      "b",
      "Build 2/x",
      "build 10",
    ];
    expect(sorted.toReversed().toSorted(compareNatural)).toStrictEqual(sorted);
  });
});

describe(visibleRows, () => {
  it("shows the folders and then the builds of the open folder", () => {
    expect(paths({})).toStrictEqual(["Boss", "Witch builds", "Build 2", "build 10", "empty"]);
    expect(paths({ folder: "Boss" })).toStrictEqual(["Boss/Old", "Boss/uber"]);
    expect(paths({ folder: "Boss/Old" })).toStrictEqual(["Boss/Old/witchy"]);
  });

  it.each<[SortMode, readonly string[]]>([
    ["class", ["Boss", "Witch builds", "empty", "Build 2", "build 10"]],
    ["edited", ["Witch builds", "Boss", "build 10", "empty", "Build 2"]],
    ["level", ["Boss", "Witch builds", "empty", "Build 2", "build 10"]],
  ])("sorts by %s", (sort, expected) => {
    expect(paths({ sort })).toStrictEqual(expected);
  });

  it.each<[string, string, readonly string[]]>([
    ["", "UBER", ["Boss/uber"]],
    ["", "shadow 10", ["build 10"]],
    ["", "boss/", ["Boss/Old", "Boss/Old/witchy", "Boss/uber"]],
    ["", "witch", ["Witch builds", "Boss/Old/witchy"]],
    ["Boss", "shadow", []],
    ["Boss/Old", "r", ["Boss/Old/witchy"]],
    ["", "class:assassin", ["build 10"]],
    ["", "class:witch", ["Witch builds"]],
    ["", "class: uber", ["Boss/uber"]],
  ])("in the folder '%s' searches '%s'", (folder, search, expected) => {
    expect(paths({ folder, search })).toStrictEqual(expected);
  });
});

describe(characterText, () => {
  it("shows the level and the ascendancy or class", () => {
    expect(LIST.builds.slice(0, 3).map((build) => characterText(build))).toStrictEqual([
      "Level 90 Assassin",
      "Level 5 Shadow",
      "Level 1 ?",
    ]);
  });
});

describe(joinPath, () => {
  it("splits and joins paths", () => {
    expect([folderOf("a/b/c"), nameOf("a/b/c"), joinPath("a/b", "c")]).toStrictEqual([
      "a/b",
      "c",
      "a/b/c",
    ]);
    expect([folderOf("c"), nameOf("c"), joinPath("", "c")]).toStrictEqual(["", "c", "c"]);
  });
});
